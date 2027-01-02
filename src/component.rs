//! Components (WASI 0.2 and 0.3): run with Wasmtime's own WASI
//! (`wasmtime-wasi`) on one thread, except the threads of
//! shared-everything-threads' `shared` spawns, which run in parallel as green
//! threads on greent's M:N executor (docs/17).

use std::future::Future;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock, Weak};
use std::time::Duration;
use greent_wasmtime::runtime::{GcGate, SafepointPatcher, gated_blocking, gated_task};
use wasmtime::component::{Component, Linker, ResourceTable, SharedThread, SharedThreadSpawner};
use greent_wasmtime::embed::{self, GuestFile, KnownFile};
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
pub fn run(bytes: &[u8], file: &GuestFile, cache: bool, args: &ComponentArgs) -> wasmtime::Result<i32> {
    let traits = Traits::of(bytes);
    let digest = cache.then(|| embed::digest(bytes));
    if let Some(digest) = &digest {
        file.remember(digest, traits.note());
    }
    let compile = |engine: &Engine| match &digest {
        Some(digest) => embed::component_with_digest(engine, bytes, digest),
        None => Component::new(engine, bytes),
    };
    if traits.shared_spawns
        && let Some(code) = run_with(compile, traits, args, true)?
    {
        return Ok(code);
    }
    Ok(run_with(compile, traits, args, false)?.expect("only the pinned store context is refused"))
}

/// As `run`, for a file that has not changed since `run` remembered it.
/// `None` if it is not a component or its code is not in the cache.
pub fn run_known(file: &KnownFile, args: &ComponentArgs) -> wasmtime::Result<Option<i32>> {
    let Some(traits) = Traits::from_note(file.note) else { return Ok(None) };
    let load = |engine: &Engine| {
        embed::known_component(engine, file).ok_or_else(|| wasmtime::Error::new(NotCached))
    };
    match run_with(load, traits, args, traits.shared_spawns) {
        Err(e) if e.is::<NotCached>() => Ok(None),
        result => result,
    }
}

#[derive(Debug)]
struct NotCached;

impl std::fmt::Display for NotCached {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the component's code is not in the cache")
    }
}

impl std::error::Error for NotCached {}

/// What a run needs to know of the component before it compiles it.
#[derive(Clone, Copy)]
struct Traits {
    /// Has a `shared` spawn.
    shared_spawns: bool,
    /// Can make threads of any kind.
    makes_threads: bool,
    uses_gc: bool,
}

/// Set in the `KnownFile::note` of every component; a module's is 0.
const NOTE_COMPONENT: u8 = 1;

impl Traits {
    fn of(bytes: &[u8]) -> Traits {
        Traits { shared_spawns: has_shared_spawns(bytes), makes_threads: makes_threads(bytes), uses_gc: uses_gc(bytes) }
    }

    fn note(self) -> u8 {
        NOTE_COMPONENT
            | u8::from(self.shared_spawns) << 1
            | u8::from(self.makes_threads) << 2
            | u8::from(self.uses_gc) << 3
    }

    fn from_note(note: u8) -> Option<Traits> {
        (note & NOTE_COMPONENT != 0).then_some(Traits {
            shared_spawns: note & 1 << 1 != 0,
            makes_threads: note & 1 << 2 != 0,
            uses_gc: note & 1 << 3 != 0,
        })
    }
}

/// Whether the error is the pinned store context's refusal (of this target,
/// or of a component whose instances it cannot hold in one store).
fn pinned_refusal(e: &wasmtime::Error) -> bool {
    format!("{e:?}").contains("pinned_store_context")
}

/// As `run`, with `shared` spawns in parallel if `parallel`. `None` if the
/// pinned store context, which that needs, refused the component before it
/// ran: it then runs with cooperative threads.
fn run_with(
    compile: impl FnOnce(&Engine) -> wasmtime::Result<Component>,
    traits: Traits,
    args: &ComponentArgs,
    parallel: bool,
) -> wasmtime::Result<Option<i32>> {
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
    // a GC safepoint site, or at an epoch check.
    let shared_gc = parallel && traits.uses_gc;
    // As for modules (docs/10): a signal makes a green thread give up its
    // worker, instead of epoch checks compiled into the wasm.
    let async_preemption = parallel
        && async_preemption_supported()
        && std::env::var("GREENT_ASYNC_PREEMPTION").map_or(true, |v| v != "false");
    if parallel {
        // Green threads give up their worker at epoch checks, or where a
        // signal stops them.
        config
            .pinned_store_context(true)
            .epoch_interruption(true)
            .async_preemption(async_preemption)
            .gc_safepoint_sites(shared_gc && async_preemption)
            .generational_gc(shared_gc && std::env::var("GREENT_GENERATIONAL_GC").map_or(true, |v| v != "false"));
        // Each thread's store would map a fiber stack and unmap it after.
        let stacks = Arc::new(greent_wasmtime::stack_cache::StackCache::default());
        config.with_host_stack(Arc::new(greent_wasmtime::stack_cache::CachedStackCreator(stacks)));
    }
    if shared_gc {
        config.collector(wasmtime::Collector::Copying);
    }
    greent_wasmtime::cpu::Cpu::from_env()?.configure(&mut config);
    let engine = match Engine::new(&config) {
        Ok(engine) => engine,
        Err(e) => return refused(e),
    };
    // As for modules (docs/08). Threads' stacks, cooperative ones' too, are far
    // apart in the memory and mostly untouched, so huge pages would cost each
    // thread a lot.
    let dense = std::env::var("GREENT_DENSE_MEMORIES").map_or(true, |v| v != "false");
    engine.set_dense_memories(dense && !traits.makes_threads);
    let component = match compile(&engine) {
        Ok(component) => component,
        Err(e) => return refused(e),
    };
    #[cfg(unix)]
    if async_preemption {
        let text = component.text().as_ptr() as usize;
        greent_wasmtime::preempt::install(component.functions().map(|f| text + f.offset..text + f.offset + f.len).collect())?;
        // The signal handler keeps telling wasm code by these addresses.
        std::mem::forget(component.clone());
    }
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
        let patch: Option<SafepointPatcher> = component.has_gc_safepoints().then(|| {
            let component = component.clone();
            Box::new(move |on| component.set_gc_safepoints(on)) as SafepointPatcher
        });
        let gate = Arc::new(GcGate::with_safepoints(engine.clone(), patch));
        gate.set_helpers(&heap);
        heap.set_stop_the_world(gate.clone());
        store.set_shared_gc_heap(&heap)?;
        // The component's store runs on tokio and blocks its thread for a
        // collection, at its safepoints and epoch checks.
        store.set_epoch_deadline(1);
        let blocking = gate.clone();
        store.epoch_deadline_callback(move |_| {
            blocking.stop_here_blocking();
            Ok(UpdateDeadline::Continue(1))
        });
        Some((heap, gate))
    } else {
        None
    };
    let spawner = Arc::new_cyclic(|me| Spawner {
        engine: engine.clone(),
        me: me.clone(),
        next: AtomicU32::new(0),
        gc: gc.clone(),
        async_preemption,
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
    let result = wasmtime_wasi::runtime::in_tokio(gated_main(gate, async {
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
    has_canonical(bytes, |f| {
        matches!(
            f,
            CanonicalFunction::ThreadSpawnRef { shared: true, .. }
                | CanonicalFunction::ThreadSpawnIndirect { shared: true, .. }
        )
    })
}

/// Whether the component (or one nested in it) can make threads of any kind.
fn makes_threads(bytes: &[u8]) -> bool {
    has_canonical(bytes, |f| {
        matches!(
            f,
            CanonicalFunction::ThreadSpawnRef { .. }
                | CanonicalFunction::ThreadSpawnIndirect { .. }
                | CanonicalFunction::ThreadNewIndirect { .. }
        )
    })
}

fn has_canonical(bytes: &[u8], is: impl Fn(CanonicalFunction) -> bool) -> bool {
    Parser::new(0).parse_all(bytes).any(|payload| match payload {
        Ok(Payload::ComponentCanonicalSection(section)) => section.into_iter().any(|f| f.is_ok_and(&is)),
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
    /// Signals, not epoch checks, make the green threads yield.
    async_preemption: bool,
    /// Started with the first thread, with the ticker that moves the epoch on
    /// or signals the workers.
    executor: OnceLock<Arc<Executor>>,
    parker: Arc<MemoryParker>,
}

impl Spawner {
    fn executor(&self) -> &Arc<Executor> {
        self.executor.get_or_init(|| {
            let executor = Executor::new(self.available_parallelism() as usize, None);
            // Threads still running end with the process (see `run_with`).
            #[cfg(unix)]
            if self.async_preemption {
                let signaller = executor.clone();
                std::thread::Builder::new()
                    .name("greent-preempt".into())
                    .spawn(move || {
                        loop {
                            std::thread::sleep(greent_wasmtime::embed::DEFAULT_TICK);
                            signaller.preempt_running();
                        }
                    })
                    .expect("spawn the preemption ticker");
                return executor;
            }
            let engine = self.engine.clone();
            std::thread::Builder::new()
                .name("greent-epoch".into())
                .spawn(move || {
                    loop {
                        std::thread::sleep(greent_wasmtime::embed::DEFAULT_TICK);
                        engine.increment_epoch();
                    }
                })
                .expect("spawn the epoch ticker");
            executor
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
            store.set_shared_gc_heap(heap)?;
            Some(gate.clone())
        }
        None => None,
    };
    // Gives up the worker at each epoch tick or signal; a pending collection
    // keeps it from running again until the collection is over.
    store.set_epoch_deadline(1);
    store.epoch_deadline_callback(move |_| {
        #[cfg(unix)]
        if greent_wasmtime::preempt::from_signal()
            && let Some(gate) = &gate
            && !gate.may_park_unsafely()
        {
            // Inside a wasm function, where frames have no stack maps: on to
            // the next safepoint, where the collection stops it.
            return Ok(UpdateDeadline::Continue(1));
        }
        #[cfg(not(unix))]
        let _ = &gate;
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
        if let Some(gate) = &gate {
            gate.set_executor(self.executor().clone());
        }
        self.executor().spawn(gated_thread(gate, async move {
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

/// A thread's task, gated if the run collects a shared GC heap.
async fn gated_thread<F: Future>(gate: Option<Arc<GcGate>>, future: F) -> F::Output {
    match gate {
        Some(gate) => gated_task(gate, future).await,
        None => future.await,
    }
}

/// The component's own future, gated if the run collects a shared GC heap.
async fn gated_main<F: Future>(gate: Option<Arc<GcGate>>, future: F) -> F::Output {
    match gate {
        Some(gate) => gated_blocking(gate, future).await,
        None => future.await,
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
