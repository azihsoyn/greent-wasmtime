//! `greent serve`: runs a wasi:http component (WASI 0.2 `proxy` or WASI 0.3
//! `service`) as an HTTP server. Each instance handles its requests on one
//! thread, and instances run in parallel, as the component model intends:
//! components cannot share memory between threads.

use std::cell::Cell;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use http_body_util::{BodyExt, Full};
use greent_wasmtime::executor::Executor;
use hyper_util::rt::TokioIo;
use hyper_util::server::conn::auto;
use wasmtime::component::{Linker, ResourceTable, TaskGroupId};
use hyper::header::{HeaderName, HeaderValue};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, watch};
use wasmtime::{Config, Engine, Store, StoreContextMut, StoreLimits, StoreLimitsBuilder};

use crate::parse_size;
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
/// Wasmtime serve's default limits on connections and requests at a time.
const MAX_CONCURRENT_CONNECTIONS: usize = 1000;
const MAX_CONCURRENT_REQUESTS: usize = 1000;
/// Tables of all instances: a component's core instances have one each or none,
/// often two or three in all, for `MAX_CONCURRENT_REQUESTS` instances.
const POOL_TABLES: u32 = 4000;
/// Bytes of a memory and of a table that stay resident for the next request.
const KEEP_MEMORY: usize = 64 << 10;
const KEEP_TABLE: usize = 16 << 10;
const LISTEN_BACKLOG: u32 = 4096;
/// Every instance yields to the other requests on its thread this often
/// (greent's preemption tick).
const YIELD_EVERY: Duration = greent_wasmtime::embed::DEFAULT_TICK;
/// A guest that used up a time slice before runs at least this long before a
/// request that finds no free worker stops it.
const PREEMPT_AFTER: Duration = Duration::from_micros(50);
/// With timeouts, a guest running alone yields this often (or at its
/// smallest timeout) so they are checked (Wasmtime serve's epoch period).
const TIMEOUT_CHECK_EVERY: Duration = Duration::from_millis(50);

const DEFAULT_ADDR: &str = "0.0.0.0:8080";
const SERVE_USAGE: &str = "\
usage: greent serve [OPTIONS] <component.wasm|component.wat>

Serves a wasi:http component (WASI 0.2 proxy or WASI 0.3 service).

Options:
  --addr ADDR           Listen on ADDR (default: 0.0.0.0:8080)
  --shutdown-addr ADDR  Shut down gracefully when a connection comes to ADDR
  --dir HOST[::GUEST]   Give each instance the host directory HOST. Repeatable.
  --env KEY=VALUE       Set an environment variable. Repeatable.
  -H, --header 'NAME: VALUE'
                        Replace or add a request header before the component
                        sees it. Repeatable; @FILE reads one header per line.
  --timeout DUR         Answer 500 and drop the instance when a request has no
                        response after DUR (default: no limit)
  --post-return-timeout DUR
                        Drop an instance that keeps running DUR after its last
                        response, e.g. streaming a body (default: --timeout)
  --idle-instance-timeout DUR
                        Drop an instance idle for DUR (default: 1s)
  --max-instance-reuse-count N
                        Requests one instance handles (default: 1 for WASI 0.2,
                        128 for WASI 0.3)
  --max-instance-concurrent-reuse-count N
                        Requests one WASI 0.3 instance handles at a time
                        (default: 16)
  --max-concurrent-requests N
                        Requests handled at a time (default: 1000)
  --max-concurrent-connections N
                        Connections open at a time (default: 1000)
  --max-memory-size BYTES
                        Memory each instance may use, in bytes or with a K, M
                        or G suffix (default: no limit)
  -h, --help            Print this help

DUR is a number with an s (the default), ms, us or ns suffix.

ctrl-c or SIGTERM stops taking connections and waits for the open ones and
their instances to finish; a second one quits at once.";

/// `greent serve`'s command line (after `serve`).
pub fn main(mut it: impl Iterator<Item = String>) -> wasmtime::Result<()> {
    let usage = |msg: String| wasmtime::Error::msg(format!("{msg}\n{SERVE_USAGE}"));
    let mut args = ServeArgs {
        addr: DEFAULT_ADDR.parse()?,
        shutdown_addr: None,
        dirs: Vec::new(),
        env: Vec::new(),
        headers: Vec::new(),
        timeout: None,
        post_return_timeout: None,
        idle_instance_timeout: IDLE_INSTANCE_TIMEOUT,
        max_instance_reuse: None,
        max_instance_concurrent_reuse: None,
        max_concurrent_requests: MAX_CONCURRENT_REQUESTS,
        max_concurrent_connections: MAX_CONCURRENT_CONNECTIONS,
        max_memory_size: None,
    };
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
            "--shutdown-addr" => {
                let v = value()?;
                args.shutdown_addr = Some(v.parse().map_err(|e| usage(format!("--shutdown-addr {v}: {e}")))?);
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
            "-H" | "--header" => {
                let v = value()?;
                match v.strip_prefix('@') {
                    Some(file) => {
                        let text = std::fs::read_to_string(file).map_err(|e| usage(format!("{name} {v}: {e}")))?;
                        for line in text.lines().filter(|l| !l.trim().is_empty()) {
                            args.headers.push(parse_header(line).map_err(|e| usage(format!("{name} {v}: {e}")))?);
                        }
                    }
                    None => args.headers.push(parse_header(&v).map_err(|e| usage(format!("{name} {v}: {e}")))?),
                }
            }
            "--timeout" | "--post-return-timeout" | "--idle-instance-timeout" => {
                let v = value()?;
                let d = parse_duration(&v).map_err(|e| usage(format!("{name} {v}: {e}")))?;
                match name.as_str() {
                    "--timeout" => args.timeout = Some(d),
                    "--post-return-timeout" => args.post_return_timeout = Some(d),
                    _ => args.idle_instance_timeout = d,
                }
            }
            "--max-instance-reuse-count"
            | "--max-instance-concurrent-reuse-count"
            | "--max-concurrent-requests"
            | "--max-concurrent-connections" => {
                let v = value()?;
                let n = match v.parse::<usize>() {
                    Ok(n) if n > 0 && n <= Semaphore::MAX_PERMITS => n,
                    _ => return Err(usage(format!("{name} {v}: needs a number from 1 to {}", Semaphore::MAX_PERMITS))),
                };
                match name.as_str() {
                    "--max-instance-reuse-count" => args.max_instance_reuse = Some(n),
                    "--max-instance-concurrent-reuse-count" => args.max_instance_concurrent_reuse = Some(n),
                    "--max-concurrent-requests" => args.max_concurrent_requests = n,
                    _ => args.max_concurrent_connections = n,
                }
            }
            "--max-memory-size" => {
                let v = value()?;
                args.max_memory_size = Some(parse_size(&v).map_err(|e| usage(format!("{name} {v}: {e}")))?);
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

/// Where connections and instances run. tokio's scheduler runs a woken task
/// and a task that used up its time slice alike; greent's runs the woken one
/// first (a preempted task goes to the global queue), so short requests do
/// not wait behind long ones.
#[derive(Clone)]
enum Spawner {
    Tokio,
    /// greent's workers; tokio (one thread) only drives I/O and timers.
    Greent { exec: Arc<Executor>, io: tokio::runtime::Handle },
}

impl Spawner {
    fn spawn(&self, fut: impl Future<Output = ()> + Send + 'static) {
        match self {
            Spawner::Tokio => drop(tokio::spawn(fut)),
            Spawner::Greent { exec, io } => exec.spawn(InTokio { io: io.clone(), fut: Box::pin(fut) }),
        }
    }
}

impl<F: Future + Send + 'static> hyper::rt::Executor<F> for Spawner {
    fn execute(&self, fut: F) {
        self.spawn(async move {
            fut.await;
        });
    }
}

/// Polls `fut` inside the tokio runtime that owns the sockets and timers.
struct InTokio {
    io: tokio::runtime::Handle,
    fut: Pin<Box<dyn Future<Output = ()> + Send>>,
}

impl Future for InTokio {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let _in_tokio = self.io.enter();
        self.fut.as_mut().poll(cx)
    }
}

/// `5`, `5s`, `250ms`, `100us`, `10ns`.
fn parse_duration(s: &str) -> Result<Duration, String> {
    let split = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    let (n, unit) = s.split_at(split);
    let n: u64 = n.parse().map_err(|_| "needs a number".to_string())?;
    match unit {
        "" | "s" => Ok(Duration::from_secs(n)),
        "ms" => Ok(Duration::from_millis(n)),
        "us" | "μs" => Ok(Duration::from_micros(n)),
        "ns" => Ok(Duration::from_nanos(n)),
        _ => Err(format!("unknown unit {unit}")),
    }
}

/// `name: value`.
fn parse_header(s: &str) -> Result<(HeaderName, HeaderValue), String> {
    let (name, value) = s.split_once(':').ok_or("needs `name: value`")?;
    let name = HeaderName::try_from(name.trim()).map_err(|e| e.to_string())?;
    let value = HeaderValue::try_from(value.trim_start()).map_err(|e| e.to_string())?;
    Ok((name, value))
}

/// What the command line gives `greent serve`.
pub struct ServeArgs {
    pub addr: SocketAddr,
    /// A connection here shuts the server down gracefully.
    pub shutdown_addr: Option<SocketAddr>,
    pub dirs: Vec<(String, String)>,
    pub env: Vec<(String, String)>,
    /// Set on every request, replacing the request's headers of these names.
    pub headers: Vec<(HeaderName, HeaderValue)>,
    /// How long a request may go without a response.
    pub timeout: Option<Duration>,
    /// How long an instance may run after its last response (default: `timeout`).
    pub post_return_timeout: Option<Duration>,
    pub idle_instance_timeout: Duration,
    /// Defaults depend on the component's WASI version.
    pub max_instance_reuse: Option<usize>,
    pub max_instance_concurrent_reuse: Option<usize>,
    pub max_concurrent_requests: usize,
    pub max_concurrent_connections: usize,
    /// Bytes of memory each instance may use.
    pub max_memory_size: Option<usize>,
}

struct Host {
    table: ResourceTable,
    ctx: WasiCtx,
    http: WasiHttpCtx,
    limits: StoreLimits,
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

thread_local! {
    /// When the poll of an instance running here began, and how long earlier
    /// polls took for the request it computes.
    static POLLED: Cell<Option<(Instant, Duration)>> = const { Cell::new(None) };
}

/// Measures the time an instance is polled (`end_request`).
struct Timed<F> {
    spent: Duration,
    fut: Pin<Box<F>>,
}

impl<F: Future<Output = ()>> Future for Timed<F> {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        POLLED.set(Some((Instant::now(), self.spent)));
        let r = self.fut.as_mut().poll(cx);
        if let Some((start, spent)) = POLLED.take() {
            self.spent = spent + start.elapsed();
        }
        r
    }
}

/// The time the running instance was polled since the last call.
fn end_request() -> Option<Duration> {
    let (start, spent) = POLLED.get()?;
    let now = Instant::now();
    POLLED.set(Some((now, Duration::ZERO)));
    Some(spent + (now - start))
}

/// Requests that take this long to compute gain from running in one go: the
/// ticker would stop most of them once, which helps nobody when those that
/// wait take as long.
const EVEN: std::ops::Range<Duration> = Duration::from_micros(250)..Duration::from_micros(1500);
/// Ticks such a request may run.
const EVEN_SLICE: u32 = 2;
/// Not for this many ticks after a shorter one: it would wait behind all of
/// them, while requests that are stopped let the later ones pass.
const SHORT_TICKS: u32 = 256;

/// How many requests took how long to compute.
#[derive(Default)]
struct Lengths {
    short: AtomicU64,
    even: AtomicU64,
    long: AtomicU64,
}

impl Lengths {
    fn add(&self, d: Duration) {
        let n = if d < EVEN.start {
            &self.short
        } else if d < EVEN.end {
            &self.even
        } else {
            &self.long
        };
        n.fetch_add(1, Ordering::Relaxed);
    }
}

/// The ticker's view of `Lengths`.
#[derive(Default)]
struct Recent {
    seen: [u64; 3],
    /// Ticks left since a short one.
    short: u32,
    /// Sums that halve in about 11 ticks.
    even: f64,
    long: f64,
}

impl Recent {
    /// For every tick: how many ticks a task may run while others wait.
    fn slice(&mut self, l: &Lengths) -> u32 {
        let now = [&l.short, &l.even, &l.long].map(|n| n.load(Ordering::Relaxed));
        let new = |i: usize| (now[i] - self.seen[i]) as f64;
        self.short = if new(0) > 0.0 { SHORT_TICKS } else { self.short.saturating_sub(1) };
        self.even += new(1) - self.even / 16.0;
        self.long += new(2) - self.long / 16.0;
        self.seen = now;
        if self.short == 0 && self.even > 1.0 && self.even > 7.0 * self.long { EVEN_SLICE } else { 0 }
    }
}

struct Server {
    spawner: Spawner,
    lengths: Option<Arc<Lengths>>,
    /// Instances yield every `YIELD_EVERY`.
    preempt: bool,
    /// Instances yield every `YIELD_EVERY` (to tokio) only so that timeouts
    /// can drop them, when `preempt` is off.
    yield_for_timeouts: bool,
    /// Requests handled at a time.
    requests: Semaphore,
    /// Instances the pool has room for. Yielding requests can leave more
    /// unfinished than that; the rest wait here for one to finish.
    instances: Arc<Semaphore>,
    /// Kept until the last instance is gone (workers hold the handler).
    _active: mpsc::Sender<()>,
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
        let mut limits = StoreLimitsBuilder::new();
        if let Some(bytes) = self.args.max_memory_size {
            limits = limits.memory_size(bytes);
        }
        let host = Host { table: ResourceTable::new(), ctx: wasi.build(), http: WasiHttpCtx::new(), limits: limits.build() };
        let mut store = Store::new(&self.engine, host);
        if self.args.max_memory_size.is_some() {
            store.limiter(|host| &mut host.limits);
        }
        if self.preempt {
            if matches!(self.spawner, Spawner::Greent { .. }) {
                // A yield from a used-up time slice goes to the global queue,
                // behind requests that I/O woke; a plain self-wake would go to
                // this worker's local queue, ahead of them.
                store.epoch_deadline_callback(|_| {
                    greent_wasmtime::executor::yield_to_global();
                    Ok(wasmtime::UpdateDeadline::Yield(1))
                });
            } else {
                store.epoch_deadline_async_yield_and_update(1);
            }
        } else if self.yield_for_timeouts {
            store.epoch_deadline_async_yield_and_update(1);
        }
        Ok(store)
    }
}

impl HandlerState for Server {
    type StoreData = Host;
    type WorkerExpiration = Expiration;
    type WorkerState = Worker;

    async fn instantiate(&self) -> wasmtime::Result<Instance<Host, Expiration, Worker>> {
        let slot = self.instances.clone().acquire_owned().await?;
        let instance_id = self.next_instance.fetch_add(1, Ordering::Relaxed);
        let mut store = self.new_store(instance_id)?;
        let proxy = self.pre.instantiate_async(&mut store).await?;
        let request = self.args.timeout.unwrap_or(Duration::MAX);
        Ok(Instance {
            store,
            proxy,
            view: WasiHttpView::http,
            expiration: Expiration {
                idle: self.args.idle_instance_timeout,
                request,
                post_return: self.args.post_return_timeout.unwrap_or(request),
                sleep: Box::pin(tokio::time::sleep(Duration::MAX)),
            },
            state: Worker {
                max_reuse: self.max_reuse,
                max_concurrent_reuse: self.max_concurrent_reuse,
                request_timeout: request,
                lengths: self.lengths.clone(),
                began: Default::default(),
                _slot: slot,
            },
        })
    }

    fn spawn_worker(&self, worker: impl Future<Output = ()> + Send + 'static) {
        if self.lengths.is_some() {
            self.spawner.spawn(Timed { spent: Duration::ZERO, fut: Box::pin(worker) });
        } else {
            self.spawner.spawn(worker);
        }
    }
}

/// Drops an instance idle for `idle`, with a request outstanding for
/// `request`, or running for `post_return` after its last response
/// (`Duration::MAX`: no limit). Polled outside the instance's event loop, so
/// it applies to a guest that never yields too (it is preempted).
struct Expiration {
    idle: Duration,
    request: Duration,
    post_return: Duration,
    sleep: Pin<Box<tokio::time::Sleep>>,
}

impl WorkerExpiration for Expiration {
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>, status: WorkerStatus, start: Instant) -> Poll<()> {
        let timeout = match status {
            WorkerStatus::Idle => self.idle,
            WorkerStatus::Requests => self.request,
            WorkerStatus::PostReturn => self.post_return,
        };
        let Some(deadline) = start.checked_add(timeout) else { return Poll::Pending };
        let deadline = tokio::time::Instant::from_std(deadline);
        if self.sleep.deadline() != deadline {
            self.sleep.as_mut().reset(deadline);
        }
        self.sleep.as_mut().poll(cx)
    }
}

struct Worker {
    max_reuse: usize,
    max_concurrent_reuse: usize,
    request_timeout: Duration,
    lengths: Option<Arc<Lengths>>,
    /// Whether it got a request.
    began: AtomicBool,
    /// Its place in the pool, given back after `WorkerState::drop` has
    /// dropped the store.
    _slot: OwnedSemaphorePermit,
}

impl Worker {
    /// Counts the request that was running, if any.
    fn count(&self) {
        if let Some(l) = &self.lengths
            && let Some(d) = end_request()
            && self.began.swap(true, Ordering::Relaxed)
        {
            l.add(d);
        }
    }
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
        self.count();
        // `Expiration` enforces the same limit when this cannot be polled.
        Box::pin(tokio::time::sleep(self.request_timeout))
    }

    fn drop(&self, store: Store<Host>, result: wasmtime::Result<()>) {
        self.count();
        if let Err(e) = result {
            eprintln!("greent serve: instance failed: {e:?}");
        }
        drop(store);
    }
}

#[cfg(unix)]
fn async_preemption_supported() -> bool {
    greent_wasmtime::preempt::SUPPORTED
}
#[cfg(not(unix))]
fn async_preemption_supported() -> bool {
    false
}

/// How many instances needing `each` fit in `pool` at once (at least one: a
/// component that does not fit at all fails with Wasmtime's own error).
fn live_instances(pool: &wasmtime::PoolingAllocationConfig, each: &wasmtime::ResourcesRequired) -> usize {
    let room = pool.get_total_component_instances().min(pool.get_total_stacks());
    let memories = pool.get_total_memories().checked_div(each.num_memories).unwrap_or(room);
    let tables = pool.get_total_tables().checked_div(each.num_tables).unwrap_or(room);
    room.min(memories).min(tables).max(1) as usize
}

/// Serves `bytes` (a wasi:http component) on `args.addr` until killed.
/// GREENT_SERVE_PREEMPT=false turns the yields off,
/// GREENT_SERVE_ASYNC_PREEMPTION=false yields through epoch checks compiled
/// into the wasm instead of signals, and GREENT_SERVE_EXECUTOR=tokio runs
/// everything on tokio (with epoch checks), for comparison.
pub fn run(bytes: &[u8], args: ServeArgs) -> wasmtime::Result<()> {
    let preempt = std::env::var("GREENT_SERVE_PREEMPT").map_or(true, |v| v != "false");
    let greent_executor = std::env::var("GREENT_SERVE_EXECUTOR").map_or(true, |v| v != "tokio");
    // As for modules (docs/10): a signal stops the wasm instead of epoch
    // checks compiled into it; needs greent's executor, which sends it.
    let async_preemption = preempt
        && greent_executor
        && cfg!(unix)
        && async_preemption_supported()
        && std::env::var("GREENT_SERVE_ASYNC_PREEMPTION").map_or(true, |v| v != "false");
    let mut config = Config::new();
    config.wasm_component_model(true).wasm_component_model_async(true);
    // Wasmtime serve's default where the address space allows it: instances
    // come from preallocated slots instead of mmap per request.
    let mut pool = wasmtime::PoolingAllocationConfig::default();
    // Core instances are only counted, not preallocated.
    pool.total_core_instances(u32::MAX).total_tables(POOL_TABLES);
    // Giving a request's pages back to the OS interrupts every core that runs
    // greent, so the pages it wrote are restored in place instead. Only where
    // the kernel can list those pages (Linux 6.7).
    if wasmtime::PoolingAllocationConfig::is_pagemap_scan_available() {
        pool.linear_memory_keep_resident(KEEP_MEMORY)
            .table_keep_resident(KEEP_TABLE)
            .pagemap_scan(wasmtime::Enabled::Auto);
    }
    config.allocation_strategy(pool.clone());
    // A long request would otherwise keep its thread until it finishes, and
    // the requests queued behind it wait (Wasmtime serve does this only with
    // a timeout, and then traps instead of yielding).
    // Timeouts are checked when the guest yields, at least this often.
    let timeout_check =
        [args.timeout, args.post_return_timeout].into_iter().flatten().min().map(|t| t.min(TIMEOUT_CHECK_EVERY));
    let yield_for_timeouts = !preempt && timeout_check.is_some();
    config.epoch_interruption(preempt || yield_for_timeouts).async_preemption(async_preemption);
    greent_wasmtime::cpu::Cpu::from_env()?.configure(&mut config);
    let engine = Engine::new(&config)?;
    let component = greent_wasmtime::embed::component(&engine, bytes)?;
    #[cfg(unix)]
    if async_preemption {
        let text = component.text().as_ptr() as usize;
        greent_wasmtime::preempt::install(component.functions().map(|f| text + f.offset..text + f.offset + f.len).collect())?;
        // The signal handler keeps telling wasm code by these addresses.
        std::mem::forget(component.clone());
    }
    let live_instances = live_instances(&pool, &component.resources_required().module_resources);
    let mut linker = Linker::new(&engine);
    // All of WASI plus HTTP, as Wasmtime serve gives with `-Scli`: a guest
    // built with Rust's std for wasm32-wasip2 imports more than the `proxy` world.
    wasmtime_wasi::p2::add_to_linker_async(&mut linker)?;
    wasmtime_wasi::p3::add_to_linker(&mut linker)?;
    wasmtime_wasi_http::p2::add_only_http_to_linker_async(&mut linker)?;
    wasmtime_wasi_http::p3::add_to_linker(&mut linker)?;
    let pre = linker.instantiate_pre(&component)?;
    let (pre, max_reuse, max_concurrent_reuse) = match wasmtime_wasi_http::p3::bindings::ServicePre::new(pre.clone()) {
        Ok(p3) => (
            ProxyPre::P3(p3),
            args.max_instance_reuse.unwrap_or(P3_MAX_INSTANCE_REUSE),
            args.max_instance_concurrent_reuse.unwrap_or(P3_MAX_INSTANCE_CONCURRENT_REUSE),
        ),
        Err(_) => (
            ProxyPre::P2(wasmtime_wasi_http::p2::bindings::ProxyPre::new(pre)?),
            args.max_instance_reuse.unwrap_or(P2_MAX_INSTANCE_REUSE),
            1,
        ),
    };
    if preempt || yield_for_timeouts {
        let engine = engine.clone();
        std::thread::Builder::new().name("greent-epoch".into()).spawn(move || {
            loop {
                std::thread::sleep(YIELD_EVERY);
                engine.increment_epoch();
            }
        })?;
    }
    let addr = args.addr;
    let shutdown_addr = args.shutdown_addr;
    let connections = Arc::new(Semaphore::new(args.max_concurrent_connections));
    // Every connection and the handler hold a sender; `recv` returns `None`
    // once all are dropped.
    let (active, drained) = mpsc::channel(1);
    // Idle workers wait for I/O themselves, which needs the ticker below;
    // GREENT_SERVE_WORKER_IO=false leaves I/O to a thread of its own. macOS
    // wakes a thread so cheaply that it gains nothing.
    let worker_io = async_preemption
        && std::env::var("GREENT_SERVE_WORKER_IO").map_or(cfg!(target_os = "linux"), |v| v != "false");
    let lengths = async_preemption.then(Arc::<Lengths>::default);
    let (runtime, spawner) = if greent_executor {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        let io = runtime.handle().clone();
        let exec = Executor::new(std::thread::available_parallelism()?.get(), None);
        exec.steal_at_once();
        if let Some(lengths) = lengths.clone() {
            exec.preempt_for_wakes(PREEMPT_AFTER);
            if worker_io {
                exec.defer_wakes_when_alone();
            }
            // Signals only workers running a task while others wait, and with
            // timeouts every worker running one now and then: the timeouts
            // are checked when the guest yields.
            let check_every = timeout_check.map(|d| (d.as_nanos() / YIELD_EVERY.as_nanos()).max(1));
            let exec = exec.clone();
            std::thread::Builder::new().name("greent-preempt".into()).spawn(move || {
                let mut ticks: u128 = 0;
                let mut recent = Recent::default();
                let mut slices = Default::default();
                let mut quiet = 0;
                loop {
                    exec.next_tick(YIELD_EVERY, &mut quiet);
                    ticks += 1;
                    exec.io_tick();
                    exec.tick();
                    let slice = recent.slice(&lengths);
                    match check_every {
                        Some(n) if ticks % n == 0 => exec.preempt_all(),
                        _ => exec.preempt_long_running(&mut slices, slice),
                    }
                }
            })?;
        }
        (runtime, Spawner::Greent { exec, io })
    } else {
        (tokio::runtime::Builder::new_multi_thread().enable_all().build()?, Spawner::Tokio)
    };
    let handler = ProxyHandler::new(Server {
        spawner: spawner.clone(),
        lengths,
        preempt,
        yield_for_timeouts,
        requests: Semaphore::new(args.max_concurrent_requests),
        instances: Arc::new(Semaphore::new(live_instances)),
        _active: active.clone(),
        engine,
        pre,
        args,
        max_reuse,
        max_concurrent_reuse,
        next_instance: AtomicU64::new(0),
    });
    match &spawner {
        Spawner::Tokio => runtime.block_on(serve(addr, shutdown_addr, handler, spawner, connections, active, drained)),
        Spawner::Greent { exec, io } => {
            // The current-thread runtime handles sockets and timers while it
            // blocks; the accept loop itself runs on this thread.
            if worker_io {
                let runtime = Arc::new(runtime);
                let poll = runtime.clone();
                exec.drive_io(
                    Box::new(move |fut| runtime.block_on(fut)),
                    Box::new(move || poll.block_on(tokio::task::yield_now())),
                );
            } else {
                std::thread::Builder::new()
                    .name("greent-io".into())
                    .spawn(move || runtime.block_on(std::future::pending::<()>()))?;
            }
            let _in_tokio = io.enter();
            exec.block_on(serve(addr, shutdown_addr, handler, spawner.clone(), connections, active, drained))
        }
    }
}

async fn serve(
    addr: SocketAddr,
    shutdown_addr: Option<SocketAddr>,
    handler: ProxyHandler<Server>,
    spawner: Spawner,
    connections: Arc<Semaphore>,
    active: mpsc::Sender<()>,
    mut drained: mpsc::Receiver<()>,
) -> wasmtime::Result<()> {
    let socket = match addr {
        SocketAddr::V4(_) => tokio::net::TcpSocket::new_v4()?,
        SocketAddr::V6(_) => tokio::net::TcpSocket::new_v6()?,
    };
    socket.set_reuseaddr(true)?;
    socket.bind(addr)?;
    let listener = socket.listen(LISTEN_BACKLOG)?;
    eprintln!("Serving HTTP on http://{}/", listener.local_addr()?);
    let (stop, stopped) = watch::channel(false);
    let stop = Arc::new(stop);
    {
        let stop = stop.clone();
        spawner.spawn(async move {
            shutdown_signal().await;
            stop.send_replace(true);
        });
    }
    if let Some(shutdown_addr) = shutdown_addr {
        let listener = tokio::net::TcpListener::bind(shutdown_addr).await?;
        eprintln!("Listening for shutdown on tcp://{}/", listener.local_addr()?);
        let stop = stop.clone();
        spawner.spawn(async move {
            let _ = listener.accept().await;
            stop.send_replace(true);
        });
    }
    let handler = Arc::new(handler);
    loop {
        let mut shutdown = stopped.clone();
        let (permit, stream) = tokio::select! {
            _ = stop_requested(&mut shutdown) => break,
            accepted = async {
                let permit = connections.clone().acquire_owned().await?;
                let (stream, _) = listener.accept().await?;
                wasmtime::Result::<_>::Ok((permit, stream))
            } => accepted?,
        };
        // hyper writes a response's head and body as separate buffers; with
        // Nagle's algorithm the second write waits for the first one's ACK.
        stream.set_nodelay(true)?;
        let handler = handler.clone();
        let executor = spawner.clone();
        let active = active.clone();
        let mut shutdown = stopped.clone();
        spawner.spawn(async move {
            let service = hyper::service::service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
                let handler = handler.clone();
                async move {
                    let server = handler.state();
                    let _request = server.requests.acquire().await.expect("never closed");
                    let mut req = req.map(|body| body.map_err(Into::into).boxed_unsync());
                    // Repeating a name on the command line gives several values.
                    for (name, _) in &server.args.headers {
                        req.headers_mut().remove(name);
                    }
                    for (name, value) in &server.args.headers {
                        req.headers_mut().append(name.clone(), value.clone());
                    }
                    Ok::<_, std::convert::Infallible>(match handler.handle((), req).await {
                        Ok(response) => response,
                        Err(e) => error_response(e),
                    })
                }
            });
            let builder = auto::Builder::new(executor);
            let mut conn = std::pin::pin!(builder.serve_connection(TokioIo::new(stream), service));
            // On shutdown, finish the requests in flight and close.
            let result = tokio::select! {
                result = conn.as_mut() => result,
                _ = stop_requested(&mut shutdown) => {
                    conn.as_mut().graceful_shutdown();
                    conn.await
                }
            };
            if let Err(e) = result {
                eprintln!("greent serve: connection: {e}");
            }
            drop((permit, active));
        });
    }
    drop((handler, active, listener));
    eprintln!("Waiting for connections and instances to finish, ctrl-c again to quit sooner...");
    tokio::select! {
        _ = shutdown_signal() => {}
        _ = drained.recv() => {}
    }
    Ok(())
}

/// Resolves once a shutdown is requested (the guard `wait_for` returns is not `Send`).
async fn stop_requested(stopped: &mut watch::Receiver<bool>) {
    let _ = stopped.wait_for(|stop| *stop).await;
}

/// ctrl-c or, on Unix, SIGTERM (as systemd and docker send).
async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("a SIGTERM handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_of_even_length_run_in_one_go() {
        let us = Duration::from_micros;
        let (l, mut r) = (Lengths::default(), Recent::default());
        assert_eq!(r.slice(&l), 0);
        for _ in 0..8 {
            l.add(us(800));
        }
        assert_eq!(r.slice(&l), EVEN_SLICE);
        // One in eight may be longer, not more.
        l.add(us(5000));
        assert_eq!(r.slice(&l), EVEN_SLICE);
        l.add(us(5000));
        assert_eq!(r.slice(&l), 0);
        // A short one stops it for a while.
        let mut r = Recent::default();
        let l = Lengths::default();
        l.add(us(20));
        for _ in 0..SHORT_TICKS {
            l.add(us(800));
            assert_eq!(r.slice(&l), 0);
        }
        l.add(us(800));
        assert_eq!(r.slice(&l), EVEN_SLICE);
        // So does having nothing to do.
        for _ in 0..100 {
            r.slice(&l);
        }
        assert_eq!(r.slice(&l), 0);
    }

    #[test]
    fn live_instances_fit_in_the_pool() {
        let mut pool = wasmtime::PoolingAllocationConfig::default();
        pool.total_component_instances(100).total_stacks(90).total_memories(80).total_tables(120);
        let live = |num_memories, num_tables| {
            let each = wasmtime::ResourcesRequired {
                num_memories,
                num_tables,
                max_initial_memory_size: None,
                max_initial_table_size: None,
                size_of_vmctx: 0,
            };
            live_instances(&pool, &each)
        };
        assert_eq!(live(0, 0), 90);
        assert_eq!(live(1, 1), 80);
        assert_eq!(live(1, 3), 40);
        assert_eq!(live(1, 200), 1);
    }

    #[test]
    fn durations_take_a_unit_or_seconds() {
        assert_eq!(parse_duration("5"), Ok(Duration::from_secs(5)));
        assert_eq!(parse_duration("250ms"), Ok(Duration::from_millis(250)));
        assert_eq!(parse_duration("100us"), Ok(Duration::from_micros(100)));
        assert_eq!(parse_duration("10ns"), Ok(Duration::from_nanos(10)));
        assert!(parse_duration("1m").is_err());
        assert!(parse_duration("ms").is_err());
    }

    #[test]
    fn sizes_take_bytes_or_a_binary_suffix() {
        assert_eq!(parse_size("65536"), Ok(65536));
        assert_eq!(parse_size("64K"), Ok(64 << 10));
        assert_eq!(parse_size("2MiB"), Ok(2 << 20));
        assert_eq!(parse_size("1G"), Ok(1 << 30));
        assert!(parse_size("1T").is_err());
        assert!(parse_size(&format!("{}G", usize::MAX)).is_err());
    }

    #[test]
    fn headers_split_at_the_first_colon() {
        let (name, value) = parse_header("x-a: b: c").unwrap();
        assert_eq!((name.as_str(), value.to_str().unwrap()), ("x-a", "b: c"));
        assert!(parse_header("no colon").is_err());
    }
}
