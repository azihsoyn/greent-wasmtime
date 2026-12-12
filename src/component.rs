//! Components (WASI 0.2 and 0.3): run with Wasmtime's own WASI
//! (`wasmtime-wasi`) on one thread, except the threads of
//! shared-everything-threads' `shared` spawns, which run in parallel as green
//! threads on greent's M:N executor (docs/17).

use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
use std::time::Duration;
use wasmtime::component::{Component, Linker, ResourceTable, SharedThread, SharedThreadSpawner};
use greent_wasmtime::executor::Executor;
use greent_wasmtime::parker::{Parker, WaiterHandle};
use wasmtime::{Config, Engine, Store, UpdateDeadline};
use wasmtime_wasi::{FsPerms, I32Exit, WasiCtx, WasiCtxView, WasiView};
use wasmparser::{CanonicalFunction, CompositeInnerType, Parser, Payload};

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
    if has_shared_spawns(bytes)
        && let Some(code) = run_with(bytes, args, true)?
    {
        return Ok(code);
    }
    Ok(run_with(bytes, args, false)?.expect("only the pinned store context is refused"))
}

/// Whether the error is the pinned store context's refusal (of this target,
/// or of a component whose instances it cannot hold in one store).
fn pinned_refusal(e: &wasmtime::Error) -> bool {
    format!("{e:?}").contains("pinned_store_context")
}

/// As `run`, with `shared` spawns in parallel if `parallel`. `None` if the
/// pinned store context, which that needs, refused the component before it
/// ran: it then runs with cooperative threads.
fn run_with(bytes: &[u8], args: &ComponentArgs, parallel: bool) -> wasmtime::Result<Option<i32>> {
    let refused = |e: wasmtime::Error| if parallel && pinned_refusal(&e) { Ok(None) } else { Err(e) };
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
    // Parallel threads see each other's GC objects through one heap, which
    // only the copying collector can share; a collection stops every store at
    // an epoch check.
    let shared_gc = parallel && uses_gc(bytes);
    if parallel {
        // Green threads give up their worker at epoch checks.
        config.pinned_store_context(true).epoch_interruption(true);
        // Each thread's store would map a fiber stack and unmap it after.
        let stacks = Arc::new(greent_wasmtime::stack_cache::StackCache::default());
        config.with_host_stack(Arc::new(greent_wasmtime::stack_cache::CachedStackCreator(stacks)));
    }
    if shared_gc {
        config.collector(wasmtime::Collector::Copying);
    }
    let engine = match Engine::new(&config) {
        Ok(engine) => engine,
        Err(e) => return refused(e),
    };
    let component = match Component::new(&engine, bytes) {
        Ok(component) => component,
        Err(e) => return refused(e),
    };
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
    let gc = if shared_gc {
        let heap = wasmtime::SharedGcHeap::new(&engine, SHARED_GC_HEAP_SIZE)?;
        let gate = Arc::new(GcGate::default());
        heap.set_stop_the_world(Arc::new(GateStopper(gate.clone(), engine.clone())));
        gate.attach(&mut store, &heap)?;
        Some((heap, gate))
    } else {
        None
    };
    let spawner = Arc::new_cyclic(|me| Spawner {
        engine: engine.clone(),
        me: me.clone(),
        next: AtomicU32::new(0),
        gc: gc.clone(),
        executor: OnceLock::new(),
        parker: Arc::new(MemoryParker(Parker::new(PARKER_SHARDS))),
    });
    if parallel {
        store.set_shared_thread_spawner(spawner.clone());
        // Waits of every store park in one parker, so a notify from any store
        // wakes them.
        store.set_waitqueue_parker(spawner.parker.clone());
        if gc.is_none() {
            store.set_epoch_deadline(1);
            store.epoch_deadline_callback(|_| Ok(UpdateDeadline::Continue(1)));
        }
    }
    // wasmtime-wasi's host functions run on tokio.
    let gate = gc.as_ref().map(|(_, gate)| gate.clone());
    let result = wasmtime_wasi::runtime::in_tokio(gated(gate, async {
        let instance = match linker.instantiate_async(&mut store, &component).await {
            Ok(instance) => instance,
            Err(e) => return refused(e).map(|_| None),
        };
        Ok(Some(if let Ok(command) = wasmtime_wasi::p3::bindings::Command::new(&mut store, &instance) {
            store.run_concurrent(async |store| command.wasi_cli_run().call_run(store).await).await??
        } else {
            wasmtime_wasi::p2::bindings::Command::new(&mut store, &instance)?
                .wasi_cli_run()
                .call_run(&mut store)
                .await?
        }))
    }));
    // Threads still running end with the process, as native threads do when
    // main returns; their instance must outlive them.
    if Arc::strong_count(&spawner) > 1 {
        std::mem::forget(store);
    }
    match result {
        Ok(None) => Ok(None),
        Ok(Some(Ok(()))) => Ok(Some(0)),
        Ok(Some(Err(()))) => Ok(Some(1)),
        Err(e) => match e.downcast_ref::<I32Exit>() {
            Some(exit) => Ok(Some(exit.0)),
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

/// Runs each `shared` spawn's thread as a green thread on greent's M:N
/// executor, in a store of its own. Each running thread holds a reference.
struct Spawner {
    engine: Engine,
    me: Weak<Spawner>,
    next: AtomicU32,
    /// The run's shared GC heap and the gate that stops the stores for its
    /// collections, if a core module uses GC.
    gc: Option<(wasmtime::SharedGcHeap, Arc<GcGate>)>,
    /// Started with the first thread, with the ticker that moves the epoch on.
    executor: OnceLock<Arc<Executor>>,
    parker: Arc<MemoryParker>,
}

impl Spawner {
    fn executor(&self) -> &Arc<Executor> {
        self.executor.get_or_init(|| {
            let engine = self.engine.clone();
            // Threads still running end with the process (see `run_with`).
            std::thread::Builder::new()
                .name("greent-epoch".into())
                .spawn(move || {
                    loop {
                        std::thread::sleep(greent_wasmtime::embed::DEFAULT_TICK);
                        engine.increment_epoch();
                    }
                })
                .expect("spawn the epoch ticker");
            Executor::new(self.available_parallelism() as usize, None)
        })
    }
}

/// A store for a thread of `spawner`'s run.
fn new_thread_store(spawner: &Arc<Spawner>) -> wasmtime::Result<Store<()>> {
    let mut store = Store::new(&spawner.engine, ());
    store.set_shared_thread_spawner(spawner.clone());
    store.set_waitqueue_parker(spawner.parker.clone());
    let gate = match &spawner.gc {
        Some((heap, gate)) => {
            gate.attach(&mut store, heap)?;
            Some(gate.clone())
        }
        None => None,
    };
    // Gives up the worker at each epoch tick, after any collection.
    store.set_epoch_deadline(1);
    store.epoch_deadline_callback(move |_| {
        if let Some(gate) = &gate {
            gate.stop_if_pending();
        }
        Ok(UpdateDeadline::YieldCustom(1, Box::pin(greent_wasmtime::sched::yield_global())))
    });
    Ok(store)
}

impl SharedThreadSpawner for Spawner {
    fn spawn(&self, thread: SharedThread) -> wasmtime::Result<u32> {
        let index = FIRST_SHARED_THREAD_INDEX + self.next.fetch_add(1, Ordering::Relaxed);
        let me = self.me.upgrade().expect("a spawner outlives its stores");
        // The store is made when the thread first runs: threads waiting for a
        // worker hold only their start.
        let gate = me.gc.as_ref().map(|(_, gate)| gate.clone());
        self.executor().spawn(gated(gate, async move {
            let result = match new_thread_store(&me) {
                // SAFETY: `run` keeps the component's store while threads run.
                Ok(mut store) => match unsafe { thread.prepare(&mut store) } {
                    // Boxed: inline, the call's large future would be in the
                    // task of every thread still waiting for a worker.
                    Ok((func, arg)) => Box::pin(func.call_async(&mut store, arg)).await,
                    Err(e) => Err(e),
                },
                Err(e) => Err(e),
            };
            // A trap ends the component instance, and with it every thread
            // and the run, as a trap of the main thread does.
            if let Err(e) = result {
                eprintln!("Error: {e:?}");
                std::process::exit(1);
            }
        }));
        Ok(index)
    }

    fn available_parallelism(&self) -> u32 {
        std::thread::available_parallelism().map_or(1, |n| n.get() as u32)
    }
}

/// Queues of the run's parked waits: `memory.atomic.wait` (keyed by the
/// atomic's host address) and waitqueue waits, of every store.
struct MemoryParker(Parker);

impl wasmtime::WaitqueueParker for MemoryParker {
    fn wait<'a>(
        &'a self,
        key: u64,
        still_expected: Box<dyn FnOnce() -> bool + Send + 'a>,
        timeout: Option<Duration>,
    ) -> std::pin::Pin<Box<dyn Future<Output = wasmtime::Result<u32>> + Send + 'a>> {
        Box::pin(async move {
            let waiter = WaiterHandle::new();
            Ok(self.0.wait(waiter.get(), key, still_expected, timeout).await as u32)
        })
    }

    fn notify(&self, key: u64, count: u32) -> u32 {
        self.0.notify(key, count)
    }
}

const PARKER_SHARDS: usize = greent_wasmtime::embed::DEFAULT_PARKER_SHARDS;

/// Whether a core module of the component uses GC objects (struct or array
/// types, or exception tags), which need a GC heap.
fn uses_gc(bytes: &[u8]) -> bool {
    Parser::new(0).parse_all(bytes).any(|payload| match payload {
        Ok(Payload::TypeSection(types)) => types.into_iter().any(|group| {
            group.is_ok_and(|group| {
                group.types().any(|t| matches!(t.composite_type.inner, CompositeInnerType::Struct(_) | CompositeInnerType::Array(_)))
            })
        }),
        Ok(Payload::TagSection(_)) => true,
        _ => false,
    })
}

/// Bytes the run's shared GC heap maps (its two semi-spaces).
const SHARED_GC_HEAP_SIZE: usize = 1 << 30;

/// How often a collection that waits for stores to stop moves the epoch on.
const GC_STOP_POLL: Duration = Duration::from_micros(100);

/// Stops every store of a run for a collection of its shared GC heap. A store
/// counts as running while it may run wasm: the component's store while its
/// future is polled, a parallel thread's store while its green thread's task
/// is polled. It stops
/// at an epoch check, in a wait, or waiting in an allocation for another
/// store's collection; in each its wasm frames are in its store context, which
/// the collection traces. The component's store between polls has its frames
/// on suspended fibers, which the collection traces too.
#[derive(Default)]
struct GcGate {
    running: AtomicUsize,
    /// A collection is waiting for the stores to stop, or running.
    pending: AtomicBool,
    lock: Mutex<()>,
    changed: Condvar,
}

impl GcGate {
    /// Gives `store` the shared heap, and stops it for collections at its
    /// epoch checks and in its waits.
    fn attach<T: 'static>(self: &Arc<Self>, store: &mut Store<T>, heap: &wasmtime::SharedGcHeap) -> wasmtime::Result<()> {
        store.set_shared_gc_heap(heap)?;
        store.set_blocking_hook(Arc::new(GateBlocking(self.clone())));
        // Only a collection moves the epoch on.
        store.set_epoch_deadline(1);
        let gate = self.clone();
        store.epoch_deadline_callback(move |_| {
            gate.stop_if_pending();
            Ok(UpdateDeadline::Continue(1))
        });
        Ok(())
    }

    /// At an epoch check: stops the store for a pending collection.
    fn stop_if_pending(&self) {
        if self.pending.load(Ordering::SeqCst) {
            self.leave();
            self.enter();
        }
    }

    /// The store may run wasm again, after any collection.
    fn enter(&self) {
        loop {
            self.running.fetch_add(1, Ordering::SeqCst);
            if !self.pending.load(Ordering::SeqCst) {
                return;
            }
            self.leave();
            self.wait_for_collection();
        }
    }

    fn leave(&self) {
        if self.running.fetch_sub(1, Ordering::SeqCst) == 1 && self.pending.load(Ordering::SeqCst) {
            let _held = self.lock.lock().unwrap();
            self.changed.notify_all();
        }
    }

    fn wait_for_collection(&self) {
        let mut held = self.lock.lock().unwrap();
        while self.pending.load(Ordering::SeqCst) {
            held = self.changed.wait(held).unwrap();
        }
    }

    /// Called from an allocation of a running store: true once every other
    /// store has stopped (this one collects), false once another store's
    /// collection is over (the allocation is tried again).
    fn stop(&self, engine: &Engine) -> bool {
        self.leave();
        if self.pending.swap(true, Ordering::SeqCst) {
            self.wait_for_collection();
            self.enter();
            return false;
        }
        let mut held = self.lock.lock().unwrap();
        while self.running.load(Ordering::SeqCst) != 0 {
            engine.increment_epoch();
            held = self.changed.wait_timeout(held, GC_STOP_POLL).unwrap().0;
        }
        true
    }

    /// After this store's collection.
    fn resume(&self) {
        {
            let _held = self.lock.lock().unwrap();
            self.pending.store(false, Ordering::SeqCst);
            self.changed.notify_all();
        }
        self.enter();
    }
}

/// Stops the stores of a run by blocking their threads: the component's store
/// runs on tokio's threads, and does not suspend for a collection.
struct GateStopper(Arc<GcGate>, Engine);

impl wasmtime::StopTheWorld for GateStopper {
    fn stop(&self, _blocking: bool) -> std::pin::Pin<Box<dyn Future<Output = bool> + Send + '_>> {
        Box::pin(std::future::ready(self.0.stop(&self.1)))
    }

    fn resume(&self, _blocking: bool) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        self.0.resume();
        Box::pin(std::future::ready(()))
    }
}

struct GateBlocking(Arc<GcGate>);

impl wasmtime::BlockingHook for GateBlocking {
    fn blocking(&self) {
        self.0.leave();
    }

    fn unblocked(&self) {
        self.0.enter();
    }
}

/// `future`, counted in `gate` as a running store while it is polled.
async fn gated<F: Future>(gate: Option<Arc<GcGate>>, future: F) -> F::Output {
    let Some(gate) = gate else { return future.await };
    let mut future = std::pin::pin!(future);
    std::future::poll_fn(|cx| {
        gate.enter();
        let poll = future.as_mut().poll(cx);
        gate.leave();
        poll
    })
    .await
}
