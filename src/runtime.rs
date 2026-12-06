//! M:N runtime: every wasi-threads thread is its own Store + Instance running as
//! one tokio task; all instances import the same SharedMemory.
//! `__stack_pointer` / `__tls_base` are per-instance globals that wasi-libc's
//! `wasi_thread_start` points at the stack and TLS block `pthread_create` allocated.

use std::collections::HashMap;
use std::future::Future;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use tokio::sync::Notify;
use wasmtime::{AsContextMut, Caller, Engine, ExternType, InstancePre, Linker, Module, SharedMemory, Store, UpdateDeadline};

use greent_wasi::{BoxFuture, GuestMemory, WasiCtx, WasiCtxBuilder, WasiView};

use crate::executor::Executor;
use crate::parker::{Parker, WaiterHandle};
use crate::guest_stack;
use crate::rewrite::{IMPORT_MODULE, NOTIFY, PREFETCH, STACK_POINTER_EXPORT, WAIT32, WAIT64};
use crate::sched::yield_global;

const WASI: &str = "wasi_snapshot_preview1";
const ERRNO_SUCCESS: i32 = 0;
/// wasi-threads: thread ids are positive and fit in 29 bits; negative means failure.
const MAX_TID: i32 = 0x1FFF_FFFF;
const SPAWN_FAILED: i32 = -1;

/// Which executor runs the green threads.
pub enum Backend {
    Tokio(tokio::runtime::Handle),
    Mn(Arc<Executor>),
}

impl Backend {
    /// How many OS threads run the green threads.
    fn workers(&self) -> usize {
        match self {
            Backend::Tokio(h) => h.metrics().num_workers(),
            Backend::Mn(e) => e.workers(),
        }
    }

    fn spawn(&self, fut: impl std::future::Future<Output = ()> + Send + 'static) {
        match self {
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
}

/// Where `GREENT_FIXED_MEMORY` places the guest memory: 32 TiB, inside the
/// 47-bit user address space of macOS and Linux and far from where they put
/// other mappings. `movz x, #0x2000, lsl #32` builds it in one instruction.
pub const FIXED_MEMORY_BASE: usize = 0x2000_0000_0000;

/// Upper bound on idle instances kept for reuse (each holds a fiber stack).
const MAX_IDLE_INSTANCES: usize = 16 * 1024;

struct ThreadInstance {
    store: Store<Host>,
    start: wasmtime::TypedFunc<(i32, i32), ()>,
    /// Where the instance's guest `__stack_pointer` is stored.
    stack_pointer: Option<GlobalPtr>,
    /// With `shared_instance`, keeps the main store, whose instance `start`
    /// belongs to, alive. Declared after `store`, so it is dropped after it.
    _main: Option<Arc<MainStore>>,
}

/// The main thread's store once its `_start` returned, dropped when the last
/// thread store that runs its instance is.
struct MainStore(parking_lot::Mutex<Option<Store<Host>>>);

/// The main instance's `wasi_thread_start`, callable from any thread's store
/// once it has adopted the module.
struct SharedStart {
    func: *mut std::ffi::c_void,
    /// The main instance's tables right after instantiation, for modules that
    /// keep tables per thread.
    template: wasmtime::ThreadTemplate,
    /// Only weak: `Shared` lives until the process exits. Every spawn comes
    /// from a running thread, which keeps the main store alive.
    main: std::sync::Weak<MainStore>,
}

// SAFETY: `func` is only used while `main` can be upgraded, which keeps the
// store that owns it alive.
unsafe impl Send for SharedStart {}
unsafe impl Sync for SharedStart {}

/// The address of a guest global's value, kept with the instance that owns it.
#[derive(Clone, Copy)]
struct GlobalPtr(*const i32);

// SAFETY: only read by the compactor while the owning thread cannot run.
unsafe impl Send for GlobalPtr {}

#[derive(Default)]
pub struct Stats {
    pub threads_spawned: AtomicU64,
    /// Spawned threads that have finished and merged their counters (or
    /// failed to start); the main thread may return before the last ones do.
    pub threads_done: AtomicU64,
    pub preemptions: AtomicU64,
    pub parks: AtomicU64,
    pub wait_not_equal: AtomicU64,
    pub notifies_woken: AtomicU64,
    pub notify_calls: AtomicU64,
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

pub struct Shared {
    engine: Engine,
    memory: GuestMemory,
    pre: OnceLock<InstancePre<Host>>,
    /// With `shared_instance`: the main instance's `wasi_thread_start`.
    shared_start: OnceLock<SharedStart>,
    parker: Parker,
    next_tid: AtomicI32,
    /// First exit status wins; any thread trapping or calling proc_exit ends the process.
    exit: OnceLock<i32>,
    exit_notify: Notify,
    wasi: WasiCtx,
    tuning: Tuning,
    backend: Backend,
    idle_instances: parking_lot::Mutex<Vec<ThreadInstance>>,
    /// Where `struct pthread` sits in a thread's TLS block, once found; every
    /// thread has it at the same offset.
    pthread_offset: AtomicU32,
    /// `greent.strip_types` results (TypeScript).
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

impl WasiView for Host {
    fn wasi(&self) -> &'static WasiCtx {
        &self.shared.wasi
    }

    fn block_on<F: Future + Send>(caller: &mut Caller<'_, Self>, fut: F) -> wasmtime::Result<F::Output> {
        let mut fut = std::pin::pin!(fut);
        let r = suspend(caller, |cx| fut.as_mut().poll(cx))?;
        resumed(caller);
        Ok(r)
    }

    fn sleep_until(&self, deadline: Instant) -> BoxFuture {
        Box::pin(crate::timer::sleep_until(deadline))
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
        self.notify_calls.fetch_add(l.notify_calls, Ordering::Relaxed);
        if !l.addrs.is_empty() {
            let mut all = self.addrs.lock().unwrap();
            for (addr, c) in &l.addrs {
                let e = all.entry(*addr).or_default();
                e.waits += c.waits;
                e.notifies += c.notifies;
            }
        }
        self.preemptions.fetch_add(l.preemptions, Ordering::Relaxed);
        self.parks.fetch_add(l.parks, Ordering::Relaxed);
        self.wait_not_equal.fetch_add(l.wait_not_equal, Ordering::Relaxed);
        self.notifies_woken.fetch_add(l.notifies_woken, Ordering::Relaxed);
    }
}

impl Shared {
    fn set_exit(&self, result: wasmtime::Result<()>) {
        let code = match result {
            Ok(()) => return,
            Err(e) => match e.downcast_ref::<ProcExit>() {
                Some(ProcExit(code)) => *code,
                None => {
                    eprintln!("greent: guest thread trapped: {e:?}");
                    1
                }
            },
        };
        if self.exit.set(code).is_ok() {
            self.exit_notify.notify_one();
        }
    }
}

fn new_store(shared: &'static Shared) -> Store<Host> {
    let host = Host { shared, local: LocalStats::default(), waiter: WaiterHandle::new() };
    let mut store = Store::new(&shared.engine, host);
    store.set_epoch_deadline(1);
    store.epoch_deadline_callback(|mut s| {
        s.data_mut().local.preemptions += 1;
        Ok(UpdateDeadline::YieldCustom(1, Box::pin(yield_global())))
    });
    store
}

fn spawn_thread(shared: &'static Shared, start_arg: i32) -> i32 {
    let tid = shared.next_tid.fetch_add(1, Ordering::Relaxed);
    if tid > MAX_TID {
        return SPAWN_FAILED;
    }
    shared.stats.threads_spawned.fetch_add(1, Ordering::Relaxed);
    shared.backend.spawn(async move {
        let reused = if shared.tuning.reuse_instances { shared.idle_instances.lock().pop() } else { None };
        let mut thread = match reused {
            Some(mut t) => {
                // A shared instance's per-thread state starts over; a reused
                // instance of its own needs nothing (see `reusable_instances`).
                if let Err(e) = reset_thread_state(shared, &mut t) {
                    shared.stats.threads_done.fetch_add(1, Ordering::Release);
                    return shared.set_exit(Err(e));
                }
                t
            }
            // Boxed: the instantiation future is large, and inline it would stay in
            // every parked thread's task for the thread's whole life.
            None => match Box::pin(new_thread_instance(shared)).await {
                Ok(t) => t,
                Err(e) => {
                    shared.stats.threads_done.fetch_add(1, Ordering::Release);
                    return shared.set_exit(Err(e));
                }
            },
        };
        thread.store.set_epoch_deadline(1);
        if shared.tuning.release_guest_stacks
            && let Some(sp) = thread.stack_pointer
            && let Some(r) = find_guest_stack(shared, start_arg as u32)
        {
            crate::executor::set_guest_stack(r.lo, r.top, sp.0);
        }
        if shared.tuning.handoff {
            crate::executor::set_green(Some(thread.store.handoff_target()));
        }
        let result = thread.start.call_async(&mut thread.store, (tid, start_arg)).await;
        crate::executor::set_green(None);
        let local = std::mem::take(&mut thread.store.data_mut().local);
        shared.stats.merge(&local);
        shared.stats.threads_done.fetch_add(1, Ordering::Release);
        let finished = result.is_ok();
        shared.set_exit(result);
        if finished && shared.tuning.reuse_instances {
            let mut idle = shared.idle_instances.lock();
            // Checked under the lock that `run` clears the pool under, so no
            // instance (and the main store it may keep) outlives the run.
            if idle.len() < MAX_IDLE_INSTANCES && shared.exit.get().is_none() {
                idle.push(thread);
            }
        }
    });
    tid
}

/// Puts a reused thread store's globals and tables back to a new thread's.
fn reset_thread_state(shared: &'static Shared, thread: &mut ThreadInstance) -> wasmtime::Result<()> {
    let Some(start) = shared.shared_start.get() else { return Ok(()) };
    let module = shared.pre.get().expect("InstancePre is set before any guest runs").module();
    thread.store.reset_shared_module(module, Some(&start.template))?;
    thread.stack_pointer = module
        .thread_global_slot(STACK_POINTER_EXPORT)
        .map(|slot| GlobalPtr(thread.store.thread_global_ptr(slot).as_ptr().cast_const().cast()));
    Ok(())
}

async fn new_thread_instance(shared: &'static Shared) -> wasmtime::Result<ThreadInstance> {
    let mut store = new_store(shared);
    let pre = shared.pre.get().expect("InstancePre is set before any guest runs");
    if let Some(start) = shared.shared_start.get() {
        let main = start.main.upgrade().ok_or_else(|| wasmtime::Error::msg("the main store is gone"))?;
        let module = pre.module();
        store.adopt_shared_module(module, Some(&start.template))?;
        // SAFETY: the funcref is the main instance's, whose store `main`
        // keeps alive, and this store adopted its module.
        let start = unsafe { wasmtime::Func::from_raw(&mut store, start.func) }
            .expect("wasi_thread_start is not null")
            .typed::<(i32, i32), ()>(&store)?;
        let stack_pointer = module
            .thread_global_slot(STACK_POINTER_EXPORT)
            .map(|slot| GlobalPtr(store.thread_global_ptr(slot).as_ptr().cast_const().cast()));
        return Ok(ThreadInstance { store, start, stack_pointer, _main: Some(main) });
    }
    let instance = pre.instantiate_async(&mut store).await?;
    let start = instance.get_typed_func::<(i32, i32), ()>(&mut store, "wasi_thread_start")?;
    let stack_pointer = instance
        .get_global(&mut store, STACK_POINTER_EXPORT)
        .filter(|g| matches!(g.ty(&store).content(), wasmtime::ValType::I32))
        .map(|g| GlobalPtr(g.as_ptr(&store).cast()));
    Ok(ThreadInstance { store, start, stack_pointer, _main: None })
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
    // Sync host functions that suspend through the patched `Caller::block_on_poll`:
    // no boxed futures and none of the async host-function wrapping per wait.
    linker.func_wrap(
        IMPORT_MODULE,
        WAIT32,
        |mut caller: Caller<'_, Host>, addr: i32, expected: i32, timeout: i64, offset: i32| {
            let addr = effective_addr(addr, offset);
            let cell = caller.data().shared.memory.atomic_u32(addr)?;
            wait_on(&mut caller, addr, move || cell.load(Ordering::SeqCst) == expected as u32, timeout)
        },
    )?;
    linker.func_wrap(
        IMPORT_MODULE,
        WAIT64,
        |mut caller: Caller<'_, Host>, addr: i32, expected: i64, timeout: i64, offset: i32| {
            let addr = effective_addr(addr, offset);
            let cell = caller.data().shared.memory.atomic_u64(addr)?;
            wait_on(&mut caller, addr, move || cell.load(Ordering::SeqCst) == expected as u64, timeout)
        },
    )?;
    linker.func_wrap(
        IMPORT_MODULE,
        NOTIFY,
        |mut caller: Caller<'_, Host>, addr: i32, count: i32, offset: i32| -> wasmtime::Result<i32> {
            let shared = &caller.data().shared;
            let addr = effective_addr(addr, offset);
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
        },
    )?;
    Ok(())
}

/// `greent.strip_types(name, name_len, src, src_len, out, cap) -> i32`: writes
/// the JavaScript for the TypeScript at `src` to `out` and returns its length,
/// or on an error writes the messages and returns minus their length. Writes
/// nothing when the result is longer than `cap`, so the guest can call again
/// with a larger buffer.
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
    let mut wait = std::pin::pin!(shared.parker.wait(waiter, addr, still_expected, timeout_from_ns(timeout_ns)));
    let r = suspend(caller, |cx| wait.as_mut().poll(cx))?;
    record_wait(caller.data_mut(), addr, r);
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
    if caller.data().shared.tuning.handoff {
        // SAFETY: `pick_handoff` only returns parked green threads that this
        // worker owns until the current poll returns, with a Context that
        // stays valid while they run.
        unsafe { caller.block_on_poll_handoff(poll, crate::executor::pick_handoff) }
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
            resumed(&mut caller);
            ERRNO_SUCCESS
        })
    })?;
    linker.func_wrap("wasi", "thread-spawn", |caller: Caller<'_, Host>, start_arg: i32| {
        spawn_thread(&caller.data().shared, start_arg)
    })?;
    Ok(())
}

/// Runs `_start` and returns the process exit code once it returns or any thread exits the process.
pub async fn run(
    engine: Engine,
    module: Module,
    wasi: &WasiCtxBuilder,
    tuning: Tuning,
    backend: Backend,
) -> wasmtime::Result<(i32, &'static Shared)> {
    let memory_ty = module
        .imports()
        .find_map(|i| match i.ty() {
            ExternType::Memory(m) if i.module() == "env" && i.name() == "memory" => Some(m),
            _ => None,
        })
        .ok_or_else(|| wasmtime::Error::msg("guest must import env.memory (build for wasm32-wasip1-threads)"))?;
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
    let guest_memory = GuestMemory(memory.clone());
    if tuning.release_guest_stacks
        && let Backend::Mn(ex) = &backend
    {
        let (mem, page) = (guest_memory.clone(), crate::stack_cache::page_size());
        ex.set_guest_release(Box::new(move |lo, sp| match guest_stack::dead_pages(&mem, lo, sp, page) {
            Some((start, len)) => {
                crate::stack_cache::release(start, len);
                len
            }
            None => 0,
        }));
    }

    let parallelism = i32::try_from(backend.workers()).unwrap_or(i32::MAX);
    let shared: &'static Shared = Box::leak(Box::new(Shared {
        engine: engine.clone(),
        memory: guest_memory.clone(),
        pre: OnceLock::new(),
        shared_start: OnceLock::new(),
        parker: Parker::new(tuning.parker_shards),
        next_tid: AtomicI32::new(1),
        exit: OnceLock::new(),
        exit_notify: Notify::new(),
        wasi: wasi.build(guest_memory)?,
        tuning,
        backend,
        idle_instances: parking_lot::Mutex::new(Vec::new()),
        pthread_offset: AtomicU32::new(0),
        ts: crate::ts::Cache::default(),
        parallelism,
        stats: Stats::default(),
    }));

    let mut store = new_store(&shared);
    let mut linker = Linker::new(&engine);
    add_wasi(&mut linker)?;
    add_atomics(&mut linker)?;
    add_strip_types(&mut linker)?;
    add_ayu(&mut linker)?;
    // `() -> i32`: how many green threads can run at once (the workers), for
    // guests that size thread pools (navigator.hardwareConcurrency); WASI
    // has no way to ask.
    linker.func_wrap(IMPORT_MODULE, "available_parallelism", |c: Caller<'_, Host>| c.data().shared.parallelism)?;
    // SharedMemory is not tied to a store, so defining it once serves every thread's store.
    linker.define(&store, "env", "memory", memory)?;
    let pre = linker.instantiate_pre(&module)?;
    let _ = shared.pre.set(pre.clone());

    let main_shared = shared;
    shared.backend.spawn(async move {
        let main_store = Arc::new(MainStore(parking_lot::Mutex::new(None)));
        let result = async {
            let instance = pre.instantiate_async(&mut store).await?;
            // Without `wasi_thread_start` the module cannot spawn threads.
            if main_shared.tuning.shared_instance
                && let Some(start) = instance.get_func(&mut store, "wasi_thread_start")
            {
                match instance.thread_template(&mut store) {
                    Ok(template) => {
                        let func = start.to_raw(&mut store);
                        let main = Arc::downgrade(&main_store);
                        let _ = main_shared.shared_start.set(SharedStart { func, template, main });
                    }
                    Err(why) => eprintln!("greent: not sharing the instance between threads: {why}"),
                }
            }
            // Ayu's modules export `main` rather than WASI's `_start`.
            let entry = if instance.get_func(&mut store, "_start").is_some() { "_start" } else { "main" };
            let start = instance.get_typed_func::<(), ()>(&mut store, entry)?;
            if main_shared.tuning.handoff {
                crate::executor::set_green(Some(store.handoff_target()));
            }
            let r = start.call_async(&mut store, ()).await;
            crate::executor::set_green(None);
            r
        }
        .await;
        main_shared.stats.merge(&store.data().local);
        main_shared.set_exit(result);
        // returning from _start exits the process even if other threads still run
        let _ = main_shared.exit.set(0);
        main_shared.exit_notify.notify_one();
        // Threads may still run this store's instance; the last of them drops it.
        *main_store.0.lock() = Some(store);
    });

    shared.exit_notify.notified().await;
    let code = *shared.exit.get().expect("exit is set before notify");
    // The program is over: drop pooled instances, and with them the main
    // store once no thread still runs its instance.
    shared.idle_instances.lock().clear();
    Ok((code, shared))
}
