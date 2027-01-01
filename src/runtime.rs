//! M:N runtime: every wasi-threads thread is its own Store + Instance running as
//! one tokio task; all instances import the same SharedMemory.
//! `__stack_pointer` / `__tls_base` are per-instance globals that wasi-libc's
//! `wasi_thread_start` points at the stack and TLS block `pthread_create` allocated.

use std::any::Any;
use std::collections::HashMap;
use std::future::Future;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use tokio::sync::Notify;
use wasmtime::{
    AsContextMut, Caller, Engine, ExternType, InstancePre, Linker, Module, SharedMemory, Store, StoreLimits, StoreLimitsBuilder,
    UpdateDeadline, Val,
};

use greent_wasi::{BoxFuture, GuestMemory, WasiCtx, WasiCtxBuilder, WasiView};

use crate::executor::Executor;
use crate::parker::{Parker, WaiterHandle};
use crate::guest_stack;
use crate::rewrite::{
    IMPORT_MODULE, NOTIFY, NOTIFY_M64, PREFETCH, RESET_GLOBAL_PREFIX, SHARED_STRUCT_PREFIX, STACK_POINTER_EXPORT, THREAD_LOOP_EXPORT, WAIT_UNSHARED, NEXT_JOB, WAIT32, WAIT32_M64, WAIT64,
    WAIT64_M64,
};
use crate::sched::yield_global;

const WASI: &str = "wasi_snapshot_preview1";
const ERRNO_SUCCESS: i32 = 0;
/// wasi-threads: thread ids are positive and fit in 29 bits; negative means failure.
const MAX_TID: i32 = 0x1FFF_FFFF;
const SPAWN_FAILED: i32 = -1;

/// Which executor runs the green threads.
pub enum Backend {
    #[cfg(feature = "tokio-executor")]
    Tokio(tokio::runtime::Handle),
    Mn(Arc<Executor>),
}

impl Backend {
    /// How many OS threads run the green threads.
    fn workers(&self) -> usize {
        match self {
            #[cfg(feature = "tokio-executor")]
            Backend::Tokio(h) => h.metrics().num_workers(),
            Backend::Mn(e) => e.workers(),
        }
    }

    fn spawn(&self, fut: impl std::future::Future<Output = ()> + Send + 'static) {
        match self {
            #[cfg(feature = "tokio-executor")]
            Backend::Tokio(h) => drop(h.spawn(fut)),
            Backend::Mn(e) => e.spawn(fut),
        }
    }
}

/// Scheduler knobs, switchable at run time for A/B measurements.
#[derive(Clone, Copy, Debug)]
pub struct Tuning {
    /// Give a thread a fresh time slice when it resumes from a park or yield.
    pub reset_deadline_on_resume: bool,
    pub parker_shards: usize,
    /// Count waits / notifies per guest address to find locks shared by every thread.
    pub trace_addrs: bool,
    /// Keep a finished thread's Store + Instance for the next spawn. Sound for
    /// wasi-threads modules, whose only per-thread instance state is
    /// `__stack_pointer` / `__tls_base`, both reset by `wasi_thread_start`.
    pub reuse_instances: bool,
    /// Keep a finished thread's fiber parked in `greent.next_job` and give it
    /// the next spawn, so a spawn creates no fiber and a join switches
    /// straight to it. Only where `reuse_instances` needs no reset.
    pub park_threads: bool,
    /// Let a blocking green thread switch straight to another one's fiber
    /// (patched wasmtime) instead of returning to the worker in between.
    pub handoff: bool,
    /// Return the dead part of waiting threads' guest stacks to the OS
    /// (`guest_stack`); needs the M:N executor with compaction on.
    pub release_guest_stacks: bool,
    /// Spawned threads call into the main thread's instance from their own
    /// store instead of instantiating the module (docs/09, stage 2).
    pub shared_instance: bool,
    /// Place the guest's shared memory at this address (0: anywhere). Code
    /// that LLVM compiled with it as a constant needs the memory there.
    pub fixed_memory_base: usize,
    /// On Linux, ask for huge pages for the memory of a CLI run until it spawns
    /// a thread, and get the pages the memory grows by at once. Also huge pages
    /// for the GC heap if the module cannot spawn threads.
    pub dense_memories: bool,
    /// Green threads alive at once that the guest may spawn (0, the default:
    /// no limit); past it `thread-spawn` fails. Each parked one costs about
    /// 18 KiB of host memory, which `max_memory_size` does not count.
    pub max_threads: usize,
    /// Collect the run's shared GC heap (docs/17, stage 2b) by stopping every
    /// thread at an epoch check or a GC safepoint site. Set by `Program`:
    /// compiled code must have one of them and stack maps (no LLVM).
    pub collect_shared_gc_heap: bool,
    /// Compile GC safepoint sites where the epoch checks would be, for a
    /// module that shares a GC heap with async preemption (docs/17). Set by
    /// `Program`.
    pub gc_safepoint_sites: bool,
    /// Collect mostly the young objects of the run's shared GC heap (docs/17).
    /// `Program` turns it off for a module that has no such heap.
    pub generational_gc: bool,
}

/// Where `GREENT_FIXED_MEMORY` places the guest memory: 32 TiB, inside the
/// 47-bit user address space of macOS and Linux and far from where they put
/// other mappings. `movz x, #0x2000, lsl #32` builds it in one instruction.
pub const FIXED_MEMORY_BASE: usize = 0x2000_0000_0000;

/// The address space of a run's shared GC heap: untouched pages cost nothing.
/// Each half is a semi-space; without collection, allocation fails past the
/// first.
const SHARED_GC_HEAP_SIZE: usize = 1 << 30;

/// Upper bound on idle instances kept for reuse (each holds a fiber stack).
const MAX_IDLE_INSTANCES: usize = 16 * 1024;

struct ThreadInstance {
    store: Store<Host>,
    start: wasmtime::TypedFunc<(i32, i32), ()>,
    /// The module's `THREAD_LOOP_EXPORT`, if it has one.
    thread_loop: Option<wasmtime::TypedFunc<(), ()>>,
    /// Where the instance's guest `__stack_pointer` is stored.
    stack_pointer: Option<GlobalPtr>,
    /// An instance of its own: its per-thread globals and their values in a
    /// new instance, put back before the instance runs another thread.
    initial_globals: Vec<InitialGlobal>,
    /// An instance of its own (not with a shared instance).
    instance: Option<wasmtime::Instance>,
    /// With `shared_instance`, keeps the main store, whose instance `start`
    /// belongs to, alive. Declared after `store`, so it is dropped after it.
    _main: Option<Arc<MainStore>>,
}

/// Finished threads' instances, one shard per worker so that spawns on
/// different workers do not contend for one lock.
struct IdlePool<T = ThreadInstance> {
    shards: Box<[IdleShard<T>]>,
}

#[repr(align(128))]
struct IdleShard<T> {
    instances: parking_lot::Mutex<Vec<T>>,
    /// `instances.len()`, written under the lock: `pop` skips an empty shard
    /// without taking it, so a spawn with no idle instance takes no lock.
    len: AtomicUsize,
}

impl<T> IdlePool<T> {
    fn new(workers: usize) -> IdlePool<T> {
        let shard = || IdleShard { instances: parking_lot::Mutex::new(Vec::new()), len: AtomicUsize::new(0) };
        IdlePool { shards: (0..workers).map(|_| shard()).collect() }
    }

    fn home(&self) -> usize {
        crate::executor::current_worker().unwrap_or(0) % self.shards.len()
    }

    /// This worker's shard first, then the others.
    fn pop(&self) -> Option<T> {
        let (before, after) = self.shards.split_at(self.home());
        after.iter().chain(before).find_map(|shard| {
            if shard.len.load(Ordering::Relaxed) == 0 {
                return None;
            }
            let mut instances = shard.instances.lock();
            let thread = instances.pop();
            shard.len.store(instances.len(), Ordering::Relaxed);
            thread
        })
    }

    /// Keeps `thread` if `keep()` still holds under the shard's lock, which
    /// `clear` takes after the run's end is set, so no instance (and the main
    /// store it may keep) outlives the run.
    ///
    /// This worker's shard first, then the next with room: threads often end
    /// on fewer workers than spawn them, and a full home shard would drop
    /// instances the next burst of spawns instantiates again.
    /// Whether it kept `thread`.
    fn push(&self, thread: T, keep: impl FnOnce() -> bool) -> bool {
        let cap = MAX_IDLE_INSTANCES / self.shards.len();
        let (before, after) = self.shards.split_at(self.home());
        let Some(shard) = after.iter().chain(before).find(|shard| shard.len.load(Ordering::Relaxed) < cap) else {
            return false;
        };
        let mut instances = shard.instances.lock();
        if instances.len() < cap && keep() {
            instances.push(thread);
            shard.len.store(instances.len(), Ordering::Relaxed);
            return true;
        }
        false
    }

    fn drain(&self) -> Vec<T> {
        let mut all = Vec::new();
        for shard in &self.shards {
            let mut instances = shard.instances.lock();
            all.append(&mut instances);
            shard.len.store(0, Ordering::Relaxed);
        }
        all
    }

    fn clear(&self) {
        drop(self.drain());
    }
}

/// Where a finished thread's fiber, parked in `greent.next_job`, waits for
/// the next thread to run.
#[derive(Default)]
struct JobSlot(parking_lot::Mutex<(Option<Job>, Option<std::task::Waker>)>);

enum Job {
    Run { tid: i32, arg: i32, state: Option<ThreadState> },
    End,
}

impl JobSlot {
    fn give(&self, job: Job) {
        let waker = {
            let mut slot = self.0.lock();
            slot.0 = Some(job);
            slot.1.take()
        };
        if let Some(w) = waker {
            w.wake();
        }
    }

    fn poll_job(&self, cx: &mut Context<'_>) -> Poll<Job> {
        let mut slot = self.0.lock();
        match slot.0.take() {
            Some(job) => Poll::Ready(job),
            None => {
                slot.1 = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    }
}

/// The main thread's store once its `_start` returned, dropped when the last
/// thread store that runs its instance is.
struct MainStore(parking_lot::Mutex<Option<Store<Host>>>);

/// The main instance's `wasi_thread_start`, callable from any thread's store
/// once it has adopted the module.
struct SharedStart {
    func: *mut std::ffi::c_void,
    /// The main instance's `THREAD_LOOP_EXPORT`, if it has one.
    thread_loop: Option<*mut std::ffi::c_void>,
    /// The main instance's tables right after instantiation, for modules that
    /// keep tables per thread.
    template: wasmtime::ThreadTemplate,
    /// Only weak: `Shared` lives until the process exits. Every spawn comes
    /// from a running thread, which keeps the main store alive; `spawn_thread`
    /// takes a strong one for the new thread then.
    main: std::sync::Weak<MainStore>,
}

// SAFETY: `func` is only used while `main` can be upgraded, which keeps the
// store that owns it alive.
unsafe impl Send for SharedStart {}
unsafe impl Sync for SharedStart {}

/// A per-thread global's value in a new instance. Numbers are copied back
/// through the global's address: `Global::set` checked the value's type on
/// every reset, a fifth of Ayu's `spawn` on one worker.
enum InitialGlobal {
    Bits32 { at: *mut u32, bits: u32 },
    Bits64 { at: *mut u64, bits: u64 },
    Bits128 { at: *mut u128, bits: u128 },
    Other(wasmtime::Global, Val),
}

// SAFETY: `at` points into the instance of the store it is kept with, and is
// only written by whoever owns that store.
unsafe impl Send for InitialGlobal {}

impl InitialGlobal {
    fn new(store: &mut Store<Host>, global: wasmtime::Global) -> Self {
        let at = global.as_ptr(&*store);
        // SAFETY: the global's definition holds a value of its type, and
        // nothing runs in the store now.
        unsafe {
            match global.ty(&*store).content() {
                wasmtime::ValType::I32 | wasmtime::ValType::F32 => {
                    Self::Bits32 { at: at.cast(), bits: at.cast::<u32>().read_unaligned() }
                }
                wasmtime::ValType::I64 | wasmtime::ValType::F64 => {
                    Self::Bits64 { at: at.cast(), bits: at.cast::<u64>().read_unaligned() }
                }
                wasmtime::ValType::V128 => Self::Bits128 { at: at.cast(), bits: at.cast::<u128>().read_unaligned() },
                wasmtime::ValType::Ref(_) => {
                    let value = global.get(&mut *store);
                    Self::Other(global, value)
                }
            }
        }
    }

    fn reset(&self, store: &mut Store<Host>) -> wasmtime::Result<()> {
        // SAFETY: as in `new`; the store is not running.
        unsafe {
            match *self {
                Self::Bits32 { at, bits } => at.write_unaligned(bits),
                Self::Bits64 { at, bits } => at.write_unaligned(bits),
                Self::Bits128 { at, bits } => at.write_unaligned(bits),
                Self::Other(ref global, ref value) => global.set(store, value.clone())?,
            }
        }
        Ok(())
    }
}

/// The address of a guest global's value, kept with the instance that owns it.
#[derive(Clone, Copy)]
struct GlobalPtr(*const i32);

// SAFETY: only read by the compactor while the owning thread cannot run.
unsafe impl Send for GlobalPtr {}

/// The global the executor writes the index of the worker about to run the
/// thread to (`executor::set_worker_slot`). For allocators with per-worker
/// caches (Ayu); a `mut i32`.
const WORKER_EXPORT: &str = "greent:worker";
/// The global that, while not 0, keeps the thread from being made to yield
/// (by a signal or an epoch check), so it stays on its worker; a `mut i32`.
const NO_PREEMPT_EXPORT: &str = "greent:no_preempt";

/// Where a store of the module keeps a `mut i32` global it exports.
#[derive(Clone)]
enum GlobalAt {
    /// In the store context (pinned store context).
    Slot(u32),
    /// In the instance.
    Export(wasmtime::ModuleExport),
}

impl GlobalAt {
    fn find(module: &Module, name: &str) -> Option<GlobalAt> {
        let ty = module.get_export(name)?.global().cloned()?;
        if !matches!(ty.content(), wasmtime::ValType::I32) || ty.mutability() != wasmtime::Mutability::Var {
            return None;
        }
        match module.thread_global_slot(name) {
            Some(slot) => Some(GlobalAt::Slot(slot)),
            None => module.get_export_index(name).map(GlobalAt::Export),
        }
    }

    fn ptr(&self, store: &mut Store<Host>, instance: Option<wasmtime::Instance>) -> Option<GlobalPtr> {
        match self {
            GlobalAt::Slot(slot) => Some(GlobalPtr(store.thread_global_ptr(*slot).as_ptr().cast_const().cast())),
            GlobalAt::Export(e) => {
                let g = instance?.get_module_export(&mut *store, e)?.into_global()?;
                Some(GlobalPtr(g.as_ptr(&*store).cast()))
            }
        }
    }
}

/// `greent:worker` and `greent:no_preempt`, if the module exports them.
struct SchedGlobals {
    worker: Option<GlobalAt>,
    no_preempt: Option<GlobalAt>,
}

impl SchedGlobals {
    /// Points the running task's executor at the store's `greent:worker`, and
    /// the store at its `greent:no_preempt`.
    fn attach(shared: &Shared, store: &mut Store<Host>, instance: Option<wasmtime::Instance>) {
        let pre = shared.pre.get().expect("InstancePre is set before any guest runs");
        let globals = shared.sched_globals.get_or_init(|| SchedGlobals {
            worker: GlobalAt::find(pre.module(), WORKER_EXPORT),
            no_preempt: GlobalAt::find(pre.module(), NO_PREEMPT_EXPORT),
        });
        if let Some(at) = &globals.worker
            && let Some(p) = at.ptr(store, instance)
        {
            crate::executor::set_worker_slot(p.0.cast_mut());
        }
        let no_preempt = globals.no_preempt.as_ref().and_then(|at| at.ptr(store, instance));
        store.data_mut().no_preempt = no_preempt;
    }
}

/// A value on cache lines of its own: one written by the spawning thread or
/// by every ending thread would otherwise stall the threads that use its
/// neighbours.
#[derive(Default)]
#[repr(align(128))]
pub struct Padded<T>(pub T);

impl<T> std::ops::Deref for Padded<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

#[derive(Default)]
pub struct Stats {
    pub threads_spawned: Padded<AtomicU64>,
    /// Spawned threads that have finished and merged their counters (or
    /// failed to start); the main thread may return before the last ones do.
    pub threads_done: Padded<AtomicU64>,
    pub preemptions: AtomicU64,
    pub parks: AtomicU64,
    pub wait_not_equal: AtomicU64,
    pub notifies_woken: AtomicU64,
    pub notify_calls: AtomicU64,
    /// Spawned threads that got a new instance, not an idle one.
    pub thread_instances_created: AtomicU64,
    pub addrs: Mutex<HashMap<u64, AddrCount>>,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct AddrCount {
    pub waits: u64,
    pub notifies: u64,
}

#[derive(Debug)]
pub struct ProcExit(pub i32);

impl std::fmt::Display for ProcExit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "proc_exit({})", self.0)
    }
}

impl std::error::Error for ProcExit {}

/// The error a green thread traps with when its run is stopped
/// ([`RunHandle::stop`]).
#[derive(Debug)]
pub struct Stopped;

impl std::fmt::Display for Stopped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the run was stopped")
    }
}

impl std::error::Error for Stopped {}

/// What a trap in a spawned thread does to the run (`Embedder::thread_trapped`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnTrap {
    /// The run ends, as wasi-threads specifies: every other thread is stopped.
    Exit,
    /// Only this thread ends; the others go on.
    Continue,
}

/// How a run ended; the first reason wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ending {
    /// The entry function returned.
    Returned,
    /// `proc_exit` with this status.
    Exit(i32),
    /// The main thread trapped, or a spawned thread did and the run ends on
    /// it; the error is in `Shared::trap`.
    Trap,
    /// The run was stopped.
    Stopped,
}

/// A thread's embedder state, type-erased so `Host` and the linker stay non-generic.
pub type ThreadState = Box<dyn Any + Send>;

/// The exported globals of an instance with their values (greent's own
/// exports left out), read when a thread traps: Ayu keeps the site of a
/// failed check in globals.
pub type Globals = Vec<(String, Val)>;

/// What `Embedder::thread_trapped` learns about a trap.
pub struct Trapped<'a> {
    pub memory: &'a SharedMemory,
    pub error: &'a wasmtime::Error,
    /// The argument the thread was spawned with (`wasi.thread-spawn`).
    pub start_arg: i32,
    /// The trapped instance's exported globals; empty for a thread that runs
    /// the main thread's shared instance, or that trapped before it started.
    pub globals: &'a Globals,
}

/// A new instance's exported globals, for `Embedder::instantiated`: set
/// before the instance runs (Ayu chooses its debug mode per run this way).
pub struct InstanceGlobals<'a> {
    store: &'a mut Store<Host>,
    instance: wasmtime::Instance,
    exports: &'a ExportedGlobals,
}

/// An exported global, from [`InstanceGlobals::index`]: the same for every
/// instance and every run of a program, so an embedder can look the name up
/// once and use the index on every spawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlobalIndex {
    /// The hash of the module's exported global names, which the index is a
    /// position in.
    names: u64,
    i: u32,
}

impl InstanceGlobals<'_> {
    fn global(&mut self, name: &str) -> Option<wasmtime::Global> {
        let export = self.exports.find(name)?;
        self.instance.get_module_export(&mut *self.store, export)?.into_global()
    }

    /// The global exported as `name`, if the module exports one.
    pub fn index(&self, name: &str) -> Option<GlobalIndex> {
        let i = self.exports.position(name)?;
        Some(GlobalIndex { names: self.exports.names, i: i as u32 })
    }

    fn global_at(&mut self, index: GlobalIndex) -> Option<wasmtime::Global> {
        if index.names != self.exports.names {
            return None;
        }
        let export = &self.exports.globals.get(index.i as usize)?.1;
        self.instance.get_module_export(&mut *self.store, export)?.into_global()
    }

    /// Like [`get`](Self::get), by an index from [`index`](Self::index).
    /// `None` for an index from a module with other exported globals.
    pub fn get_at(&mut self, index: GlobalIndex) -> Option<Val> {
        let global = self.global_at(index)?;
        Some(global.get(&mut *self.store))
    }

    /// Like [`set`](Self::set), by an index from [`index`](Self::index).
    /// Fails for an index from a module with other exported globals.
    pub fn set_at(&mut self, index: GlobalIndex, value: Val) -> wasmtime::Result<()> {
        let global = self.global_at(index).ok_or_else(|| wasmtime::format_err!("the global index is from a module with other exported globals"))?;
        global.set(&mut *self.store, value)
    }

    pub fn get(&mut self, name: &str) -> Option<Val> {
        let global = self.global(name)?;
        Some(global.get(&mut *self.store))
    }

    /// Fails if there is no such mutable exported global, or `value` has another type.
    pub fn set(&mut self, name: &str, value: Val) -> wasmtime::Result<()> {
        let global = self.global(name).ok_or_else(|| wasmtime::format_err!("the module exports no global `{name}`"))?;
        global.set(&mut *self.store, value)
    }
}

/// The module's exported globals, sorted by name: `InstanceGlobals` runs on
/// every spawn, and a name lookup in the instance hashes the name each time.
struct ExportedGlobals {
    globals: Box<[(Box<str>, wasmtime::ModuleExport)]>,
    /// The hash of the names: a `GlobalIndex` from a module with other
    /// exported globals is refused.
    names: u64,
}

impl ExportedGlobals {
    fn new(module: &Module) -> Self {
        let mut globals: Vec<(Box<str>, wasmtime::ModuleExport)> = module
            .exports()
            .filter(|e| matches!(e.ty(), ExternType::Global(_)))
            .filter_map(|e| Some((Box::from(e.name()), module.get_export_index(e.name())?)))
            .collect();
        globals.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        let mut hasher = std::hash::DefaultHasher::new();
        for (name, _) in &globals {
            std::hash::Hash::hash(name, &mut hasher);
        }
        Self { names: std::hash::Hasher::finish(&hasher), globals: globals.into() }
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.globals.binary_search_by(|(n, _)| (**n).cmp(name)).ok()
    }

    fn find(&self, name: &str) -> Option<&wasmtime::ModuleExport> {
        Some(&self.globals[self.position(name)?].1)
    }
}

/// Runs `Embedder::instantiated` for a new instance whose thread state is in
/// its store (main and aside threads).
fn instantiated_in_store(shared: &Shared, store: &mut Store<Host>, instance: wasmtime::Instance) -> wasmtime::Result<()> {
    SchedGlobals::attach(shared, store, Some(instance));
    let Some(hooks) = &shared.hooks else { return Ok(()) };
    let mut state = store.data_mut().thread.take();
    let r = match state.as_deref_mut() {
        Some(t) => hooks.instantiated(t, &mut InstanceGlobals { store: &mut *store, instance, exports: &shared.exported_globals }),
        None => Ok(()),
    };
    store.data_mut().thread = state;
    r
}

fn exported_globals(store: &mut Store<Host>, instance: wasmtime::Instance) -> Globals {
    let globals: Vec<(String, wasmtime::Global)> = instance
        .exports(&mut *store)
        .filter(|e| !e.name().starts_with("__greent"))
        .filter_map(|e| {
            let name = e.name().to_string();
            e.into_global().map(|g| (name, g))
        })
        .collect();
    globals.into_iter().map(|(n, g)| (n, g.get(&mut *store))).collect()
}

/// The embedder's hooks with its thread type erased (`embed::Embedder`).
pub(crate) trait ThreadHooks: Send + Sync {
    fn link(&self, linker: &mut Linker<Host>) -> wasmtime::Result<()>;
    fn started(&self, run: RunHandle);
    fn spawn(&self, parent: &mut (dyn Any + Send), tid: i32, start_arg: i32) -> Option<ThreadState>;
    fn trapped(&self, thread: &mut (dyn Any + Send), trap: &Trapped<'_>) -> OnTrap;
    fn instantiated(&self, thread: &mut (dyn Any + Send), globals: &mut InstanceGlobals<'_>) -> wasmtime::Result<()>;
    fn done(&self, thread: ThreadState);
}

/// Where a green thread's end is reported.
enum Role {
    /// The main thread; in an embedded run, `run` waits for its results and state here.
    Main(Option<tokio::sync::oneshot::Sender<(Vec<Val>, Option<ThreadState>)>>),
    Spawned,
    Aside(Option<tokio::sync::oneshot::Sender<AsideDone>>),
    /// Its end has been reported.
    Ended,
}

type AsideDone = (wasmtime::Result<Vec<Val>>, ThreadState, Globals);

pub struct Shared {
    engine: Engine,
    memory: GuestMemory,
    pre: OnceLock<InstancePre<Host>>,
    /// Where `pre`'s module exports what a thread instance needs, looked up
    /// by name once rather than for every new instance.
    thread_exports: OnceLock<ThreadExports>,
    /// Where stores of the module keep `greent:worker` and `greent:no_preempt`.
    sched_globals: OnceLock<SchedGlobals>,
    /// With `shared_instance`: the main instance's `wasi_thread_start`.
    shared_start: OnceLock<SharedStart>,
    parker: Parker,
    /// The run's waiter queues (shared-everything-threads), apart from
    /// `parker`: queue keys and guest addresses are separate key spaces.
    waitqueues: Parker,
    /// Handed to every store of the run; made on the first store.
    waitqueue_parker: OnceLock<Arc<RunWaitqueues>>,
    /// With a shared instance, the GC heap every store of the run uses, so
    /// that GC objects (exceptions, shared structs and arrays) are the same
    /// for every thread (docs/17).
    gc_heap: Option<wasmtime::SharedGcHeap>,
    /// With a collected `gc_heap`: which stores run wasm, for stopping them.
    pub gc_gate: Option<Arc<GcGate>>,
    next_tid: Padded<AtomicI32>,
    /// First reason wins; any thread trapping or calling proc_exit ends the run.
    ending: OnceLock<Ending>,
    exit_notify: Notify,
    /// Set once by `stop`; every green thread traps at its next wait, host
    /// call into greent or preemption.
    stopped: AtomicBool,
    /// Bumped by `wake_all`: a green thread that has not seen the latest
    /// value returns from its next wait at once (the permit of `wake_all`).
    wake_gen: AtomicU64,
    /// Wakes green threads suspended in `block_on` when the run is stopped.
    stop_notify: Notify,
    /// The embedder's hooks; `None` for the CLI.
    hooks: Option<Arc<dyn ThreadHooks>>,
    exported_globals: ExportedGlobals,
    /// Returns the dead part of a waiting thread's guest stack in this run's
    /// memory to the OS (`executor::set_guest_stack`).
    guest_release: Option<crate::executor::GuestRelease>,
    /// Compiled code has no epoch checks (docs/10): a stopped thread running
    /// wasm traps only at a preemption, which `stop` keeps sending.
    async_preemption: bool,
    tick: Duration,
    /// Every store's limit on the memory (`Options::max_memory_size`).
    max_memory_size: Option<usize>,
    /// The main thread has ended.
    main_done: AtomicBool,
    /// `Host`s (so stores) alive (`RunHandle::live_stores`).
    live_stores: Padded<AtomicU64>,
    /// The error of an `Ending::Trap`.
    trap: Mutex<Option<wasmtime::Error>>,
    /// The exported globals of the instance whose trap ended the run.
    trap_globals: Mutex<Globals>,
    wasi: WasiCtx,
    tuning: Tuning,
    backend: Backend,
    idle_instances: IdlePool,
    /// Finished threads' fibers waiting for the next spawn (`park_threads`).
    parked: IdlePool<Arc<JobSlot>>,
    /// Where `struct pthread` sits in a thread's TLS block, once found; every
    /// thread has it at the same offset.
    pthread_offset: AtomicU32,
    /// `greent.strip_types` results (TypeScript).
    #[cfg(feature = "typescript")]
    ts: crate::ts::Cache,
    /// `greent.available_parallelism`: the number of workers.
    parallelism: i32,
    pub stats: Stats,
}

pub struct Host {
    /// Leaked: lives until the process exits, so host calls borrow it without refcounting.
    shared: &'static Shared,
    /// Per-thread counters, merged into `Shared::stats` when the thread ends,
    /// so the hot path never writes a cache line shared by all cores.
    local: LocalStats,
    waiter: WaiterHandle,
    tid: i32,
    /// The embedder's state for this thread (`embed::Embedder::Thread`).
    thread: Option<ThreadState>,
    role: Role,
    /// The `Shared::wake_gen` this thread has seen.
    seen_wake: u64,
    /// Applied when `Shared::max_memory_size` is set.
    limits: StoreLimits,
    /// The guest's `greent:no_preempt` global in this store: while it is not
    /// 0, the thread is not made to yield.
    no_preempt: Option<GlobalPtr>,
    /// The thread `greent.next_job` returns first (`park_threads`).
    first_job: Option<(i32, i32)>,
    /// Whether this store runs a thread that has not ended yet.
    in_job: bool,
    /// The running thread's `wasi_thread_start` argument.
    start_arg: i32,
    /// Where a parked thread fiber of this store waits, once it has parked.
    job_slot: Option<Arc<JobSlot>>,
    /// The guest's `__stack_pointer` in this store, for each thread it runs.
    stack_pointer: Option<GlobalPtr>,
}

impl Host {
    /// The wasi-threads thread id: 0 for the main thread.
    pub fn tid(&self) -> i32 {
        self.tid
    }

    /// The embedder's state for this thread.
    ///
    /// # Panics
    /// If `T` is not the embedder's thread type, or the run has no embedder.
    pub fn thread<T: 'static>(&mut self) -> &mut T {
        match self.thread.as_mut().map(|t| t.downcast_mut::<T>()) {
            Some(Some(t)) => t,
            Some(None) => panic!("Host::thread::<{}>: the thread state has another type", std::any::type_name::<T>()),
            None => panic!("Host::thread: this run has no embedder thread state"),
        }
    }

    /// [`thread`](Self::thread) through `&self`.
    pub fn thread_ref<T: 'static>(&self) -> &T {
        match self.thread.as_ref().map(|t| t.downcast_ref::<T>()) {
            Some(Some(t)) => t,
            Some(None) => panic!("Host::thread_ref::<{}>: the thread state has another type", std::any::type_name::<T>()),
            None => panic!("Host::thread_ref: this run has no embedder thread state"),
        }
    }

    /// The guest's shared memory.
    pub fn memory(&self) -> &SharedMemory {
        &self.shared.memory.0
    }

    /// A handle on this run, for stopping it or calling into it aside.
    pub fn run_handle(&self) -> RunHandle {
        RunHandle { shared: self.shared }
    }
}

/// A handle on one run: stops it, or calls an export aside. Usable from any
/// OS thread, also after the run returned.
#[derive(Clone, Copy)]
pub struct RunHandle {
    shared: &'static Shared,
}

impl RunHandle {
    /// Stops every thread of the run: a thread parked in a wait or in
    /// `block_on` traps with [`Stopped`] at once, a running one at its next
    /// preemption or host call into greent. `run` then returns.
    pub fn stop(&self) {
        self.shared.stop();
    }

    pub fn is_stopped(&self) -> bool {
        self.shared.stopped.load(Ordering::Acquire)
    }

    /// Wakes every green thread waiting in `memory.atomic.wait` (each wait
    /// returns 0, as if notified), and gives every other thread a permit: its
    /// next wait returns 0 at once. Nothing is stopped. For a guest whose
    /// waits re-check a condition another thread changed without knowing
    /// where they wait (Ayu's cancellation). The guest can call it too, as
    /// the import `greent.wake_all: () -> i32`. Returns how many waiters woke.
    pub fn wake_all(&self) -> u32 {
        self.shared.wake_all()
    }

    /// Wakes up to `count` green threads waiting (`memory.atomic.wait`) at
    /// byte address `addr` of the shared memory, as the guest's
    /// `memory.atomic.notify` would; returns how many woke. greent parks
    /// waiters itself, so `SharedMemory::atomic_notify` does not reach them.
    pub fn notify(&self, addr: u64, count: u32) -> u32 {
        self.shared.parker.notify(addr, count)
    }

    /// The run's shared memory.
    pub fn memory(&self) -> SharedMemory {
        self.shared.memory.0.clone()
    }

    /// Waits up to `timeout` for every spawned (and aside) thread to end, for
    /// instance after [`stop`](Self::stop); returns how many still run.
    pub fn wait_for_threads(&self, timeout: Duration) -> u64 {
        self.shared.stats.wait_for_threads(timeout)
    }

    /// How many of the run's stores are alive: one per running green thread,
    /// plus idle instances kept for reuse and the main thread's while threads
    /// may share its instance. For tests and diagnostics.
    pub fn live_stores(&self) -> u64 {
        self.shared.live_stores.load(Ordering::Acquire)
    }

    /// Calls `entry` on a new instance of the module against the run's shared
    /// memory, in a green thread of its own with the state `thread`. Resolves
    /// to the call's results (or its error) and the state. Inside a host call,
    /// await it with `embed::block_on`.
    pub fn call_aside_async<T: Send + 'static>(
        &self,
        thread: T,
        entry: &str,
        args: &[Val],
    ) -> impl Future<Output = Aside<T>> + Send + 'static {
        let rx = spawn_aside(self.shared, Box::new(thread), entry.to_string(), args.to_vec());
        async move { Aside::from(rx.await.expect("an aside call reports its end")) }
    }

    /// [`call_aside_async`](Self::call_aside_async), blocking the calling OS
    /// thread. Not from inside a host call: that would block a worker.
    pub fn call_aside<T: Send + 'static>(&self, thread: T, entry: &str, args: &[Val]) -> Aside<T> {
        let rx = spawn_aside(self.shared, Box::new(thread), entry.to_string(), args.to_vec());
        // Parks the OS thread without tokio's check against blocking inside a
        // runtime: the caller may be a thread of the embedder's own runtime.
        let done = match &self.shared.backend {
            Backend::Mn(ex) => ex.block_on(rx),
            #[cfg(feature = "tokio-executor")]
            Backend::Tokio(_) => rx.blocking_recv(),
        };
        Aside::from(done.expect("an aside call reports its end"))
    }
}

/// How a `RunHandle::call_aside` call ended.
pub struct Aside<T> {
    /// The export's results, or its error.
    pub result: wasmtime::Result<Vec<Val>>,
    /// The state the call was given, back.
    pub thread: T,
    /// The instance's exported globals if the call failed (else empty).
    pub trap_globals: Globals,
}

impl<T: 'static> From<AsideDone> for Aside<T> {
    fn from((result, thread, trap_globals): AsideDone) -> Aside<T> {
        Aside { result, thread: *thread.downcast::<T>().expect("the aside call's state comes back"), trap_globals }
    }
}

#[derive(Default)]
struct LocalStats {
    preemptions: u64,
    parks: u64,
    wait_not_equal: u64,
    notifies_woken: u64,
    notify_calls: u64,
    addrs: HashMap<u64, AddrCount>,
}

impl Drop for Host {
    fn drop(&mut self) {
        self.shared.live_stores.fetch_sub(1, Ordering::Release);
    }
}

impl WasiView for Host {
    fn wasi(&self) -> &'static WasiCtx {
        &self.shared.wasi
    }

    fn block_on<F: Future + Send>(caller: &mut Caller<'_, Self>, fut: F) -> wasmtime::Result<F::Output> {
        if caller.data().shared.hooks.is_some() {
            return block_on_stoppable(caller, fut);
        }
        // On the heap, not the fiber stack (see `block_on_stoppable`).
        let mut fut = Box::pin(fut);
        let r = suspend(caller, |cx| fut.as_mut().poll(cx))?;
        resumed(caller);
        Ok(r)
    }

    fn sleep_until(&self, deadline: Instant) -> BoxFuture {
        Box::pin(crate::timer::sleep_until(deadline))
    }

    fn host_call<R>(caller: &mut Caller<'_, Self>, f: impl FnOnce(&mut Caller<'_, Self>) -> R) -> R {
        outside_wasm(caller, f)
    }
}

impl Stats {
    /// Waits up to `timeout` for every spawned thread to merge its counters;
    /// returns how many are still running.
    pub fn wait_for_threads(&self, timeout: Duration) -> u64 {
        let deadline = Instant::now() + timeout;
        loop {
            let running = self.threads_spawned.load(Ordering::Relaxed) - self.threads_done.load(Ordering::Acquire);
            if running == 0 || Instant::now() >= deadline {
                return running;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn merge(&self, l: &LocalStats) {
        // Only what changed: every ending thread merges, and a write takes the
        // line from the spawning thread.
        let add = |c: &AtomicU64, v: u64| {
            if v != 0 {
                c.fetch_add(v, Ordering::Relaxed);
            }
        };
        add(&self.notify_calls, l.notify_calls);
        if !l.addrs.is_empty() {
            let mut all = self.addrs.lock().unwrap();
            for (addr, c) in &l.addrs {
                let e = all.entry(*addr).or_default();
                e.waits += c.waits;
                e.notifies += c.notifies;
            }
        }
        add(&self.preemptions, l.preemptions);
        add(&self.parks, l.parks);
        add(&self.wait_not_equal, l.wait_not_equal);
        add(&self.notifies_woken, l.notifies_woken);
    }
}

impl Shared {
    /// Records why the run ends (the first reason wins). In an embedded run,
    /// an exit or a trap also stops every other thread.
    fn end(&'static self, ending: Ending) {
        self.end_with(ending, None);
    }

    fn end_with(&'static self, ending: Ending, trap: Option<wasmtime::Error>) {
        let stop_rest = self.hooks.is_some() && matches!(ending, Ending::Exit(_) | Ending::Trap);
        // Under the lock, so `run` finds the error once it sees `Trap`.
        let mut slot = self.trap.lock().unwrap_or_else(|e| e.into_inner());
        if self.ending.set(ending).is_ok() {
            *slot = trap;
            drop(slot);
            self.exit_notify.notify_one();
        } else {
            drop(slot);
        }
        if stop_rest {
            self.stop();
        }
    }

    /// The main thread's error, or a spawned thread's in the CLI: ends the run.
    fn thread_failed(&'static self, e: wasmtime::Error) {
        if let Some(ProcExit(code)) = e.downcast_ref::<ProcExit>() {
            return self.end(Ending::Exit(*code));
        }
        if e.is::<Stopped>() {
            return self.end(Ending::Stopped);
        }
        if self.hooks.is_none() {
            eprintln!("greent: guest thread trapped: {e:?}");
        }
        self.end_with(Ending::Trap, Some(e));
    }

    /// A spawned thread's error; the embedder decides whether it ends the run.
    fn spawned_failed(&'static self, e: wasmtime::Error, thread: Option<&mut (dyn Any + Send)>, start_arg: i32, globals: Globals) {
        let Some(hooks) = &self.hooks else { return self.thread_failed(e) };
        if e.is::<ProcExit>() {
            return self.thread_failed(e);
        }
        if e.is::<Stopped>() {
            return;
        }
        let on_trap = match thread {
            Some(t) => hooks.trapped(t, &Trapped { memory: &self.memory.0, error: &e, start_arg, globals: &globals }),
            None => OnTrap::Exit,
        };
        if on_trap == OnTrap::Exit {
            self.set_trap_globals(globals);
            self.end_with(Ending::Trap, Some(e));
        }
    }

    /// Records the globals of the trap that ends the run, unless one already did.
    fn set_trap_globals(&self, globals: Globals) {
        if self.ending.get().is_none() {
            let mut slot = self.trap_globals.lock().unwrap_or_else(|e| e.into_inner());
            if slot.is_empty() {
                *slot = globals;
            }
        }
    }

    /// `RunHandle::wake_all`: the generation goes up first, then every
    /// queued waiter is woken (shard by shard, under each shard's lock).
    fn wake_all(&self) -> u32 {
        self.wake_gen.fetch_add(1, Ordering::SeqCst);
        self.parker.wake_all() as u32
    }

    /// A spawned or aside thread has ended and reported its end.
    fn thread_ended(&self, state: Option<ThreadState>) {
        if let (Some(hooks), Some(state)) = (&self.hooks, state) {
            hooks.done(state);
        }
        self.stats.threads_done.fetch_add(1, Ordering::Release);
    }

    /// Whether any green thread of the run may still run wasm.
    fn live(&self) -> bool {
        !self.main_done.load(Ordering::Acquire)
            || self.stats.threads_spawned.load(Ordering::Relaxed) > self.stats.threads_done.load(Ordering::Acquire)
    }

    fn stop(&'static self) {
        if self.stopped.swap(true, Ordering::SeqCst) {
            return;
        }
        self.stop_notify.notify_waiters();
        // A waiter enqueues only after checking `stopped` under its shard's
        // lock, so it is either swept here or sees the flag.
        self.parker.wake_all();
        self.waitqueues.wake_all();
        self.end(Ending::Stopped);
        // Without epoch checks in the code, a thread running wasm only stops
        // at a preemption; the ticker sends those only when other tasks wait.
        #[cfg(unix)]
        if self.async_preemption
            && let Backend::Mn(ex) = &self.backend
        {
            let (ex, tick, shared) = (ex.clone(), self.tick, self);
            let _ = std::thread::Builder::new().name("greent-stop".into()).spawn(move || {
                while shared.live() {
                    ex.preempt_all();
                    std::thread::sleep(tick);
                }
            });
        }
    }
}

/// docs/17, stage 2b: lets one store collect the run's shared GC heap while
/// every other store is stopped where a collection can trace its frames:
/// - parked: its thread's task is not being polled, so its fiber is suspended
///   and its activations are saved on the fiber. It parked out of wasm (a host
///   call, a libcall, an epoch check or a GC safepoint), where frames have
///   stack maps; a task a signal parked inside a wasm function counts as
///   running until it parks again (`Park::Unsafe`).
/// - not polled because a collection is pending (`try_enter`).
///
/// No wait here blocks a worker: the store that collects, and those that wait
/// for its end, suspend their fibers, so workers stay free to run tasks a
/// signal parked to their next safepoint.
///
/// A store between the two (its fiber suspending or resuming) is counted as
/// running: Wasmtime moves the activation between the store context and the
/// fiber then. A fiber handoff resumes other stores' fibers inside one poll:
/// they run within that poll's count, each records how it parks in its own
/// task's cell (`park_as`), and a handoff goes only to a store parked out of
/// wasm and never while a collection is pending.
///
/// A store polled on a thread that is not one of the executor's workers (the
/// component's own store, on tokio) may instead block its OS thread for a
/// collection (`gated_blocking`): its future may run other fibers of the same
/// store, so it must not suspend for one.
pub struct GcGate {
    /// Polls of thread tasks counted as running wasm (`COUNTED`), and tasks
    /// parked by a signal.
    in_wasm: AtomicUsize,
    /// A collection is waiting for the other stores to stop, or running.
    pending: AtomicBool,
    wakers: Mutex<GateWakers>,
    /// Signalled when a collection ends.
    collected: std::sync::Condvar,
    /// Stores a signal parked inside wasm (`Park::Unsafe`): a collection waits
    /// for them to run on, which takes a worker.
    parked_unsafe: AtomicUsize,
    /// Lets the stopped threads help with the collection.
    helpers: std::sync::OnceLock<Arc<wasmtime::GcHelpers>>,
    engine: Engine,
    /// Patches the GC safepoint sites of the code in (true) or out: the code
    /// has no epoch checks (async preemption). Without it, epoch checks stop
    /// the threads.
    safepoints: Option<SafepointPatcher>,
    /// The running collection patched them in.
    patched: AtomicBool,
    /// The executor whose compactor must leave the fiber stacks alone while
    /// a collection reads them (`Executor::pause_compaction`).
    executor: std::sync::OnceLock<Arc<Executor>>,
    /// Collections so far, and nanoseconds spent waiting for the other
    /// stores to stop and from then to the end of the collection (`--stats`).
    pub collections: AtomicU64,
    pub stopping_ns: AtomicU64,
    pub collecting_ns: AtomicU64,
    /// When the running collection asked the stores to stop, and when they had.
    started: Mutex<Option<(std::time::Instant, std::time::Instant)>>,
}

/// `Module::set_gc_safepoints` or `Component::set_gc_safepoints`.
pub type SafepointPatcher = Box<dyn Fn(bool) -> wasmtime::Result<()> + Send + Sync>;

#[derive(Default)]
struct GateWakers {
    /// The collecting store, once the others are stopped.
    collector: Option<std::task::Waker>,
    /// Stores to run once the collection is over.
    after: Vec<std::task::Waker>,
    /// The collection is running: every other store has stopped.
    collecting: bool,
}

/// How a thread's task last stopped being polled.
#[derive(Clone, Copy, PartialEq, Default)]
#[repr(u8)]
enum Park {
    /// Out of wasm, at a place with stack maps, or done.
    #[default]
    Safe,
    /// A signal stopped it inside a wasm function, which has no stack maps:
    /// it stays counted, and runs even during a pending collection, until it
    /// parks at a safepoint.
    Unsafe,
    /// It collects once the others have stopped: polled during its own
    /// collection, and not counted.
    Collecting,
}

impl Park {
    fn from_u8(v: u8) -> Park {
        match v {
            1 => Park::Unsafe,
            2 => Park::Collecting,
            _ => Park::Safe,
        }
    }
}

/// Where a thread's task records how its store last parked. A fiber handoff
/// runs other stores inside one poll, so each store has its own.
type ParkCell = std::sync::atomic::AtomicU8;

/// Records how the store running on this OS thread is about to park: for the
/// poll that ends with it (`PARK`) and for its own task (`CURRENT_PARK`).
fn park_as(park: Park) {
    PARK.set(park);
    let cell = CURRENT_PARK.get();
    if !cell.is_null() {
        if park == Park::Unsafe {
            // SAFETY: `gated` set it to the gate polling this store.
            unsafe { (*CURRENT_GATE.get()).parked_unsafe.fetch_add(1, Ordering::Relaxed) };
        }
        // SAFETY: `gated` and the handoff pick set it to a task's cell, which
        // lives as long as the task; cleared when the poll ends.
        unsafe { (*cell).store(park as u8, Ordering::Relaxed) };
    }
}

thread_local! {
    /// This OS thread is polling a thread's task.
    static POLLING_THREAD_TASK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The poll of a thread's task on this OS thread is counted in `GcGate::in_wasm`.
    static COUNTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// How the store whose suspension ends this OS thread's poll suspends, if
    /// it does (after fiber handoffs, not always the polled task's).
    static PARK: std::cell::Cell<Park> = const { std::cell::Cell::new(Park::Safe) };
    /// The park cell of the store running on this OS thread.
    static CURRENT_PARK: std::cell::Cell<*const ParkCell> = const { std::cell::Cell::new(std::ptr::null()) };
    /// The gate of the task being polled on this OS thread.
    static CURRENT_GATE: std::cell::Cell<*const GcGate> = const { std::cell::Cell::new(std::ptr::null()) };
    /// The store polled on this OS thread blocks it for collections (`gated_blocking`).
    static BLOCKING_POLL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The store polled on this OS thread collects, blocking it, and is
    /// counted again after the collection.
    static RECOUNT_AFTER_RESUME: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// How long a collection waits for the other threads to stop by themselves.
const STOP_GRACE: Duration = Duration::from_micros(50);

/// How long a stopped thread waits for the collection to start, or for its end.
const HELP_WAIT: Duration = Duration::from_micros(100);

impl GcGate {
    fn new(engine: Engine, module: &Module) -> Self {
        let module = module.clone();
        let patch: Option<SafepointPatcher> =
            module.has_gc_safepoints().then(|| Box::new(move |on| module.set_gc_safepoints(on)) as SafepointPatcher);
        GcGate::with_safepoints(engine, patch)
    }

    /// A gate for stores of `engine`, whose collections patch GC safepoint
    /// sites in with `safepoints`, or without it move the epoch on.
    pub fn with_safepoints(engine: Engine, safepoints: Option<SafepointPatcher>) -> Self {
        GcGate {
            in_wasm: AtomicUsize::new(0),
            pending: AtomicBool::new(false),
            wakers: Mutex::default(),
            collected: std::sync::Condvar::new(),
            parked_unsafe: AtomicUsize::new(0),
            helpers: std::sync::OnceLock::new(),
            engine,
            safepoints,
            patched: AtomicBool::new(false),
            executor: std::sync::OnceLock::new(),
            collections: AtomicU64::new(0),
            stopping_ns: AtomicU64::new(0),
            collecting_ns: AtomicU64::new(0),
            started: Mutex::new(None),
        }
    }

    /// The executor that runs the gated stores, if it compacts stacks.
    pub fn set_executor(&self, executor: Arc<Executor>) {
        let _ = self.executor.set(executor);
    }

    /// Counts a poll as running wasm, unless a collection is pending: then
    /// `waker` is woken once it is over.
    fn try_enter(&self, waker: &std::task::Waker) -> bool {
        loop {
            self.in_wasm.fetch_add(1, Ordering::SeqCst);
            if !self.pending.load(Ordering::SeqCst) {
                return true;
            }
            self.leave();
            let mut wakers = self.wakers.lock().unwrap();
            // `resume` clears the flag before it takes the wakers.
            if self.pending.load(Ordering::SeqCst) {
                wakers.after.push(waker.clone());
                return false;
            }
        }
    }

    /// True if the thread that is to collect was woken, perhaps on this one.
    fn leave(&self) -> bool {
        if self.in_wasm.fetch_sub(1, Ordering::SeqCst) == 1 && self.pending.load(Ordering::SeqCst) {
            if let Some(collector) = self.wakers.lock().unwrap().collector.take() {
                collector.wake();
                return true;
            }
        }
        false
    }

    /// The threads stopped for a collection of `heap` help with it.
    pub fn set_helpers(&self, heap: &wasmtime::SharedGcHeap) {
        let _ = self.helpers.set(heap.helpers());
    }

    /// On a thread whose store has stopped for a collection: helps with it
    /// once it starts, and gives up if it starts or ends late. True once it
    /// is over.
    fn help(&self) -> bool {
        let Some(helpers) = self.helpers.get() else { return false };
        let mut since = std::time::Instant::now();
        while self.pending.load(Ordering::SeqCst) && since.elapsed() < HELP_WAIT {
            if helpers.help() {
                since = std::time::Instant::now();
            } else if self.parked_unsafe.load(Ordering::Relaxed) > 0 {
                return false;
            }
            for _ in 0..16 {
                std::hint::spin_loop();
            }
        }
        !self.pending.load(Ordering::SeqCst)
    }

    /// Counts this poll as running, as its store is about to move its
    /// activations (a fiber suspending): after a running collection, blocking
    /// the thread for it. A collection that is only waiting waits for this
    /// store too.
    fn count_here(&self) {
        if COUNTED.get() {
            return;
        }
        let mut wakers = self.wakers.lock().unwrap();
        while wakers.collecting {
            wakers = self.collected.wait(wakers).unwrap();
        }
        self.in_wasm.fetch_add(1, Ordering::SeqCst);
        COUNTED.set(true);
    }

    /// In this store's future: ready once no collection is pending, counted
    /// as running. While one is, the store suspends counted, so a collection
    /// never reads its activations while its fiber moves them; the task's
    /// poll then stops counting it (`gated`).
    fn enter_here(&self, cx: &mut Context<'_>) -> Poll<()> {
        if POLLING_THREAD_TASK.get() {
            self.count_here();
        }
        if !self.pending.load(Ordering::SeqCst) {
            return Poll::Ready(());
        }
        let mut wakers = self.wakers.lock().unwrap();
        if !self.pending.load(Ordering::SeqCst) {
            return Poll::Ready(());
        }
        wakers.after.push(cx.waker().clone());
        Poll::Pending
    }

    /// From an allocation that found the heap full: true once every other
    /// store has stopped and this one is to collect, false once another
    /// store's collection is over (the allocation is retried).
    async fn stop(&self) -> bool {
        if self.pending.swap(true, Ordering::SeqCst) {
            std::future::poll_fn(|cx| self.enter_here(cx)).await;
            return false;
        }
        let asked = std::time::Instant::now();
        // Threads that allocate stop by themselves when they need a new chunk.
        // Patching the code costs more than waiting a little for that.
        let own = usize::from(COUNTED.get());
        let mut stopped = self.in_wasm.load(Ordering::SeqCst) == own;
        while !stopped && asked.elapsed() < STOP_GRACE {
            for _ in 0..32 {
                std::hint::spin_loop();
            }
            stopped = self.in_wasm.load(Ordering::SeqCst) == own;
        }
        self.patched.store(!stopped, Ordering::Relaxed);
        match &self.safepoints {
            _ if stopped => {}
            // Threads running wasm stop at their next GC safepoint site; a
            // signal no longer parks them where frames have no stack maps.
            Some(patch) => patch(true).expect("patching in GC safepoints"),
            // Each store stops at its next epoch check; the ticker moves the
            // epoch on too.
            None => self.engine.increment_epoch(),
        }
        std::future::poll_fn(|cx| {
            // This store's own count, until its first suspension has ended.
            let own = usize::from(COUNTED.get());
            let mut wakers = self.wakers.lock().unwrap();
            if self.in_wasm.load(Ordering::SeqCst) == own {
                wakers.collecting = true;
                return Poll::Ready(());
            }
            wakers.collector = Some(cx.waker().clone());
            park_as(Park::Collecting);
            Poll::Pending
        })
        .await;
        if let Some(executor) = self.executor.get() {
            executor.pause_compaction();
        }
        *self.started.lock().unwrap() = Some((asked, std::time::Instant::now()));
        true
    }

    /// After this store's collection: lets the others run, then counts this
    /// one as running again.
    async fn resume(&self) {
        if let Some((asked, stopped)) = self.started.lock().unwrap().take() {
            self.collections.fetch_add(1, Ordering::Relaxed);
            self.stopping_ns.fetch_add((stopped - asked).as_nanos() as u64, Ordering::Relaxed);
            self.collecting_ns.fetch_add(stopped.elapsed().as_nanos() as u64, Ordering::Relaxed);
        }
        if let Some(executor) = self.executor.get() {
            executor.resume_compaction();
        }
        if let Some(patch) = &self.safepoints
            && self.patched.load(Ordering::Relaxed)
        {
            patch(false).expect("patching out GC safepoints");
        }
        let after = {
            let mut wakers = self.wakers.lock().unwrap();
            wakers.collecting = false;
            self.pending.store(false, Ordering::SeqCst);
            self.collected.notify_all();
            std::mem::take(&mut wakers.after)
        };
        for waker in after {
            waker.wake();
        }
        std::future::poll_fn(|cx| self.enter_here(cx)).await;
    }

    /// From the epoch callback, run by a signal that stopped the thread inside
    /// a wasm function: whether it may yield there. During a collection it
    /// goes on to its next GC safepoint instead.
    pub fn may_park_unsafely(&self) -> bool {
        if self.pending.load(Ordering::SeqCst) {
            return false;
        }
        // Stays counted while parked; a collection that starts meanwhile
        // waits for it to reach a safepoint.
        park_as(Park::Unsafe);
        true
    }
}

impl wasmtime::StopTheWorld for GcGate {
    fn stop(&self, blocking: bool) -> std::pin::Pin<Box<dyn Future<Output = bool> + Send + '_>> {
        if blocking || BLOCKING_POLL.get() {
            let counted = uncount();
            let polling = POLLING_THREAD_TASK.replace(false);
            let collects = block_here(GcGate::stop(self));
            POLLING_THREAD_TASK.set(polling);
            if collects {
                // Counted again after the collection (`resume`).
                RECOUNT_AFTER_RESUME.set(counted);
            } else if counted {
                self.count_here();
            }
            return Box::pin(std::future::ready(collects));
        }
        Box::pin(GcGate::stop(self))
    }

    fn resume(&self, blocking: bool) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        if blocking || BLOCKING_POLL.get() {
            let polling = POLLING_THREAD_TASK.replace(false);
            block_here(GcGate::resume(self));
            POLLING_THREAD_TASK.set(polling);
            if RECOUNT_AFTER_RESUME.replace(false) {
                self.count_here();
            }
            return Box::pin(std::future::ready(()));
        }
        Box::pin(GcGate::resume(self))
    }
}

/// Stops counting the store polled on this OS thread as running; whether it
/// was counted.
fn uncount() -> bool {
    let counted = COUNTED.replace(false);
    if counted {
        // SAFETY: `gated` and `gated_blocking` set it to their gate, which
        // outlives the poll.
        unsafe { (*CURRENT_GATE.get()).leave() };
    }
    counted
}

/// Runs `f`, which blocks the OS thread, with the store not counted as running
/// (a blocked thread moves no activations), and counts it again after.
fn uncounted<R>(f: impl FnOnce() -> R) -> R {
    let counted = uncount();
    let polling = POLLING_THREAD_TASK.replace(false);
    let r = f();
    POLLING_THREAD_TASK.set(polling);
    if counted {
        // SAFETY: as in `uncount`.
        unsafe { (*CURRENT_GATE.get()).count_here() };
    }
    r
}

/// Runs `f`, part of a host call, with the store counted as stopped, so a
/// collection of the shared GC heap goes on meanwhile. `f` must run no wasm
/// and touch no GC objects; it may suspend through [`suspend`].
pub(crate) fn outside_wasm<R>(caller: &mut Caller<'_, Host>, f: impl FnOnce(&mut Caller<'_, Host>) -> R) -> R {
    let Some(gate) = caller.data().shared.gc_gate.as_deref() else {
        return f(caller);
    };
    if !COUNTED.replace(false) {
        return f(caller);
    }
    gate.leave();
    let r = f(caller);
    // After a collection that is running, if any; already counted if `f`
    // suspended.
    gate.count_here();
    r
}

/// Runs `future` to completion on this OS thread, parking it while pending.
fn block_here<F: Future>(future: F) -> F::Output {
    struct Unpark(std::thread::Thread);
    impl std::task::Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = std::task::Waker::from(Arc::new(Unpark(std::thread::current())));
    let mut cx = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        if let Poll::Ready(out) = future.as_mut().poll(&mut cx) {
            return out;
        }
        std::thread::park();
    }
}

/// A thread's task (its store's whole life on the executor), counted by `gate`
/// while it is polled.
async fn gated<F: Future>(gate: &GcGate, task: F) -> F::Output {
    let mut task = std::pin::pin!(task);
    let cell = ParkCell::new(Park::Safe as u8);
    let cell = &cell;
    std::future::poll_fn(|cx| loop {
        match Park::from_u8(cell.load(Ordering::Relaxed)) {
            Park::Safe => {
                if !gate.try_enter(cx.waker()) {
                    if gate.help() && !crate::executor::others_wait() {
                        continue;
                    }
                    return Poll::Pending;
                }
                COUNTED.set(true);
            }
            // Still counted.
            Park::Unsafe => {
                gate.parked_unsafe.fetch_sub(1, Ordering::Relaxed);
                COUNTED.set(true)
            }
            Park::Collecting => COUNTED.set(false),
        }
        POLLING_THREAD_TASK.set(true);
        CURRENT_GATE.set(gate);
        PARK.set(Park::Safe);
        cell.store(Park::Safe as u8, Ordering::Relaxed);
        CURRENT_PARK.set(cell);
        crate::executor::set_green_tag(cell as *const ParkCell as usize);
        let poll = task.as_mut().poll(cx);
        POLLING_THREAD_TASK.set(false);
        let own = std::ptr::eq(CURRENT_PARK.replace(std::ptr::null()), cell);
        // The store that suspended last (this task's or, after handoffs,
        // another's, which keeps its own record) holds the count if a signal
        // parked it inside wasm.
        let last = if poll.is_pending() { PARK.get() } else { Park::Safe };
        // Goes on with the same store after the collection it stopped for (the
        // wake that follows is one too many, which a future must allow), unless
        // others wait for the worker.
        if COUNTED.replace(false)
            && last != Park::Unsafe
            && !gate.leave()
            && poll.is_pending()
            && gate.pending.load(Ordering::SeqCst)
            && gate.help()
            && own
            && !crate::executor::others_wait()
        {
            continue;
        }
        return poll;
    })
    .await
}

/// `task`, a thread's store on the executor's workers, gated by `gate`: it
/// waits for collections without blocking its worker, and a signal may park
/// it inside wasm (`GcGate::may_park_unsafely`).
pub async fn gated_task<F: Future>(gate: Arc<GcGate>, task: F) -> F::Output {
    gated(&gate, task).await
}

/// `future`, a store polled outside the executor's workers, gated by `gate`:
/// counted while polled, it blocks its OS thread for collections, at its GC
/// safepoints (`GcGate::stop_here_blocking`) and in its allocations.
pub async fn gated_blocking<F: Future>(gate: Arc<GcGate>, future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    std::future::poll_fn(|cx| {
        // Waits out a pending collection; one that starts after the count
        // waits for this store to reach a safepoint.
        block_here(std::future::poll_fn(|cx| gate.enter_here(cx)));
        gate.count_here();
        CURRENT_GATE.set(&*gate);
        BLOCKING_POLL.set(true);
        let poll = future.as_mut().poll(cx);
        BLOCKING_POLL.set(false);
        if COUNTED.replace(false) {
            gate.leave();
        }
        poll
    })
    .await
}

impl GcGate {
    /// From the epoch callback of a store in `gated_blocking`: blocks the OS
    /// thread for a pending collection, uncounted meanwhile.
    pub fn stop_here_blocking(&self) {
        if self.pending.load(Ordering::SeqCst) {
            uncounted(|| {
                self.help();
                block_here(std::future::poll_fn(|cx| self.enter_here(cx)))
            });
        }
    }
}

impl Shared {
    /// Lets every parked thread fiber return, dropping its store.
    fn end_parked(&self) {
        for slot in self.parked.drain() {
            slot.give(Job::End);
        }
    }

    /// Spawns the task of a thread (a store), gated if the run collects the
    /// shared GC heap.
    fn spawn_thread_task(&'static self, task: impl Future<Output = ()> + Send + 'static) {
        match &self.gc_gate {
            Some(gate) => self.backend.spawn(gated(gate, task)),
            None => self.backend.spawn(task),
        }
    }
}

/// Waits on waiter queues (shared-everything-threads) as futures on the run's
/// own parker, so a waiting green thread frees its worker and `stop` wakes it.
struct RunWaitqueues(&'static Shared);

impl wasmtime::WaitqueueParker for RunWaitqueues {
    fn wait<'a>(
        &'a self,
        key: u64,
        still_expected: Box<dyn FnOnce() -> bool + Send + 'a>,
        timeout: Option<Duration>,
    ) -> std::pin::Pin<Box<dyn Future<Output = wasmtime::Result<u32>> + Send + 'a>> {
        let shared = self.0;
        Box::pin(async move {
            let waiter = WaiterHandle::new();
            // Under the shard lock, which `stop` takes after setting the flag.
            let check = move || !shared.stopped.load(Ordering::Relaxed) && still_expected();
            let r = shared.waitqueues.wait(waiter.get(), key, check, timeout).await;
            if shared.stopped.load(Ordering::Relaxed) {
                return Err(stopped_error());
            }
            Ok(r as u32)
        })
    }

    fn notify(&self, key: u64, count: u32) -> u32 {
        self.0.waitqueues.notify(key, count)
    }
}

fn stopped_error() -> wasmtime::Error {
    wasmtime::Error::new(Stopped)
}

fn new_store(shared: &'static Shared, tid: i32, thread: Option<ThreadState>, role: Role) -> Store<Host> {
    shared.live_stores.fetch_add(1, Ordering::Relaxed);
    let seen_wake = shared.wake_gen.load(Ordering::SeqCst);
    let limits = match shared.max_memory_size {
        Some(bytes) => StoreLimitsBuilder::new().memory_size(bytes).build(),
        None => StoreLimits::default(),
    };
    let host = Host {
        shared,
        local: LocalStats::default(),
        waiter: WaiterHandle::new(),
        tid,
        thread,
        role,
        seen_wake,
        limits,
        no_preempt: None,
        first_job: None,
        in_job: false,
        start_arg: 0,
        job_slot: None,
        stack_pointer: None,
    };
    let mut store = Store::new(&shared.engine, host);
    if let Some(heap) = &shared.gc_heap {
        // A new store has no GC heap, and the heap is of this engine.
        store.set_shared_gc_heap(heap).unwrap();
    }
    store.set_waitqueue_parker(shared.waitqueue_parker.get_or_init(|| Arc::new(RunWaitqueues(shared))).clone());
    if let Some(bytes) = shared.max_memory_size {
        // A generational heap of the store's own does not ask the limiter.
        store.max_own_gc_heap_size(bytes);
        // The memory is shared: each store sees its whole size.
        store.limiter(|host| &mut host.limits);
    }
    store.set_epoch_deadline(1);
    store.epoch_deadline_callback(|mut s| {
        let host = s.data_mut();
        #[cfg(unix)]
        let from_signal = crate::preempt::from_signal();
        // From a signal too: greent resumes the wasm into the trap (preempt.rs).
        if host.shared.stopped.load(Ordering::Relaxed) {
            return Err(stopped_error());
        }
        // SAFETY: the store's own slot, read while its wasm is stopped here.
        if let Some(p) = host.no_preempt
            && unsafe { p.0.read() } != 0
        {
            // The guest asked not to move to another worker (Ayu's
            // per-worker allocation caches); it yields at a later tick.
            return Ok(UpdateDeadline::Continue(1));
        }
        #[cfg(unix)]
        if from_signal
            && let Some(gate) = &host.shared.gc_gate
            && !gate.may_park_unsafely()
        {
            return Ok(UpdateDeadline::Continue(1));
        }
        host.local.preemptions += 1;
        Ok(UpdateDeadline::YieldCustom(1, Box::pin(yield_global())))
    });
    store
}

fn spawn_thread(caller: &mut Caller<'_, Host>, start_arg: i32) -> wasmtime::Result<i32> {
    let shared = caller.data().shared;
    if shared.stopped.load(Ordering::Relaxed) {
        return Err(stopped_error());
    }
    // Spawners at once may each pass the check, so the limit can be
    // exceeded by up to the number of workers.
    let max = shared.tuning.max_threads as u64;
    if max != 0 {
        let live = shared.stats.threads_spawned.load(Ordering::Relaxed)
            - shared.stats.threads_done.load(Ordering::Relaxed);
        if live >= max {
            return Ok(SPAWN_FAILED);
        }
    }
    let tid = shared.next_tid.fetch_add(1, Ordering::Relaxed);
    if tid > MAX_TID {
        return Ok(SPAWN_FAILED);
    }
    // The spawner is still the only thread.
    if tid == 1 && shared.tuning.dense_memories && shared.hooks.is_none() {
        shared.memory.0.end_dense_use();
    }
    let mut state = None;
    if let Some(hooks) = &shared.hooks {
        let parent = caller.data_mut().thread.as_deref_mut().expect("a thread of an embedded run has its state");
        match hooks.spawn(parent, tid, start_arg) {
            Some(s) => state = Some(s),
            None => return Ok(SPAWN_FAILED),
        }
    }
    shared.stats.threads_spawned.fetch_add(1, Ordering::Relaxed);
    if shared.tuning.park_threads
        && let Some(slot) = shared.parked.pop()
    {
        slot.give(Job::Run { tid, arg: start_arg, state });
        return Ok(tid);
    }
    // Taken now, while this (spawning) thread keeps the main store alive: the
    // new thread may start only after every other thread, `main` included,
    // has finished, and then the main store would be gone.
    let reused = if shared.tuning.reuse_instances { shared.idle_instances.pop() } else { None };
    let main = match (&reused, shared.shared_start.get()) {
        (None, Some(start)) => start.main.upgrade(),
        _ => None,
    };
    shared.spawn_thread_task(async move {
        let mut state = state;
        if shared.stopped.load(Ordering::Relaxed) {
            return shared.thread_ended(state);
        }
        let mut thread = match reused {
            Some(mut t) => {
                // A shared instance's per-thread state starts over; a reused
                // instance of its own needs nothing (see `reusable_instances`).
                if let Err(e) = reset_thread_state(shared, &mut t) {
                    shared.spawned_failed(e, state.as_deref_mut(), start_arg, Vec::new());
                    return shared.thread_ended(state);
                }
                t
            }
            // Boxed: the instantiation future is large, and inline it would stay in
            // every parked thread's task for the thread's whole life.
            None => match Box::pin(new_thread_instance(shared, main)).await {
                Ok(t) => t,
                Err(e) => {
                    shared.spawned_failed(e, state.as_deref_mut(), start_arg, Vec::new());
                    return shared.thread_ended(state);
                }
            },
        };
        if let (Some(hooks), Some(instance), Some(t)) = (&shared.hooks, thread.instance, state.as_deref_mut())
            && let Err(e) =
                hooks.instantiated(t, &mut InstanceGlobals { store: &mut thread.store, instance, exports: &shared.exported_globals })
        {
            shared.spawned_failed(e, state.as_deref_mut(), start_arg, Vec::new());
            return shared.thread_ended(state);
        }
        let host = thread.store.data_mut();
        host.stack_pointer = thread.stack_pointer;
        begin_thread(&mut thread.store.as_context_mut(), tid, start_arg, state);
        SchedGlobals::attach(shared, &mut thread.store, thread.instance);
        if shared.tuning.handoff {
            crate::executor::set_green(Some(thread.store.handoff_target()));
        }
        let thread_loop = thread.thread_loop.clone().filter(|_| shared.tuning.park_threads);
        let result = match thread_loop {
            Some(run) => {
                thread.store.data_mut().first_job = Some((tid, start_arg));
                run.call_async(&mut thread.store, ()).await
            }
            None => thread.start.call_async(&mut thread.store, (tid, start_arg)).await,
        };
        crate::executor::set_green(None);
        let host = thread.store.data_mut();
        // The loop returns, or fails outside a thread, only after `next_job`
        // ended the last thread.
        if !host.in_job {
            return;
        }
        let start_arg = host.start_arg;
        let mut state = end_thread(host);
        let finished = result.is_ok();
        if let Err(e) = result {
            let globals = match (shared.hooks.is_some(), thread.instance) {
                (true, Some(instance)) => exported_globals(&mut thread.store, instance),
                _ => Vec::new(),
            };
            shared.spawned_failed(e, state.as_deref_mut(), start_arg, globals);
        }
        shared.thread_ended(state);
        if finished && shared.tuning.reuse_instances {
            shared.idle_instances.push(thread, || shared.ending.get().is_none());
        }
    });
    Ok(tid)
}

/// Sets a store up to run thread `tid`.
fn begin_thread(store: &mut wasmtime::StoreContextMut<'_, Host>, tid: i32, start_arg: i32, state: Option<ThreadState>) {
    let host = store.data_mut();
    let shared = host.shared;
    host.tid = tid;
    host.start_arg = start_arg;
    host.in_job = true;
    // A reused store: a wake_all before this thread began is not for it.
    host.seen_wake = shared.wake_gen.load(Ordering::SeqCst);
    host.thread = state;
    if let Some(release) = &shared.guest_release
        && let Some(sp) = host.stack_pointer
        && let Some(r) = find_guest_stack(shared, start_arg as u32)
    {
        crate::executor::set_guest_stack(r.lo, r.top, sp.0, release);
    }
    store.set_epoch_deadline(1);
}

/// Merges a finished thread's counters and returns its embedder state.
fn end_thread(host: &mut Host) -> Option<ThreadState> {
    let local = std::mem::take(&mut host.local);
    host.shared.stats.merge(&local);
    host.in_job = false;
    host.thread.take()
}

/// `greent.next_job` (`THREAD_LOOP_EXPORT`): ends the thread that returned
/// and parks this fiber until a spawn gives it the next one.
fn next_job(caller: &mut Caller<'_, Host>) -> wasmtime::Result<i64> {
    let pack = |tid: i32, arg: i32| (i64::from(tid) << 32) | i64::from(arg as u32);
    let host = caller.data_mut();
    if let Some((tid, arg)) = host.first_job.take() {
        return Ok(pack(tid, arg));
    }
    let shared = host.shared;
    let state = end_thread(host);
    shared.thread_ended(state);
    if shared.stopped.load(Ordering::Relaxed) {
        return Ok(-1);
    }
    // The guest may free the thread's stack once it returned: a parked
    // fiber must not have it released.
    if let Some(release) = &shared.guest_release {
        crate::executor::set_guest_stack(0, 0, std::ptr::null(), release);
    }
    let slot = host.job_slot.get_or_insert_with(Default::default).clone();
    if !shared.parked.push(slot.clone(), || shared.ending.get().is_none()) {
        return Ok(-1);
    }
    // No stop future: a stop ends the run, and the run's end gives every
    // parked fiber `Job::End` (`Shared::end_parked`).
    let job = suspend(caller, |cx| slot.poll_job(cx))?;
    resumed(caller);
    match job {
        Job::End => Ok(-1),
        Job::Run { tid, arg, state } => {
            begin_thread(&mut caller.as_context_mut(), tid, arg, state);
            Ok(pack(tid, arg))
        }
    }
}

/// The green thread of `RunHandle::call_aside`.
fn spawn_aside(
    shared: &'static Shared,
    thread: ThreadState,
    entry: String,
    args: Vec<Val>,
) -> tokio::sync::oneshot::Receiver<AsideDone> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    if shared.stopped.load(Ordering::Acquire) {
        let _ = tx.send((Err(stopped_error()), thread, Vec::new()));
        return rx;
    }
    let tid = shared.next_tid.fetch_add(1, Ordering::Relaxed);
    shared.stats.threads_spawned.fetch_add(1, Ordering::Relaxed);
    shared.spawn_thread_task(async move {
        let mut store = new_store(shared, tid, Some(thread), Role::Aside(Some(tx)));
        let mut globals = Vec::new();
        let result = Box::pin(async {
            let pre = shared.pre.get().expect("InstancePre is set before any guest runs");
            let instance = pre.instantiate_async(&mut store).await?;
            instantiated_in_store(shared, &mut store, instance)?;
            let r = call_entry(&mut store, instance, &entry, &args).await;
            if r.is_err() {
                globals = exported_globals(&mut store, instance);
            }
            r
        })
        .await;
        let host = store.data_mut();
        let local = std::mem::take(&mut host.local);
        shared.stats.merge(&local);
        let thread = host.thread.take().expect("the aside thread's state");
        if let Role::Aside(Some(tx)) = std::mem::replace(&mut host.role, Role::Ended) {
            let _ = tx.send((result, thread, globals));
        }
        shared.thread_ended(None);
    });
    rx
}

/// Calls the export `entry` with `args`, untyped.
async fn call_entry(
    store: &mut Store<Host>,
    instance: wasmtime::Instance,
    entry: &str,
    args: &[Val],
) -> wasmtime::Result<Vec<Val>> {
    let func = instance
        .get_func(&mut *store, entry)
        .ok_or_else(|| wasmtime::format_err!("the module exports no function `{entry}`"))?;
    let mut results = func
        .ty(&*store)
        .results()
        .map(|t| Val::default_for_ty(&t).ok_or_else(|| wasmtime::format_err!("`{entry}` returns a type without a default value")))
        .collect::<wasmtime::Result<Vec<_>>>()?;
    func.call_async(&mut *store, args, &mut results).await?;
    Ok(results)
}

/// Puts a reused thread store's globals and tables back to a new thread's.
fn reset_thread_state(shared: &'static Shared, thread: &mut ThreadInstance) -> wasmtime::Result<()> {
    let Some(start) = shared.shared_start.get() else {
        for global in &thread.initial_globals {
            global.reset(&mut thread.store)?;
        }
        return Ok(());
    };
    let module = shared.pre.get().expect("InstancePre is set before any guest runs").module();
    thread.store.reset_shared_module(module, Some(&start.template))?;
    thread.stack_pointer = module
        .thread_global_slot(STACK_POINTER_EXPORT)
        .map(|slot| GlobalPtr(thread.store.thread_global_ptr(slot).as_ptr().cast_const().cast()));
    Ok(())
}

/// `main`: with a shared instance, the main store, taken when the thread was spawned.
async fn new_thread_instance(shared: &'static Shared, main: Option<Arc<MainStore>>) -> wasmtime::Result<ThreadInstance> {
    shared.stats.thread_instances_created.fetch_add(1, Ordering::Relaxed);
    let mut store = new_store(shared, 0, None, Role::Spawned);
    let pre = shared.pre.get().expect("InstancePre is set before any guest runs");
    if let Some(start) = shared.shared_start.get() {
        let main = main.ok_or_else(|| wasmtime::Error::msg("the main store is gone"))?;
        let module = pre.module();
        store.adopt_shared_module(module, Some(&start.template))?;
        // SAFETY: the funcref is the main instance's, whose store `main`
        // keeps alive, and this store adopted its module.
        let start = unsafe { wasmtime::Func::from_raw(&mut store, start.func) }
            .expect("wasi_thread_start is not null")
            .typed::<(i32, i32), ()>(&store)?;
        let thread_loop = match shared.shared_start.get().and_then(|s| s.thread_loop) {
            // SAFETY: as `start` above.
            Some(f) => Some(unsafe { wasmtime::Func::from_raw(&mut store, f) }.expect("the loop is not null").typed::<(), ()>(&store)?),
            None => None,
        };
        let stack_pointer = module
            .thread_global_slot(STACK_POINTER_EXPORT)
            .map(|slot| GlobalPtr(store.thread_global_ptr(slot).as_ptr().cast_const().cast()));
        return Ok(ThreadInstance { store, start, thread_loop, stack_pointer, initial_globals: Vec::new(), instance: None, _main: Some(main) });
    }
    let exports = shared.thread_exports.get_or_init(|| ThreadExports::new(pre.module()));
    let instance = pre.instantiate_async(&mut store).await?;
    let start = exports
        .start
        .as_ref()
        .and_then(|e| instance.get_module_export(&mut store, e))
        .and_then(wasmtime::Extern::into_func)
        .ok_or_else(|| wasmtime::Error::msg("no function export `wasi_thread_start` of type (i32, i32) -> ()"))?;
    // SAFETY: `ThreadExports::new` checked the export's type in the module
    // this instance was made from. `typed` would check it again for every
    // instance, raising and dropping a reference count all workers share.
    let start = unsafe { wasmtime::TypedFunc::new_unchecked(&store, start) };
    let thread_loop = exports
        .thread_loop
        .as_ref()
        .and_then(|e| instance.get_module_export(&mut store, e))
        .and_then(wasmtime::Extern::into_func)
        .map(|f| f.typed::<(), ()>(&store))
        .transpose()?;
    let stack_pointer = exports
        .stack_pointer
        .as_ref()
        .and_then(|e| instance.get_module_export(&mut store, e))
        .and_then(wasmtime::Extern::into_global)
        .filter(|g| matches!(g.ty(&store).content(), wasmtime::ValType::I32))
        .map(|g| GlobalPtr(g.as_ptr(&store).cast()));
    let globals: Vec<wasmtime::Global> = exports
        .reset_globals
        .iter()
        .filter_map(|e| instance.get_module_export(&mut store, e)?.into_global())
        .collect();
    let initial_globals = globals.into_iter().map(|g| InitialGlobal::new(&mut store, g)).collect();
    Ok(ThreadInstance { store, start, thread_loop, stack_pointer, initial_globals, instance: Some(instance), _main: None })
}

/// See `Shared::thread_exports`.
struct ThreadExports {
    /// `wasi_thread_start`, if it has type `(i32, i32) -> ()`.
    start: Option<wasmtime::ModuleExport>,
    stack_pointer: Option<wasmtime::ModuleExport>,
    thread_loop: Option<wasmtime::ModuleExport>,
    /// The globals exported with `RESET_GLOBAL_PREFIX`, in export order.
    reset_globals: Vec<wasmtime::ModuleExport>,
}

impl ThreadExports {
    fn new(module: &wasmtime::Module) -> Self {
        let reset_globals = module
            .exports()
            .filter(|e| e.name().starts_with(RESET_GLOBAL_PREFIX) && e.ty().global().is_some())
            .filter_map(|e| module.get_export_index(e.name()))
            .collect();
        ThreadExports {
            start: module
                .get_export("wasi_thread_start")
                .and_then(|ty| ty.func().cloned())
                .filter(|ty| {
                    ty.params().map(|p| p.matches(&wasmtime::ValType::I32)).eq([true, true])
                        && ty.results().len() == 0
                })
                .and_then(|_| module.get_export_index("wasi_thread_start")),
            stack_pointer: module.get_export_index(STACK_POINTER_EXPORT),
            thread_loop: module.get_export_index(THREAD_LOOP_EXPORT),
            reset_globals,
        }
    }
}

/// The new thread's guest stack, trying the `struct pthread` offset that
/// matched for earlier threads first.
fn find_guest_stack(shared: &Shared, start_arg: u32) -> Option<guest_stack::Range> {
    let hint = shared.pthread_offset.load(Ordering::Relaxed);
    let found = guest_stack::find(&shared.memory, start_arg, hint)?;
    shared.pthread_offset.store(found.1, Ordering::Relaxed);
    Some(found.0)
}


fn timeout_from_ns(ns: i64) -> Option<Duration> {
    u64::try_from(ns).ok().map(Duration::from_nanos)
}

fn effective_addr(addr: i32, offset: i32) -> u64 {
    u64::from(addr as u32) + u64::from(offset as u32)
}

/// A 64-bit memory's address with the offset; past the address space traps.
fn effective_addr64(addr: i64, offset: i64) -> wasmtime::Result<u64> {
    (addr as u64).checked_add(offset as u64).ok_or_else(|| wasmtime::Trap::MemoryOutOfBounds.into())
}

#[inline]
fn wait32(caller: &mut Caller<'_, Host>, addr: u64, expected: i32, timeout: i64) -> wasmtime::Result<i32> {
    let shared = caller.data().shared;
    let cell = shared.memory.atomic_u32(addr)?;
    let stopped = &shared.stopped;
    let still = move || !stopped.load(Ordering::Relaxed) && cell.load(Ordering::SeqCst) == expected as u32;
    wait_on(caller, addr, still, timeout)
}

#[inline]
fn wait64(caller: &mut Caller<'_, Host>, addr: u64, expected: i64, timeout: i64) -> wasmtime::Result<i32> {
    let shared = caller.data().shared;
    let cell = shared.memory.atomic_u64(addr)?;
    let stopped = &shared.stopped;
    let still = move || !stopped.load(Ordering::Relaxed) && cell.load(Ordering::SeqCst) == expected as u64;
    wait_on(caller, addr, still, timeout)
}

#[inline]
fn notify(caller: &mut Caller<'_, Host>, addr: u64, count: i32) -> wasmtime::Result<i32> {
    let shared = &caller.data().shared;
    // the instruction traps on out-of-bounds / misaligned addresses even with no waiters
    shared.memory.atomic_u32(addr)?;
    let woken = shared.parker.notify(addr, count as u32);
    let host = caller.data_mut();
    host.local.notifies_woken += u64::from(woken);
    host.local.notify_calls += 1;
    if host.shared.tuning.trace_addrs {
        host.local.addrs.entry(addr).or_default().notifies += 1;
    }
    Ok(woken as i32)
}

/// The host functions of Ayu's modules (ayu-lang SPEC §10) that greent has so far.
fn add_ayu(linker: &mut Linker<Host>) -> wasmtime::Result<()> {
    // An Ayu string: its length (u32) at `ptr`, its UTF-8 bytes after it.
    linker.func_wrap("ayu:stdio", "print_str", |mut caller: Caller<'_, Host>, ptr: i32| -> wasmtime::Result<()> {
        let Some(wasmtime::Extern::SharedMemory(memory)) = caller.get_export("memory") else {
            wasmtime::bail!("ayu:stdio.print_str: no shared memory exported");
        };
        let data = memory.data();
        let read = |at: usize, len: usize| -> wasmtime::Result<Vec<u8>> {
            let cells = data.get(at..at.checked_add(len).unwrap_or(usize::MAX))
                .ok_or_else(|| wasmtime::format_err!("ayu:stdio.print_str: string out of bounds"))?;
            // SAFETY: reading bytes of the guest's shared memory; a racing
            // writer can only change what is printed.
            Ok(cells.iter().map(|c| unsafe { *c.get() }).collect())
        };
        let at = ptr as u32 as usize;
        let len = u32::from_le_bytes(read(at, 4)?.try_into().expect("4 bytes")) as usize;
        let bytes = read(at + 4, len)?;
        use std::io::Write;
        let mut out = std::io::stdout().lock();
        out.write_all(&bytes)?;
        out.write_all(b"\n")?;
        Ok(())
    })?;
    linker.func_wrap("ayu:clock", "monotonic", |_: Caller<'_, Host>| -> i64 {
        static START: std::sync::LazyLock<std::time::Instant> = std::sync::LazyLock::new(std::time::Instant::now);
        START.elapsed().as_nanos() as i64
    })?;
    Ok(())
}

fn add_atomics(linker: &mut Linker<Host>) -> wasmtime::Result<()> {
    // Only reached through call_indirect or a ref.func; direct calls compile
    // to a prefetch or to nothing.
    linker.func_wrap(IMPORT_MODULE, PREFETCH, |_: Caller<'_, Host>, _addr: i32| {})?;
    linker.func_wrap(IMPORT_MODULE, NEXT_JOB, |mut c: Caller<'_, Host>| next_job(&mut c))?;
    linker.func_wrap(IMPORT_MODULE, WAIT_UNSHARED, |_: Caller<'_, Host>| -> wasmtime::Result<()> {
        Err(wasmtime::Trap::AtomicWaitNonSharedMemory.into())
    })?;
    // Sync host functions that suspend through the patched `Caller::block_on_poll`:
    // no boxed futures and none of the async host-function wrapping per wait.
    linker.func_wrap(IMPORT_MODULE, WAIT32, |mut c: Caller<'_, Host>, addr: i32, expected: i32, timeout: i64, offset: i32| {
        wait32(&mut c, effective_addr(addr, offset), expected, timeout)
    })?;
    linker.func_wrap(IMPORT_MODULE, WAIT64, |mut c: Caller<'_, Host>, addr: i32, expected: i64, timeout: i64, offset: i32| {
        wait64(&mut c, effective_addr(addr, offset), expected, timeout)
    })?;
    linker.func_wrap(IMPORT_MODULE, NOTIFY, |mut c: Caller<'_, Host>, addr: i32, count: i32, offset: i32| {
        notify(&mut c, effective_addr(addr, offset), count)
    })?;
    linker.func_wrap(IMPORT_MODULE, WAIT32_M64, |mut c: Caller<'_, Host>, addr: i64, expected: i32, timeout: i64, offset: i64| {
        wait32(&mut c, effective_addr64(addr, offset)?, expected, timeout)
    })?;
    linker.func_wrap(IMPORT_MODULE, WAIT64_M64, |mut c: Caller<'_, Host>, addr: i64, expected: i64, timeout: i64, offset: i64| {
        wait64(&mut c, effective_addr64(addr, offset)?, expected, timeout)
    })?;
    linker.func_wrap(IMPORT_MODULE, NOTIFY_M64, |mut c: Caller<'_, Host>, addr: i64, count: i32, offset: i64| {
        notify(&mut c, effective_addr64(addr, offset)?, count)
    })?;
    Ok(())
}

/// `greent.strip_types(name, name_len, src, src_len, out, cap) -> i32`: writes
/// the JavaScript for the TypeScript at `src` to `out` and returns its length,
/// or on an error writes the messages and returns minus their length. Writes
/// nothing when the result is longer than `cap`, so the guest can call again
/// with a larger buffer.
#[cfg(feature = "typescript")]
fn add_strip_types(linker: &mut Linker<Host>) -> wasmtime::Result<()> {
    linker.func_wrap(
        IMPORT_MODULE,
        crate::ts::STRIP_TYPES,
        |caller: Caller<'_, Host>, name: i32, name_len: i32, src: i32, src_len: i32, out: i32, cap: i32| {
            let shared = caller.data().shared;
            let name = shared.memory.read(name as u32, name_len as u32)?;
            let source = shared.memory.read(src as u32, src_len as u32)?;
            let result = shared.ts.strip(&String::from_utf8_lossy(&name), source);
            let (bytes, sign) = match &*result {
                Ok(js) => (js.as_bytes(), 1),
                Err(messages) => (messages.as_bytes(), -1),
            };
            let len = i32::try_from(bytes.len()).map_err(|_| wasmtime::Error::msg("strip_types: result over 2 GiB"))?;
            if bytes.len() <= cap as u32 as usize {
                shared.memory.write(out as u32, bytes)?;
            }
            Ok(sign * len)
        },
    )?;
    Ok(())
}

fn wait_on(
    caller: &mut Caller<'_, Host>,
    addr: u64,
    still_expected: impl FnOnce() -> bool + Send,
    timeout_ns: i64,
) -> wasmtime::Result<i32> {
    let shared = caller.data().shared;
    let waiter = caller.data().waiter.get();
    let seen = caller.data().seen_wake;
    let mut permit = false;
    let r = {
        let permit = &mut permit;
        // Checked with the value, under the parker's shard lock, which
        // `wake_all` takes after bumping the generation: a wait starting
        // during a `wake_all` either sees the new generation or is queued
        // before the wake reaches its shard.
        // Relaxed: the shard lock orders it after `wake_all`'s bump.
        let check = move || {
            if shared.wake_gen.load(Ordering::Relaxed) != seen {
                *permit = true;
                return false;
            }
            still_expected()
        };
        let mut wait = std::pin::pin!(shared.parker.wait(waiter, addr, check, timeout_from_ns(timeout_ns)));
        suspend(caller, |cx| wait.as_mut().poll(cx))?
    };
    if shared.stopped.load(Ordering::Relaxed) {
        return Err(stopped_error());
    }
    // A `wake_all` reaches this thread once: through the permit, or by
    // waking it (as a notify does).
    let r = if permit { crate::parker::WAIT_OK } else { r };
    if r == crate::parker::WAIT_OK {
        let wake_gen = shared.wake_gen.load(Ordering::Relaxed);
        if wake_gen != seen {
            caller.data_mut().seen_wake = wake_gen;
        }
    }
    record_wait(caller.data_mut(), addr, r);
    resumed(caller);
    Ok(r)
}

/// `block_on` that also ends, with [`Stopped`], when the run is stopped.
pub(crate) fn block_on_stoppable<F: Future + Send>(caller: &mut Caller<'_, Host>, fut: F) -> wasmtime::Result<F::Output> {
    let shared = caller.data().shared;
    // Both on the heap, not the fiber stack: a waiting future may sit in
    // intrusive lists other threads write to (tokio's `Notify` links its
    // waiters), and a thread parked for long has its stack compacted, its
    // pages returned to the OS and later copied back over such writes.
    let mut stop = Box::pin(shared.stop_notify.notified());
    // Registered before the flag is read, so a stop after the read wakes it.
    stop.as_mut().enable();
    if shared.stopped.load(Ordering::SeqCst) {
        return Err(stopped_error());
    }
    let mut fut = Box::pin(fut);
    let r = suspend(caller, |cx| match fut.as_mut().poll(cx) {
        Poll::Ready(v) => Poll::Ready(Some(v)),
        Poll::Pending => stop.as_mut().poll(cx).map(|()| None),
    })?;
    let r = r.ok_or_else(stopped_error)?;
    resumed(caller);
    Ok(r)
}

/// Suspends the calling green thread until `poll` is ready.
fn suspend<R>(
    caller: &mut Caller<'_, Host>,
    poll: impl FnMut(&mut Context<'_>) -> Poll<R> + Send,
) -> wasmtime::Result<R> {
    let in_this_frame = 0u8;
    crate::executor::note_stack(std::ptr::addr_of!(in_this_frame) as usize);
    // From `outside_wasm` the store is not counted; a collection must not
    // read its activations while the fiber moves them.
    if let Some(gate) = caller.data().shared.gc_gate.as_deref()
        && POLLING_THREAD_TASK.get()
    {
        gate.count_here();
    }
    if caller.data().shared.tuning.handoff {
        let Some(gate) = caller.data().shared.gc_gate.as_deref() else {
            // SAFETY: `pick_handoff` only returns parked green threads that
            // this worker owns until the current poll returns, with a Context
            // that stays valid while they run.
            return unsafe { caller.block_on_poll_handoff(poll, crate::executor::pick_handoff) };
        };
        // With collections, only to a store parked out of wasm, and not while
        // one is pending; the target runs within this poll's count and keeps
        // its own park record.
        let gate = gate as *const GcGate as usize;
        let pick = move || {
            // SAFETY: the gate lives in the run's `Shared`, which outlives it.
            let gate = unsafe { &*(gate as *const GcGate) };
            if gate.pending.load(Ordering::SeqCst) {
                return None;
            }
            let (target, cx, tag) = crate::executor::pick_handoff_if(|tag| {
                // SAFETY: a nonzero tag is the cell of a live task (`gated`).
                tag != 0 && Park::from_u8(unsafe { (*(tag as *const ParkCell)).load(Ordering::Relaxed) }) == Park::Safe
            })?;
            CURRENT_PARK.set(tag as *const ParkCell);
            Some((target, cx))
        };
        // SAFETY: as above.
        unsafe { caller.block_on_poll_handoff(poll, pick) }
    } else {
        caller.block_on_poll(poll)
    }
}

fn resumed(caller: &mut Caller<'_, Host>) {
    if caller.data().shared.tuning.reset_deadline_on_resume {
        caller.as_context_mut().set_epoch_deadline(1);
    }
}

fn record_wait(host: &mut Host, addr: u64, r: i32) {
    let local = &mut host.local;
    if host.shared.tuning.trace_addrs {
        local.addrs.entry(addr).or_default().waits += 1;
    }
    if r == crate::parker::WAIT_NOT_EQUAL {
        local.wait_not_equal += 1;
    } else {
        local.parks += 1;
    }
}

fn add_wasi(linker: &mut Linker<Host>) -> wasmtime::Result<()> {
    greent_wasi::add_to_linker(linker)?;
    linker.func_wrap(WASI, "proc_exit", |_: Caller<'_, Host>, code: i32| -> wasmtime::Result<()> {
        Err(wasmtime::Error::new(ProcExit(code)))
    })?;
    linker.func_wrap_async(WASI, "sched_yield", |mut caller: Caller<'_, Host>, (): ()| {
        Box::new(async move {
            yield_global().await;
            if caller.data().shared.stopped.load(Ordering::Relaxed) {
                return Err(stopped_error());
            }
            resumed(&mut caller);
            Ok(ERRNO_SUCCESS)
        })
    })?;
    linker.func_wrap("wasi", "thread-spawn", |mut caller: Caller<'_, Host>, start_arg: i32| {
        spawn_thread(&mut caller, start_arg)
    })?;
    Ok(())
}

/// What an embedded run adds to the CLI's (`embed::run`).
pub(crate) struct Embedding {
    pub hooks: Arc<dyn ThreadHooks>,
    pub main: ThreadState,
    pub entry: String,
    pub args: Vec<Val>,
    pub async_preemption: bool,
    pub tick: Duration,
}

/// How an embedded run ended, with the main thread's results and state.
pub(crate) struct EmbeddedEnd {
    pub ending: Ending,
    pub trap: Option<wasmtime::Error>,
    pub trap_globals: Globals,
    pub results: Vec<Val>,
    pub main: Option<ThreadState>,
    pub run: RunHandle,
}

/// Runs `_start` and returns the process exit code once it returns or any thread exits the process.
pub async fn run(
    engine: Engine,
    module: Module,
    wasi: &WasiCtxBuilder,
    tuning: Tuning,
    max_memory_size: Option<usize>,
    backend: Backend,
) -> wasmtime::Result<(i32, &'static Shared)> {
    let (shared, _) = launch(engine, module, wasi, tuning, max_memory_size, backend, None)?;
    shared.exit_notify.notified().await;
    let code = match shared.ending.get().expect("ending is set before notify") {
        Ending::Returned => 0,
        Ending::Exit(code) => *code,
        // As the Wasmtime CLI: a trap exits as an abort would (128 + SIGABRT
        // on Unix, 3 on Windows), any other error with 1.
        Ending::Trap if shared.trap.lock().unwrap().as_ref().is_some_and(|e| e.is::<wasmtime::Trap>()) => {
            if cfg!(windows) { 3 } else { 134 }
        }
        Ending::Trap | Ending::Stopped => 1,
    };
    // The program is over: drop pooled instances, and with them the main
    // store once no thread still runs its instance.
    shared.idle_instances.clear();
    shared.end_parked();
    Ok((code, shared))
}

/// Runs `embedding.entry` until it returns, or the run exits, traps or is
/// stopped; then waits for the main thread to end (stopping it if needed).
pub(crate) async fn run_embedded(
    engine: Engine,
    module: Module,
    wasi: &WasiCtxBuilder,
    tuning: Tuning,
    max_memory_size: Option<usize>,
    backend: Backend,
    embedding: Embedding,
) -> wasmtime::Result<EmbeddedEnd> {
    let (shared, main_rx) = launch(engine, module, wasi, tuning, max_memory_size, backend, Some(embedding))?;
    shared.exit_notify.notified().await;
    if !matches!(shared.ending.get(), Some(Ending::Returned)) {
        shared.stop();
    }
    let (results, main) = main_rx.expect("an embedded run has a main receiver").await.expect("the main thread reports its end");
    shared.idle_instances.clear();
    shared.end_parked();
    let ending = *shared.ending.get().expect("ending is set before notify");
    let trap = shared.trap.lock().unwrap_or_else(|e| e.into_inner()).take();
    let trap_globals = std::mem::take(&mut *shared.trap_globals.lock().unwrap_or_else(|e| e.into_inner()));
    Ok(EmbeddedEnd { ending, trap, trap_globals, results, main, run: RunHandle { shared } })
}

type MainRx = tokio::sync::oneshot::Receiver<(Vec<Val>, Option<ThreadState>)>;

/// Sets up the shared state and starts the main thread.
fn launch(
    engine: Engine,
    module: Module,
    wasi: &WasiCtxBuilder,
    tuning: Tuning,
    max_memory_size: Option<usize>,
    backend: Backend,
    embedding: Option<Embedding>,
) -> wasmtime::Result<(&'static Shared, Option<MainRx>)> {
    // wasi-threads leaves the import's name to the module: wasi-libc's
    // `env.memory`, the wasi-threads tests' `foo.bar`. The rewrite turns a
    // defined memory into an `env.memory` import.
    let (memory_module, memory_name, memory_ty) = module
        .imports()
        .find_map(|i| match i.ty() {
            ExternType::Memory(m) => Some((i.module().to_string(), i.name().to_string(), m)),
            _ => None,
        })
        .ok_or_else(|| wasmtime::Error::msg("guest must import a shared memory (build for wasm32-wasip1-threads)"))?;
    // The memory is created here, outside any store, so its limiter cannot refuse it.
    if let Some(limit) = max_memory_size {
        let initial = memory_ty.minimum().saturating_mul(memory_ty.page_size());
        if initial > limit as u64 {
            wasmtime::bail!("the guest's memory starts at {initial} bytes, more than the limit of {limit}");
        }
    }
    // Threads' stacks are far apart in the memory and mostly untouched, so huge
    // pages would cost each thread a lot; one thread uses the memory densely.
    // The first spawn ends that (`spawn_thread`), but not for a GC heap. An
    // embedder can start threads itself.
    let dense = tuning.dense_memories && embedding.is_none();
    engine.set_dense_memories(dense);
    let memory = if tuning.fixed_memory_base != 0 {
        let want = tuning.fixed_memory_base;
        let mut memory = SharedMemory::new_with_address_hint(&engine, memory_ty.clone(), want)?;
        // The reservation starts with a guard region before the memory: ask
        // again that much lower.
        let got = memory.data().as_ptr() as usize;
        if got > want && got - want < 1 << 30 {
            drop(memory);
            memory = SharedMemory::new_with_address_hint(&engine, memory_ty, want - (got - want))?;
        }
        if memory.data().as_ptr() as usize != tuning.fixed_memory_base {
            wasmtime::bail!(
                "could not place the guest memory at {:#x} (got {:p}); run with GREENT_FIXED_MEMORY=false",
                tuning.fixed_memory_base,
                memory.data().as_ptr()
            );
        }
        memory
    } else {
        SharedMemory::new(&engine, memory_ty)?
    };
    engine.set_dense_memories(dense && !module.imports().any(|i| i.name() == "thread-spawn"));
    let guest_memory = GuestMemory(memory.clone());
    // This run's memory: runs of one `Program` share its executor.
    let guest_release: Option<crate::executor::GuestRelease> =
        (tuning.release_guest_stacks && matches!(backend, Backend::Mn(_))).then(|| {
            let (mem, page) = (guest_memory.clone(), crate::stack_cache::page_size());
            Box::new(move |lo, sp| match guest_stack::dead_pages(&mem, lo, sp, page) {
                Some((start, len)) => {
                    crate::stack_cache::release(start, len);
                    len
                }
                None => 0,
            }) as crate::executor::GuestRelease
        });

    let (hooks, main_state, entry, async_preemption, tick) = match embedding {
        Some(e) => (Some(e.hooks), Some(e.main), Some((e.entry, e.args)), e.async_preemption, e.tick),
        None => (None, None, None, false, Duration::ZERO),
    };
    let parallelism = i32::try_from(backend.workers()).unwrap_or(i32::MAX);
    let gc_heap = (tuning.shared_instance && module.needs_gc_heap())
        .then(|| wasmtime::SharedGcHeap::new(&engine, SHARED_GC_HEAP_SIZE))
        .transpose()?;
    let shared: &'static Shared = Box::leak(Box::new(Shared {
        engine: engine.clone(),
        memory: guest_memory.clone(),
        pre: OnceLock::new(),
        thread_exports: OnceLock::new(),
        sched_globals: OnceLock::new(),
        shared_start: OnceLock::new(),
        parker: Parker::new(tuning.parker_shards),
        waitqueues: Parker::new(tuning.parker_shards),
        waitqueue_parker: OnceLock::new(),
        gc_gate: gc_heap
            .as_ref()
            .filter(|_| tuning.collect_shared_gc_heap)
            .map(|_| Arc::new(GcGate::new(engine.clone(), &module))),
        gc_heap,
        next_tid: Padded(AtomicI32::new(1)),
        ending: OnceLock::new(),
        exit_notify: Notify::new(),
        stopped: AtomicBool::new(false),
        wake_gen: AtomicU64::new(0),
        stop_notify: Notify::new(),
        hooks,
        exported_globals: ExportedGlobals::new(&module),
        guest_release,
        async_preemption,
        tick,
        max_memory_size,
        main_done: AtomicBool::new(false),
        live_stores: Padded(AtomicU64::new(0)),
        trap: Mutex::new(None),
        trap_globals: Mutex::new(Vec::new()),
        wasi: wasi.build(guest_memory)?,
        tuning,
        backend,
        idle_instances: IdlePool::new(parallelism.max(1) as usize),
        parked: IdlePool::new(parallelism.max(1) as usize),
        pthread_offset: AtomicU32::new(0),
        #[cfg(feature = "typescript")]
        ts: crate::ts::Cache::default(),
        parallelism,
        stats: Stats::default(),
    }));

    if let (Some(heap), Some(gate)) = (&shared.gc_heap, &shared.gc_gate) {
        gate.set_helpers(&heap);
        heap.set_stop_the_world(gate.clone());
        // Without the `tokio-executor` feature, Mn is the only backend.
        #[allow(irrefutable_let_patterns)]
        if let Backend::Mn(executor) = &shared.backend {
            gate.set_executor(executor.clone());
        }
    }
    let (main_tx, main_rx) = match &shared.hooks {
        Some(_) => {
            let (tx, rx) = tokio::sync::oneshot::channel();
            (Some(tx), Some(rx))
        }
        None => (None, None),
    };
    let mut store = new_store(shared, 0, main_state, Role::Main(main_tx));
    let mut linker = Linker::new(&engine);
    add_wasi(&mut linker)?;
    add_atomics(&mut linker)?;
    #[cfg(feature = "typescript")]
    add_strip_types(&mut linker)?;
    add_ayu(&mut linker)?;
    #[cfg(feature = "night")]
    crate::night::add_to_linker(&mut linker)?;
    // With GREENT_SHARED_STRUCTS the rewrite calls src/shared_struct.wat's
    // functions instead of these.
    for import in module.imports() {
        if import.module() == IMPORT_MODULE
            && import.name().starts_with(SHARED_STRUCT_PREFIX)
            && let wasmtime::ExternType::Func(ty) = import.ty()
        {
            let name = import.name().to_string();
            linker.func_new(IMPORT_MODULE, import.name(), ty, move |_, _, results| {
                // Without the added code (GREENT_SHARED_STRUCTS off).
                if name == "ss_available" {
                    results[0] = wasmtime::Val::I32(0);
                    return Ok(());
                }
                wasmtime::bail!("`{IMPORT_MODULE}.{name}` needs GREENT_SHARED_STRUCTS=true")
            })?;
        }
    }
    // `() -> i32`: how many green threads can run at once (the workers), for
    // guests that size thread pools (navigator.hardwareConcurrency); WASI
    // has no way to ask.
    linker.func_wrap(IMPORT_MODULE, "available_parallelism", |c: Caller<'_, Host>| c.data().shared.parallelism)?;
    // `() -> i32`: `RunHandle::wake_all` from the guest.
    linker.func_wrap(IMPORT_MODULE, "wake_all", |c: Caller<'_, Host>| c.data().shared.wake_all() as i32)?;
    // SharedMemory is not tied to a store, so defining it once serves every thread's store.
    linker.define(&store, &memory_module, &memory_name, memory)?;
    if let Some(hooks) = &shared.hooks {
        linker.allow_shadowing(true);
        hooks.link(&mut linker)?;
        linker.allow_shadowing(false);
    }
    let pre = linker.instantiate_pre(&module)?;
    let _ = shared.pre.set(pre.clone());
    if let Some(hooks) = &shared.hooks {
        hooks.started(RunHandle { shared });
    }

    let main_shared = shared;
    shared.spawn_thread_task(async move {
        let main_store = Arc::new(MainStore(parking_lot::Mutex::new(None)));
        let mut results = Vec::new();
        let result = async {
            let instance = pre.instantiate_async(&mut store).await?;
            instantiated_in_store(main_shared, &mut store, instance)?;
            // Without `wasi_thread_start` the module cannot spawn threads.
            if main_shared.tuning.shared_instance
                && let Some(start) = instance.get_func(&mut store, "wasi_thread_start")
            {
                match instance.thread_template(&mut store) {
                    Ok(template) => {
                        let func = start.to_raw(&mut store);
                        let thread_loop = instance.get_func(&mut store, THREAD_LOOP_EXPORT).map(|f| f.to_raw(&mut store));
                        let main = Arc::downgrade(&main_store);
                        let _ = main_shared.shared_start.set(SharedStart { func, thread_loop, template, main });
                    }
                    Err(why) if instance.module(&store).has_shared_state() => {
                        return Err(why.context("the module's shared globals and tables need one instance for every thread"));
                    }
                    Err(why) => eprintln!("greent: not sharing the instance between threads: {why}"),
                }
            }
            if main_shared.tuning.handoff {
                crate::executor::set_green(Some(store.handoff_target()));
            }
            let r = match &entry {
                Some((name, args)) => call_entry(&mut store, instance, name, args).await.map(|r| results = r),
                None => {
                    // Ayu's modules export `main` rather than WASI's `_start`.
                    let entry = if instance.get_func(&mut store, "_start").is_some() { "_start" } else { "main" };
                    match instance.get_typed_func::<(), ()>(&mut store, entry) {
                        Ok(start) => start.call_async(&mut store, ()).await,
                        Err(e) => Err(e),
                    }
                }
            };
            crate::executor::set_green(None);
            if r.is_err() && main_shared.hooks.is_some() {
                main_shared.set_trap_globals(exported_globals(&mut store, instance));
            }
            r
        }
        .await;
        let host = store.data_mut();
        main_shared.stats.merge(&host.local);
        let state = host.thread.take();
        let tx = match std::mem::replace(&mut host.role, Role::Ended) {
            Role::Main(tx) => tx,
            _ => None,
        };
        if let Err(e) = result {
            main_shared.thread_failed(e);
        }
        // returning from the entry ends the run even if other threads still run
        main_shared.end(Ending::Returned);
        main_shared.main_done.store(true, Ordering::Release);
        if let Some(tx) = tx {
            let _ = tx.send((results, state));
        }
        // Threads may still run this store's instance; the last of them drops it.
        *main_store.0.lock() = Some(store);
    });
    Ok((shared, main_rx))
}
