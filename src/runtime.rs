//! M:N runtime: every wasi-threads thread is its own Store + Instance running as
//! one tokio task; all instances import the same SharedMemory.
//! `__stack_pointer` / `__tls_base` are per-instance globals that wasi-libc's
//! `wasi_thread_start` points at the stack and TLS block `pthread_create` allocated.

use std::collections::HashMap;
use std::future::Future;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tokio::sync::Notify;
use wasmtime::{AsContextMut, Caller, Engine, ExternType, InstancePre, Linker, Module, SharedMemory, Store, UpdateDeadline};

use crate::executor::Executor;
use crate::guest_memory::GuestMemory;
use crate::parker::{Parker, WaiterHandle};
use crate::rewrite::{IMPORT_MODULE, NOTIFY, WAIT32, WAIT64};
use crate::sched::yield_global;

const WASI: &str = "wasi_snapshot_preview1";
const ERRNO_SUCCESS: i32 = 0;
const ERRNO_BADF: i32 = 8;
const ERRNO_INVAL: i32 = 28;
const ERRNO_SPIPE: i32 = 70;
/// `filetype::character_device`; with no seek/tell rights wasi-libc treats it as a tty.
const FILETYPE_CHARACTER_DEVICE: u8 = 2;
const RIGHTS_FD_READ: u64 = 1 << 1;
const RIGHTS_FD_WRITE: u64 = 1 << 6;
const FDSTAT_SIZE: usize = 24;
const FD_STDIN: i32 = 0;
const CLOCK_REALTIME: i32 = 0;
const CLOCK_MONOTONIC: i32 = 1;
const FD_STDOUT: i32 = 1;
const FD_STDERR: i32 = 2;
/// wasi-threads: thread ids are positive and fit in 29 bits; negative means failure.
const MAX_TID: i32 = 0x1FFF_FFFF;
const SPAWN_FAILED: i32 = -1;
const IOVEC_SIZE: u32 = 8;

/// Which executor runs the green threads.
pub enum Backend {
    Tokio(tokio::runtime::Handle),
    Mn(Arc<Executor>),
}

impl Backend {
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
}

/// Upper bound on idle instances kept for reuse (each holds a fiber stack).
const MAX_IDLE_INSTANCES: usize = 16 * 1024;

struct ThreadInstance {
    store: Store<Host>,
    start: wasmtime::TypedFunc<(i32, i32), ()>,
}

#[derive(Default)]
pub struct Stats {
    pub threads_spawned: AtomicU64,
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
    parker: Parker,
    next_tid: AtomicI32,
    started: Instant,
    /// First exit status wins; any thread trapping or calling proc_exit ends the process.
    exit: OnceLock<i32>,
    exit_notify: Notify,
    /// NUL-terminated argv strings, argv[0] first.
    args: Vec<Vec<u8>>,
    tuning: Tuning,
    backend: Backend,
    idle_instances: parking_lot::Mutex<Vec<ThreadInstance>>,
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

impl Stats {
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
    let mut store = Store::new(&shared.engine, Host { shared, local: LocalStats::default(), waiter: WaiterHandle::new() });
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
            Some(t) => t,
            None => match new_thread_instance(shared).await {
                Ok(t) => t,
                Err(e) => return shared.set_exit(Err(e)),
            },
        };
        thread.store.set_epoch_deadline(1);
        if shared.tuning.handoff {
            crate::executor::set_green(Some(thread.store.handoff_target()));
        }
        let result = thread.start.call_async(&mut thread.store, (tid, start_arg)).await;
        crate::executor::set_green(None);
        let local = std::mem::take(&mut thread.store.data_mut().local);
        shared.stats.merge(&local);
        let finished = result.is_ok();
        shared.set_exit(result);
        if finished && shared.tuning.reuse_instances {
            let mut idle = shared.idle_instances.lock();
            if idle.len() < MAX_IDLE_INSTANCES {
                idle.push(thread);
            }
        }
    });
    tid
}

async fn new_thread_instance(shared: &'static Shared) -> wasmtime::Result<ThreadInstance> {
    let mut store = new_store(shared);
    let pre = shared.pre.get().expect("InstancePre is set before any guest runs");
    let instance = pre.instantiate_async(&mut store).await?;
    let start = instance.get_typed_func::<(i32, i32), ()>(&mut store, "wasi_thread_start")?;
    Ok(ThreadInstance { store, start })
}

fn timeout_from_ns(ns: i64) -> Option<Duration> {
    u64::try_from(ns).ok().map(Duration::from_nanos)
}

fn effective_addr(addr: i32, offset: i32) -> u64 {
    u64::from(addr as u32) + u64::from(offset as u32)
}

fn add_atomics(linker: &mut Linker<Host>) -> wasmtime::Result<()> {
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

fn wait_on(
    caller: &mut Caller<'_, Host>,
    addr: u64,
    still_expected: impl FnOnce() -> bool + Send,
    timeout_ns: i64,
) -> wasmtime::Result<i32> {
    let shared = caller.data().shared;
    let waiter = caller.data().waiter.get();
    let r = {
        let mut wait = std::pin::pin!(shared.parker.wait(waiter, addr, still_expected, timeout_from_ns(timeout_ns)));
        if shared.tuning.handoff {
            // SAFETY: `pick_handoff` only returns parked green threads that this
            // worker owns until the current poll returns, with a Context that
            // stays valid while they run.
            unsafe { caller.block_on_poll_handoff(|cx| wait.as_mut().poll(cx), crate::executor::pick_handoff)? }
        } else {
            caller.block_on_poll(|cx| wait.as_mut().poll(cx))?
        }
    };
    record_wait(caller.data_mut(), addr, r);
    resumed(caller);
    Ok(r)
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
    linker.func_wrap(WASI, "environ_sizes_get", |caller: Caller<'_, Host>, count: i32, size: i32| {
        let mem = &caller.data().shared.memory;
        mem.write_u32(count as u32, 0)?;
        mem.write_u32(size as u32, 0)?;
        wasmtime::Result::Ok(ERRNO_SUCCESS)
    })?;
    linker.func_wrap(WASI, "args_sizes_get", |caller: Caller<'_, Host>, argc: i32, buf_size: i32| {
        let shared = &caller.data().shared;
        shared.memory.write_u32(argc as u32, shared.args.len() as u32)?;
        shared.memory.write_u32(buf_size as u32, shared.args.iter().map(Vec::len).sum::<usize>() as u32)?;
        wasmtime::Result::Ok(ERRNO_SUCCESS)
    })?;
    linker.func_wrap(WASI, "args_get", |caller: Caller<'_, Host>, argv: i32, buf: i32| {
        let shared = &caller.data().shared;
        let mut at = buf as u32;
        for (i, arg) in shared.args.iter().enumerate() {
            shared.memory.write_u32(argv as u32 + i as u32 * 4, at)?;
            shared.memory.write(at, arg)?;
            at += arg.len() as u32;
        }
        wasmtime::Result::Ok(ERRNO_SUCCESS)
    })?;
    linker.func_wrap(WASI, "environ_get", |_: Caller<'_, Host>, _environ: i32, _buf: i32| ERRNO_SUCCESS)?;
    linker.func_wrap(
        WASI,
        "clock_time_get",
        |caller: Caller<'_, Host>, id: i32, _precision: i64, out: i32| -> wasmtime::Result<i32> {
            let shared = &caller.data().shared;
            let ns = match id {
                CLOCK_REALTIME => SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos(),
                CLOCK_MONOTONIC => shared.started.elapsed().as_nanos(),
                _ => return Ok(ERRNO_INVAL),
            };
            shared.memory.write_u64(out as u32, ns as u64)?;
            Ok(ERRNO_SUCCESS)
        },
    )?;
    linker.func_wrap(
        WASI,
        "fd_write",
        |caller: Caller<'_, Host>, fd: i32, iovs: i32, iovs_len: i32, nwritten: i32| -> wasmtime::Result<i32> {
            let mem = &caller.data().shared.memory;
            let mut buf = Vec::new();
            for i in 0..iovs_len as u32 {
                let iov = iovs as u32 + i * IOVEC_SIZE;
                buf.extend(mem.read(mem.read_u32(iov)?, mem.read_u32(iov + 4)?)?);
            }
            match fd {
                FD_STDOUT => std::io::stdout().lock().write_all(&buf)?,
                FD_STDERR => std::io::stderr().lock().write_all(&buf)?,
                _ => return Ok(ERRNO_BADF),
            }
            mem.write_u32(nwritten as u32, buf.len() as u32)?;
            Ok(ERRNO_SUCCESS)
        },
    )?;
    // Only stdio exists: enough for C stdio (printf) on top of fd_write.
    linker.func_wrap(WASI, "fd_close", |_: Caller<'_, Host>, fd: i32| {
        if (FD_STDIN..=FD_STDERR).contains(&fd) { ERRNO_SUCCESS } else { ERRNO_BADF }
    })?;
    linker.func_wrap(WASI, "fd_seek", |_: Caller<'_, Host>, fd: i32, _offset: i64, _whence: i32, _out: i32| {
        if (FD_STDIN..=FD_STDERR).contains(&fd) { ERRNO_SPIPE } else { ERRNO_BADF }
    })?;
    linker.func_wrap(WASI, "fd_fdstat_get", |caller: Caller<'_, Host>, fd: i32, out: i32| -> wasmtime::Result<i32> {
        if !(FD_STDIN..=FD_STDERR).contains(&fd) {
            return Ok(ERRNO_BADF);
        }
        // fdstat: u8 filetype, u16 flags @2, u64 rights_base @8, u64 rights_inheriting @16
        let mut buf = [0u8; FDSTAT_SIZE];
        buf[0] = FILETYPE_CHARACTER_DEVICE;
        buf[8..16].copy_from_slice(&(RIGHTS_FD_READ | RIGHTS_FD_WRITE).to_le_bytes());
        caller.data().shared.memory.write(out as u32, &buf)?;
        Ok(ERRNO_SUCCESS)
    })?;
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
pub async fn run(engine: Engine, module: Module, args: Vec<String>, tuning: Tuning, backend: Backend) -> wasmtime::Result<(i32, &'static Shared)> {
    let memory_ty = module
        .imports()
        .find_map(|i| match i.ty() {
            ExternType::Memory(m) if i.module() == "env" && i.name() == "memory" => Some(m),
            _ => None,
        })
        .ok_or_else(|| wasmtime::Error::msg("guest must import env.memory (build for wasm32-wasip1-threads)"))?;
    let memory = SharedMemory::new(&engine, memory_ty)?;

    let shared: &'static Shared = Box::leak(Box::new(Shared {
        engine: engine.clone(),
        memory: GuestMemory(memory.clone()),
        pre: OnceLock::new(),
        parker: Parker::new(tuning.parker_shards),
        next_tid: AtomicI32::new(1),
        started: Instant::now(),
        exit: OnceLock::new(),
        exit_notify: Notify::new(),
        args: args.into_iter().map(|a| [a.into_bytes(), vec![0]].concat()).collect(),
        tuning,
        backend,
        idle_instances: parking_lot::Mutex::new(Vec::new()),
        stats: Stats::default(),
    }));

    let mut store = new_store(&shared);
    let mut linker = Linker::new(&engine);
    add_wasi(&mut linker)?;
    add_atomics(&mut linker)?;
    // SharedMemory is not tied to a store, so defining it once serves every thread's store.
    linker.define(&store, "env", "memory", memory)?;
    let pre = linker.instantiate_pre(&module)?;
    let _ = shared.pre.set(pre.clone());

    let main_shared = shared;
    shared.backend.spawn(async move {
        let result = async {
            let instance = pre.instantiate_async(&mut store).await?;
            let start = instance.get_typed_func::<(), ()>(&mut store, "_start")?;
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
    });

    shared.exit_notify.notified().await;
    let code = *shared.exit.get().expect("exit is set before notify");
    Ok((code, shared))
}
