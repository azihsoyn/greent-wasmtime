//! Components (WASI 0.2 and 0.3): run with Wasmtime's own WASI
//! (`wasmtime-wasi`) on one thread, except the threads of
//! shared-everything-threads' `shared` spawns, which run in parallel, one OS
//! thread each (docs/17).

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, Weak};
use wasmtime::component::{Component, Linker, ResourceTable, SharedThread, SharedThreadSpawner};
use wasmtime::{Config, Engine, Store};
use wasmtime_wasi::{FsPerms, I32Exit, WasiCtx, WasiCtxView, WasiView};
use wasmparser::{CanonicalFunction, Parser, Payload};

/// What the command line gives a component.
#[derive(Default)]
pub struct ComponentArgs {
    pub dirs: Vec<(String, String)>,
    pub env: Vec<(String, String)>,
    /// The program name first, as for a module.
    pub args: Vec<String>,
    /// Bytes each memory may grow to.
    pub max_memory_size: Option<usize>,
    /// TCP and UDP sockets on the host's network.
    pub inherit_network: bool,
    pub allow_ip_name_lookup: bool,
    /// Resources the guest may hold at once (WASI's and the async ABI's).
    pub max_resources: Option<usize>,
}

struct Host {
    ctx: WasiCtx,
    table: ResourceTable,
    limits: wasmtime::StoreLimits,
}

impl WasiView for Host {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView { ctx: &mut self.ctx, table: &mut self.table }
    }
}

/// Runs the component's `wasi:cli/run` and returns the exit code: the WASI 0.3
/// one if the component exports it, else the WASI 0.2 one.
pub fn run(bytes: &[u8], args: &ComponentArgs) -> wasmtime::Result<i32> {
    let mut config = Config::new();
    config.wasm_component_model(true).wasm_component_model_async(true);
    // shared-everything-threads' thread.spawn-ref / spawn-indirect run as
    // cooperative threads of the component's store, or with `shared` in
    // parallel in stores of their own, which share the core instance through
    // the pinned store context (docs/17).
    config
        .wasm_component_model_threading(true)
        .wasm_shared_everything_threads(true)
        .wasm_threads(true)
        .shared_memory(true)
        .wasm_function_references(true)
        .wasm_gc(true);
    let parallel = has_shared_spawns(bytes);
    if parallel {
        config.pinned_store_context(true);
    }
    let engine = Engine::new(&config)?;
    let component = Component::new(&engine, bytes)?;
    let mut linker = Linker::new(&engine);
    // A 0.3 program built by Rust's wasm32-wasip2 target imports 0.2 too.
    wasmtime_wasi::p2::add_to_linker_async(&mut linker)?;
    wasmtime_wasi::p3::add_to_linker(&mut linker)?;
    let mut wasi = WasiCtx::builder();
    wasi.inherit_stdio().args(&args.args).envs(&args.env);
    if args.inherit_network {
        // TCP and UDP are off by default; the Wasmtime CLI turns both on too.
        wasi.inherit_network().allow_tcp(true).allow_udp(true);
    }
    wasi.allow_ip_name_lookup(args.allow_ip_name_lookup);
    for (host, guest) in &args.dirs {
        wasi.preopened_dir(host, guest, FsPerms::ReadWrite)?;
    }
    let mut limits = wasmtime::StoreLimitsBuilder::new();
    if let Some(bytes) = args.max_memory_size {
        limits = limits.memory_size(bytes);
    }
    let mut store = Store::new(&engine, Host { ctx: wasi.build(), table: ResourceTable::new(), limits: limits.build() });
    if args.max_memory_size.is_some() {
        store.limiter(|host| &mut host.limits);
    }
    if let Some(max) = args.max_resources {
        store.data_mut().table.set_max_capacity(max);
        if let Some(table) = store.concurrent_resource_table() {
            table.set_max_capacity(max);
        }
    }
    let spawner = Arc::new_cyclic(|me| Spawner {
        engine: engine.clone(),
        me: me.clone(),
        next: AtomicU32::new(0),
        trap: Mutex::new(None),
    });
    if parallel {
        store.set_shared_thread_spawner(spawner.clone());
    }
    // wasmtime-wasi's host functions run on tokio.
    let result = wasmtime_wasi::runtime::in_tokio(async {
        let instance = linker.instantiate_async(&mut store, &component).await?;
        if let Ok(command) = wasmtime_wasi::p3::bindings::Command::new(&mut store, &instance) {
            store.run_concurrent(async |store| command.wasi_cli_run().call_run(store).await).await?
        } else {
            wasmtime_wasi::p2::bindings::Command::new(&mut store, &instance)?
                .wasi_cli_run()
                .call_run(&mut store)
                .await
        }
    });
    // Threads still running end with the process, as native threads do when
    // main returns; their instance must outlive them.
    if Arc::strong_count(&spawner) > 1 {
        std::mem::forget(store);
    }
    if let Some(trap) = spawner.trap.lock().unwrap().take() {
        return Err(trap);
    }
    match result {
        Ok(Ok(())) => Ok(0),
        Ok(Err(())) => Ok(1),
        Err(e) => match e.downcast_ref::<I32Exit>() {
            Some(exit) => Ok(exit.0),
            None => Err(e),
        },
    }
}

/// Whether the component (or one nested in it) has a `shared` spawn.
fn has_shared_spawns(bytes: &[u8]) -> bool {
    Parser::new(0).parse_all(bytes).any(|payload| match payload {
        Ok(Payload::ComponentCanonicalSection(section)) => section.into_iter().any(|f| {
            matches!(
                f,
                Ok(CanonicalFunction::ThreadSpawnRef { shared: true, .. }
                    | CanonicalFunction::ThreadSpawnIndirect { shared: true, .. })
            )
        }),
        _ => false,
    })
}

/// Thread indices of `shared` spawns start here, above those the component's
/// store gives its cooperative threads.
const FIRST_SHARED_THREAD_INDEX: u32 = 1 << 30;

/// Runs each `shared` spawn's thread on an OS thread of its own, in a store
/// of its own. Each running thread holds a reference.
struct Spawner {
    engine: Engine,
    me: Weak<Spawner>,
    next: AtomicU32,
    /// The first thread's trap, which fails the run.
    trap: Mutex<Option<wasmtime::Error>>,
}

impl SharedThreadSpawner for Spawner {
    fn spawn(&self, thread: SharedThread) -> wasmtime::Result<u32> {
        let index = FIRST_SHARED_THREAD_INDEX + self.next.fetch_add(1, Ordering::Relaxed);
        let me = self.me.upgrade().expect("a spawner outlives its stores");
        std::thread::Builder::new().name(format!("wasm-thread-{index}")).spawn(move || {
            let mut store = Store::new(&me.engine, ());
            store.set_shared_thread_spawner(me.clone());
            // SAFETY: `run` keeps the component's store while threads run.
            let result = unsafe { thread.prepare(&mut store) }.and_then(|(func, arg)| func.call(&mut store, arg));
            if let Err(e) = result {
                me.trap.lock().unwrap().get_or_insert(e);
            }
        })?;
        Ok(index)
    }

    fn available_parallelism(&self) -> u32 {
        std::thread::available_parallelism().map_or(1, |n| n.get() as u32)
    }
}
