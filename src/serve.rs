//! `greent serve`: runs a wasi:http component (WASI 0.2 `proxy` or WASI 0.3
//! `service`) as an HTTP server. Each instance handles its requests on one
//! thread, and instances run in parallel, as the component model intends:
//! components cannot share memory between threads.

use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use http_body_util::{BodyExt, Full};
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto;
use wasmtime::component::{Component, Linker, ResourceTable, TaskGroupId};
use wasmtime::{Config, Engine, Store, StoreContextMut};
use wasmtime_wasi::{FsPerms, WasiCtx, WasiCtxView, WasiView};
use wasmtime_wasi_http::handler::{
    HandlerState, Instance, ProxyHandler, ProxyPre, ShouldAccept, WorkerExpiration, WorkerState, WorkerStatus,
};
use wasmtime_wasi_http::{WasiHttpCtx, WasiHttpCtxView, WasiHttpView};

/// Wasmtime serve's defaults: a WASI 0.2 instance handles one request; a
/// WASI 0.3 one up to 128, 16 at a time.
const P2_MAX_INSTANCE_REUSE: usize = 1;
const P3_MAX_INSTANCE_REUSE: usize = 128;
const P3_MAX_INSTANCE_CONCURRENT_REUSE: usize = 16;
/// An idle instance is dropped after this long (Wasmtime serve's default).
const IDLE_INSTANCE_TIMEOUT: Duration = Duration::from_secs(1);
const LISTEN_BACKLOG: u32 = 4096;

const DEFAULT_ADDR: &str = "0.0.0.0:8080";
const SERVE_USAGE: &str = "\
usage: greent serve [OPTIONS] <component.wasm|component.wat>

Serves a wasi:http component (WASI 0.2 proxy or WASI 0.3 service).

Options:
  --addr ADDR           Listen on ADDR (default: 0.0.0.0:8080)
  --dir HOST[::GUEST]   Give each instance the host directory HOST. Repeatable.
  --env KEY=VALUE       Set an environment variable. Repeatable.
  -h, --help            Print this help";

/// `greent serve`'s command line (after `serve`).
pub fn main(mut it: impl Iterator<Item = String>) -> wasmtime::Result<()> {
    let usage = |msg: String| wasmtime::Error::msg(format!("{msg}\n{SERVE_USAGE}"));
    let mut args = ServeArgs { addr: DEFAULT_ADDR.parse()?, dirs: Vec::new(), env: Vec::new() };
    let path = loop {
        let Some(a) = it.next() else { return Err(usage("missing the component".into())) };
        if !a.starts_with('-') {
            break a;
        }
        let (name, inline) = match a.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n.to_string(), Some(v.to_string())),
            _ => (a.clone(), None),
        };
        let mut value = || inline.clone().or_else(|| it.next()).ok_or_else(|| usage(format!("{name} needs a value")));
        match name.as_str() {
            "-h" | "--help" => {
                println!("{SERVE_USAGE}");
                return Ok(());
            }
            "--addr" => {
                let v = value()?;
                args.addr = v.parse().map_err(|e| usage(format!("--addr {v}: {e}")))?;
            }
            "--dir" => {
                let v = value()?;
                let (host, guest) = v.split_once("::").unwrap_or((&v, &v));
                args.dirs.push((host.to_string(), guest.to_string()));
            }
            "--env" => {
                let v = value()?;
                let (k, val) = v.split_once('=').ok_or_else(|| usage("--env takes KEY=VALUE".into()))?;
                args.env.push((k.to_string(), val.to_string()));
            }
            _ => return Err(usage(format!("unknown option {name}"))),
        }
    };
    if let Some(extra) = it.next() {
        return Err(usage(format!("unexpected argument {extra}")));
    }
    let source = std::fs::read(&path).map_err(|e| wasmtime::Error::msg(format!("cannot read {path}: {e}")))?;
    run(&wat::parse_bytes(&source)?, args)
}

/// What the command line gives `greent serve`.
pub struct ServeArgs {
    pub addr: SocketAddr,
    pub dirs: Vec<(String, String)>,
    pub env: Vec<(String, String)>,
}

struct Host {
    table: ResourceTable,
    ctx: WasiCtx,
    http: WasiHttpCtx,
}

impl WasiView for Host {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView { ctx: &mut self.ctx, table: &mut self.table }
    }
}

impl WasiHttpView for Host {
    fn http(&mut self) -> WasiHttpCtxView<'_> {
        WasiHttpCtxView { ctx: &mut self.http, table: &mut self.table, hooks: wasmtime_wasi_http::default_hooks() }
    }
}

struct Server {
    engine: Engine,
    pre: ProxyPre<Host>,
    args: ServeArgs,
    max_reuse: usize,
    max_concurrent_reuse: usize,
    next_instance: AtomicU64,
}

impl Server {
    fn new_store(&self, instance_id: u64) -> wasmtime::Result<Store<Host>> {
        let mut wasi = WasiCtx::builder();
        wasi.inherit_stdio().envs(&self.args.env).env("INSTANCE_ID", instance_id.to_string());
        for (host, guest) in &self.args.dirs {
            wasi.preopened_dir(host, guest, FsPerms::ReadWrite)?;
        }
        let host = Host { table: ResourceTable::new(), ctx: wasi.build(), http: WasiHttpCtx::new() };
        Ok(Store::new(&self.engine, host))
    }
}

impl HandlerState for Server {
    type StoreData = Host;
    type WorkerExpiration = Expiration;
    type WorkerState = Worker;

    async fn instantiate(&self) -> wasmtime::Result<Instance<Host, Expiration, Worker>> {
        let instance_id = self.next_instance.fetch_add(1, Ordering::Relaxed);
        let mut store = self.new_store(instance_id)?;
        let proxy = self.pre.instantiate_async(&mut store).await?;
        Ok(Instance {
            store,
            proxy,
            view: WasiHttpView::http,
            expiration: Expiration { sleep: Box::pin(tokio::time::sleep(Duration::MAX)) },
            state: Worker { max_reuse: self.max_reuse, max_concurrent_reuse: self.max_concurrent_reuse },
        })
    }
}

/// Drops an instance once it has been idle for `IDLE_INSTANCE_TIMEOUT`;
/// requests have no time limit.
struct Expiration {
    sleep: Pin<Box<tokio::time::Sleep>>,
}

impl WorkerExpiration for Expiration {
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>, status: WorkerStatus, start: Instant) -> Poll<()> {
        let WorkerStatus::Idle = status else { return Poll::Pending };
        let deadline = tokio::time::Instant::from_std(start + IDLE_INSTANCE_TIMEOUT);
        if self.sleep.deadline() != deadline {
            self.sleep.as_mut().reset(deadline);
        }
        self.sleep.as_mut().poll(cx)
    }
}

struct Worker {
    max_reuse: usize,
    max_concurrent_reuse: usize,
}

impl WorkerState for Worker {
    type StoreData = Host;
    type RequestData = ();

    fn should_accept_request(&self, concurrent: usize, total: usize) -> ShouldAccept {
        if total >= self.max_reuse {
            ShouldAccept::Never
        } else if concurrent >= self.max_concurrent_reuse {
            ShouldAccept::No
        } else {
            ShouldAccept::Yes
        }
    }

    fn on_request_start(
        &self,
        _store: StoreContextMut<Host>,
        _request: (),
        _task_group: TaskGroupId,
    ) -> Pin<Box<dyn Future<Output = ()> + Send + Sync>> {
        Box::pin(std::future::pending())
    }

    fn drop(&self, store: Store<Host>, result: wasmtime::Result<()>) {
        if let Err(e) = result {
            eprintln!("greent serve: instance failed: {e:?}");
        }
        drop(store);
    }
}

/// Serves `bytes` (a wasi:http component) on `args.addr` until killed.
pub fn run(bytes: &[u8], args: ServeArgs) -> wasmtime::Result<()> {
    let mut config = Config::new();
    config.wasm_component_model(true).wasm_component_model_async(true);
    // Wasmtime serve's default where the address space allows it: instances
    // come from preallocated slots instead of mmap per request.
    config.allocation_strategy(wasmtime::PoolingAllocationConfig::default());
    let engine = Engine::new(&config)?;
    let component = Component::new(&engine, bytes)?;
    let mut linker = Linker::new(&engine);
    // All of WASI plus HTTP, as Wasmtime serve gives with `-Scli`: a guest
    // built with Rust's std for wasm32-wasip2 imports more than the `proxy` world.
    wasmtime_wasi::p2::add_to_linker_async(&mut linker)?;
    wasmtime_wasi::p3::add_to_linker(&mut linker)?;
    wasmtime_wasi_http::p2::add_only_http_to_linker_async(&mut linker)?;
    wasmtime_wasi_http::p3::add_to_linker(&mut linker)?;
    let pre = linker.instantiate_pre(&component)?;
    let (pre, max_reuse, max_concurrent_reuse) = match wasmtime_wasi_http::p3::bindings::ServicePre::new(pre.clone()) {
        Ok(p3) => (ProxyPre::P3(p3), P3_MAX_INSTANCE_REUSE, P3_MAX_INSTANCE_CONCURRENT_REUSE),
        Err(_) => (ProxyPre::P2(wasmtime_wasi_http::p2::bindings::ProxyPre::new(pre)?), P2_MAX_INSTANCE_REUSE, 1),
    };
    let addr = args.addr;
    let handler = ProxyHandler::new(Server {
        engine,
        pre,
        args,
        max_reuse,
        max_concurrent_reuse,
        next_instance: AtomicU64::new(0),
    });
    tokio::runtime::Builder::new_multi_thread().enable_all().build()?.block_on(serve(addr, handler))
}

async fn serve(addr: SocketAddr, handler: ProxyHandler<Server>) -> wasmtime::Result<()> {
    let socket = match addr {
        SocketAddr::V4(_) => tokio::net::TcpSocket::new_v4()?,
        SocketAddr::V6(_) => tokio::net::TcpSocket::new_v6()?,
    };
    socket.set_reuseaddr(true)?;
    socket.bind(addr)?;
    let listener = socket.listen(LISTEN_BACKLOG)?;
    eprintln!("Serving HTTP on http://{}/", listener.local_addr()?);
    let handler = Arc::new(handler);
    loop {
        let (stream, _) = listener.accept().await?;
        // hyper writes a response's head and body as separate buffers; with
        // Nagle's algorithm the second write waits for the first one's ACK.
        stream.set_nodelay(true)?;
        let handler = handler.clone();
        tokio::spawn(async move {
            let service = hyper::service::service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
                let handler = handler.clone();
                async move {
                    let req = req.map(|body| body.map_err(Into::into).boxed_unsync());
                    Ok::<_, std::convert::Infallible>(match handler.handle((), req).await {
                        Ok(response) => response,
                        Err(e) => error_response(e),
                    })
                }
            });
            if let Err(e) = auto::Builder::new(TokioExecutor::new()).serve_connection(TokioIo::new(stream), service).await {
                eprintln!("greent serve: connection: {e}");
            }
        });
    }
}

fn error_response(e: wasmtime::Error) -> hyper::Response<wasmtime_wasi_http::WasiBody> {
    eprintln!("greent serve: {e:?}");
    let status = e
        .downcast_ref::<wasmtime_wasi_http::ErrorResponse>()
        .map_or(hyper::StatusCode::INTERNAL_SERVER_ERROR, |e| e.status());
    hyper::Response::builder()
        .status(status)
        .body(Full::new(bytes::Bytes::from(status.to_string())).map_err(|e| match e {}).boxed_unsync())
        .expect("a valid response")
}
