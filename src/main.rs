use greent_wasi::WasiCtxBuilder;
use greent_wasmtime::{rewrite, runtime};

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use wasmtime::{Config, Engine, Module};

const DEFAULT_TICK: Duration = Duration::from_millis(1);
/// How long `--stats` waits for threads still finishing when the program ends.
const STATS_WAIT: Duration = Duration::from_secs(1);
/// pingpong (200 threads, 16 workers): 256 shards still collide, 1024 and above are on par.
const DEFAULT_PARKER_SHARDS: usize = 1024;
const TOP_ADDRS: usize = 8;
const DEFAULT_EXECUTOR: &str = "mn";
/// How often parked green threads are checked for stack compaction; one parked
/// for two checks has its fiber stack copied out and the pages returned to the OS.
const DEFAULT_COMPACT_MS: u64 = 100;
/// tokio's default 61 checks timers/I/O (a kevent syscall plus clock reads) so often
/// that it cost ~50 ns per park at one worker. A poll here is well under 1 µs, so
/// 1024 polls still look at timers within tokio's 1 ms timer resolution.
const DEFAULT_EVENT_INTERVAL: u32 = 1024;
/// Set GREENT_DUMP_ADDRS=<path> to write every traced address (one hex per line).
const DUMP_ADDRS_ENV: &str = "GREENT_DUMP_ADDRS";
const LISTEN_BACKLOG: i32 = 4096;
const USAGE: &str = "usage: greent [OPTIONS] <guest.wasm|guest.wat> [guest args...]";
const HELP: &str = "\
Runs a WebAssembly program with WASI preview 1, scheduling its threads
(wasi-threads) as M:N green threads.

usage: greent [OPTIONS] <guest.wasm|guest.wat> [guest args...]

Options:
  --dir HOST[::GUEST]   Give the guest the host directory HOST, named GUEST
                        (default: the same as HOST). Repeatable.
  --env KEY=VALUE       Set an environment variable for the guest. Repeatable.
  --tcplisten ADDR      Listen on ADDR (for example 127.0.0.1:8080) and give
                        the guest the socket. Sockets get the fds after the
                        directories (fd 3 if there are none). Repeatable.
  --file-io-pool        Run file reads, writes and syncs on a pool of OS
                        threads, so a slow disk or network file system
                        stalls only the calling green thread (each call
                        costs a few microseconds more)
  --workers N           OS threads that run the green threads
                        (default: the number of CPUs)
  --tick-us N           Preemption tick in microseconds (default: 1000, or GREENT_TICK_US)
  --stats               Print scheduler statistics to stderr on exit
  --metrics             Print tokio scheduler metrics (GREENT_EXECUTOR=tokio)
  -h, --help            Print this help
  -V, --version         Print the version
  --                    End of options; the next argument is the guest

Options can also be written as --name=value. Everything after the guest
path is passed to the guest. Environment variables named GREENT_* switch
individual scheduler mechanisms for experiments (see the README).";

struct Args {
    workers: usize,
    tick: Duration,
    stats: bool,
    metrics: bool,
    path: String,
    wasi: WasiCtxBuilder,
}

fn usage_error(msg: impl std::fmt::Display) -> wasmtime::Error {
    wasmtime::Error::msg(format!("{msg}\n{USAGE}\nRun `greent --help` for the options."))
}

fn parse_number<T: std::str::FromStr>(name: &str, v: &str) -> wasmtime::Result<T> {
    v.parse().map_err(|_| usage_error(format!("{name} takes a number, got `{v}`")))
}

/// `None` when --help or --version was handled.
fn parse_args() -> wasmtime::Result<Option<Args>> {
    let mut workers = std::thread::available_parallelism()?.get();
    // The environment variable lets a test battery run with a finer tick.
    let mut tick = Duration::from_micros(env_flag("GREENT_TICK_US", DEFAULT_TICK.as_micros() as u64)?);
    let mut stats = false;
    let mut metrics = false;
    let mut wasi = WasiCtxBuilder::new();
    let mut it = std::env::args().skip(1);
    let path = loop {
        let Some(a) = it.next() else { return Err(usage_error("missing the guest program")) };
        if !a.starts_with('-') {
            break a;
        }
        let (name, inline) = match a.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n.to_string(), Some(v.to_string())),
            _ => (a.clone(), None),
        };
        let mut value = || -> wasmtime::Result<String> {
            inline.clone().or_else(|| it.next()).ok_or_else(|| usage_error(format!("{name} needs a value")))
        };
        match name.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("greent {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            "--" => break it.next().ok_or_else(|| usage_error("missing the guest program"))?,
            // Same syntax as the wasmtime CLI.
            "--dir" => {
                let v = value()?;
                let (host, guest) = v.split_once("::").unwrap_or((&v, &v));
                wasi.preopen_dir(host, guest);
            }
            "--env" => {
                let v = value()?;
                let (k, val) = v.split_once('=').ok_or_else(|| usage_error("--env takes KEY=VALUE"))?;
                wasi.env(k, val);
            }
            "--tcplisten" => {
                let v = value()?;
                let l = std::net::TcpListener::bind(&v).map_err(|e| wasmtime::Error::msg(format!("--tcplisten {v}: {e}")))?;
                // std listens with a backlog of 128; a burst of connections beyond that
                // gets its SYNs dropped and retried after a second or more. Calling
                // listen again only raises the backlog (the kernel caps it at somaxconn).
                // SAFETY: plain syscall on a socket we own.
                unsafe { libc::listen(std::os::fd::AsRawFd::as_raw_fd(&l), LISTEN_BACKLOG) };
                wasi.preopen_tcp_listener(l);
            }
            "--workers" => {
                workers = parse_number("--workers", &value()?)?;
                if workers == 0 {
                    return Err(usage_error("--workers must be at least 1"));
                }
            }
            "--tick-us" => tick = Duration::from_micros(parse_number("--tick-us", &value()?)?),
            "--file-io-pool" => {
                wasi.file_io_pool(true);
            }
            "--stats" => stats = true,
            "--metrics" => metrics = true,
            _ => return Err(usage_error(format!("unknown option `{a}`"))),
        }
    };
    wasi.args([path.clone()]).args(it);
    Ok(Some(Args { workers, tick, stats, metrics, path, wasi }))
}

/// Direct fiber-to-fiber switching is implemented for aarch64 and x86_64 unix
/// (see patches/wasmtime-fiber-main-handoff.patch).
const HANDOFF_SUPPORTED: bool = cfg!(all(unix, any(target_arch = "aarch64", target_arch = "x86_64")));
/// Spawned threads run the main thread's instance (docs/09). It needs the
/// store context in the pinned register, which patched Wasmtime implements on
/// aarch64 and x86_64.
const SHARED_INSTANCE_SUPPORTED: bool = cfg!(any(target_arch = "aarch64", target_arch = "x86_64"));

fn handoff_flag() -> wasmtime::Result<bool> {
    let on = env_flag("GREENT_HANDOFF", HANDOFF_SUPPORTED)?;
    if on && !HANDOFF_SUPPORTED {
        wasmtime::bail!("GREENT_HANDOFF=true needs aarch64 or x86_64 unix");
    }
    Ok(on)
}

fn env_flag<T: std::str::FromStr>(name: &str, default: T) -> wasmtime::Result<T>
where
    T::Err: std::error::Error + Send + Sync + 'static,
{
    match std::env::var(name) {
        Ok(v) => Ok(v.parse()?),
        Err(_) => Ok(default),
    }
}

/// Sums tokio's per-worker counters; read before shutdown so they cover the guest run only.
#[cfg(tokio_unstable)]
fn print_scheduler_metrics(m: &tokio::runtime::RuntimeMetrics, elapsed: Duration) {
    let sum = |f: &dyn Fn(usize) -> u64| (0..m.num_workers()).map(f).sum::<u64>();
    let busy: Duration = (0..m.num_workers()).map(|w| m.worker_total_busy_duration(w)).sum();
    eprintln!(
        "tokio: polls={} local_schedules={} remote_schedules={} overflows={} steals={} steal_ops={} parks={} park_unparks={} noops={} busy={busy:?}",
        sum(&|w| m.worker_poll_count(w)),
        sum(&|w| m.worker_local_schedule_count(w)),
        m.remote_schedule_count(),
        sum(&|w| m.worker_overflow_count(w)),
        sum(&|w| m.worker_steal_count(w)),
        sum(&|w| m.worker_steal_operations(w)),
        sum(&|w| m.worker_park_count(w)),
        sum(&|w| m.worker_park_unpark_count(w)),
        sum(&|w| m.worker_noop_count(w)),
    );
    // Busy share per worker: all near 100% means the workers were saturated,
    // a wide spread means work was missing or unevenly placed.
    let mut util: Vec<f64> = (0..m.num_workers())
        .map(|w| m.worker_total_busy_duration(w).as_secs_f64() / elapsed.as_secs_f64() * 100.0)
        .collect();
    util.sort_by(f64::total_cmp);
    let polls: Vec<u64> = (0..m.num_workers()).map(|w| m.worker_poll_count(w)).collect();
    eprintln!(
        "tokio: busy% min={:.0} median={:.0} max={:.0}  polls min={} max={}",
        util[0],
        util[util.len() / 2],
        util[util.len() - 1],
        polls.iter().min().unwrap(),
        polls.iter().max().unwrap(),
    );
}

fn run_on_tokio(
    args: &Args,
    engine: Engine,
    module: Module,
    tuning: runtime::Tuning,
    started: Instant,
) -> wasmtime::Result<(i32, &'static runtime::Shared)> {
    let mut builder = tokio::runtime::Builder::new_multi_thread();
    builder
        .worker_threads(args.workers)
        .event_interval(env_flag("GREENT_EVENT_INTERVAL", DEFAULT_EVENT_INTERVAL)?)
        .enable_all();
    if let Ok(v) = std::env::var("GREENT_GLOBAL_QUEUE_INTERVAL") {
        builder.global_queue_interval(v.parse()?);
    }
    #[cfg(tokio_unstable)]
    if env_flag("GREENT_DISABLE_LIFO", false)? {
        builder.disable_lifo_slot();
    }
    let rt = builder.build()?;
    let backend = runtime::Backend::Tokio(rt.handle().clone());
    let result = rt.block_on(runtime::run(engine, module, &args.wasi, tuning, backend))?;
    if args.metrics {
        #[cfg(tokio_unstable)]
        print_scheduler_metrics(&rt.metrics(), started.elapsed());
        #[cfg(not(tokio_unstable))]
        let _ = started;
        #[cfg(not(tokio_unstable))]
        eprintln!("greent: --metrics needs a build with --cfg tokio_unstable (see .cargo/config.toml)");
    }
    // spinning guests only stop at their next yield; don't wait for them
    rt.shutdown_background();
    Ok(result)
}

/// Raises the soft open-file limit to the hard limit, as Go does at startup:
/// every socket the guest accepts is a host descriptor, and the default soft
/// limit (256 on macOS, 1024 on many Linux systems) caps a server far below
/// what green threads can hold.
fn raise_fd_limit() {
    let mut lim = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: valid pointer to an rlimit.
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut lim) } != 0 {
        return;
    }
    // macOS rejects values above kern.maxfilesperproc even when the hard limit is
    // "unlimited"; step down until one is accepted.
    for want in [lim.rlim_max, 1 << 20, 1 << 18, 1 << 16, 10240] {
        if want <= lim.rlim_cur {
            return;
        }
        let new = libc::rlimit { rlim_cur: want.min(lim.rlim_max), rlim_max: lim.rlim_max };
        // SAFETY: valid pointer to an rlimit.
        if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &new) } == 0 {
            return;
        }
    }
}

/// Address space reserved for a store's GC heap (see `run`).
const GC_HEAP_RESERVATION: u64 = 1 << 20;

fn main() -> wasmtime::Result<()> {
    let Some(args) = parse_args()? else { return Ok(()) };
    raise_fd_limit();
    let mut tuning = runtime::Tuning {
        reset_deadline_on_resume: env_flag("GREENT_RESET_DEADLINE", true)?,
        parker_shards: env_flag("GREENT_PARKER_SHARDS", DEFAULT_PARKER_SHARDS)?,
        trace_addrs: env_flag("GREENT_TRACE_ADDRS", false)?,
        reuse_instances: env_flag("GREENT_REUSE_INSTANCES", true)?,
        handoff: handoff_flag()?,
        // Takes effect only with the M:N executor and compaction (set below).
        release_guest_stacks: env_flag("GREENT_GUEST_STACK_RELEASE", true)?,
        shared_instance: env_flag("GREENT_SHARED_INSTANCE", SHARED_INSTANCE_SUPPORTED)?,
        fixed_memory_base: 0,
    };
    let source = std::fs::read(&args.path).map_err(|e| wasmtime::Error::msg(format!("cannot read {}: {e}", args.path)))?;
    let rewritten = rewrite::rewrite(&wat::parse_bytes(&source)?)?;
    let (wasm, replaced) = (rewritten.wasm, rewritten.replaced);

    let executor = std::env::var("GREENT_EXECUTOR").unwrap_or_else(|_| DEFAULT_EXECUTOR.into());
    let epoch = env_flag("GREENT_EPOCH", true)?;
    let mut config = Config::new();
    config.wasm_threads(true).shared_memory(true).wasm_exceptions(true).epoch_interruption(epoch);
    // Each thread's store of a module with exception tags gets a GC heap at
    // instantiation. Wasmtime's default reserves 4 GiB of address space for it,
    // and unmapping that at every thread's exit serializes spawns across
    // workers (TLB shootdowns). Exceptions need little: 1 MiB that may move.
    config
        .gc_heap_reservation(GC_HEAP_RESERVATION)
        .gc_heap_guard_size(0)
        .gc_heap_reservation_for_growth(GC_HEAP_RESERVATION)
        .gc_heap_may_move(true);
    // Stage 1 of docs/09: generated code reads the store context, and the
    // mutable globals kept in it, through the pinned register (x21 / r15).
    // Sharing the instance needs the store context in the pinned register.
    if tuning.shared_instance || env_flag("GREENT_PINNED_REG", false)? {
        config.pinned_store_context(true);
    }
    // docs/10: no epoch checks in compiled code; the ticker signals the
    // workers instead. Needs the M:N executor.
    let async_possible = epoch && executor == "mn" && cfg!(unix) && greent_wasmtime::preempt::SUPPORTED;
    let async_preemption = env_flag("GREENT_ASYNC_PREEMPTION", async_possible)?;
    if async_preemption {
        if !async_possible {
            wasmtime::bail!("GREENT_ASYNC_PREEMPTION needs aarch64 or x86_64 (Linux or macOS), epochs and the mn executor");
        }
        config.async_preemption(true);
    }
    // Defined functions compiled by LLVM where possible (docs/12).
    #[cfg(feature = "llvm")]
    if env_flag("GREENT_LLVM", false)? {
        config.external_function_compiler(Arc::new(greent_llvm::LlvmCompiler {
            verbose: env_flag("GREENT_LLVM_VERBOSE", false)?,
        }));
        // The guest memory at a fixed address, its base a constant in LLVM's
        // code; the cache keeps that code apart from code without it.
        if env_flag("GREENT_FIXED_MEMORY", false)? {
            tuning.fixed_memory_base = runtime::FIXED_MEMORY_BASE;
            greent_llvm::FIXED_MEMORY_BASE.store(runtime::FIXED_MEMORY_BASE as u64, std::sync::atomic::Ordering::Relaxed);
            config.module_version(wasmtime::ModuleVersionStrategy::Custom(format!(
                "greent-fixed-memory-{:#x}",
                runtime::FIXED_MEMORY_BASE
            )))?;
        }
    }
    // Compiled code is cached on disk the way the Wasmtime CLI does (same
    // default location), so a second run skips compilation.
    if env_flag("GREENT_CACHE", true)? {
        config.cache(Some(wasmtime::Cache::from_file(None)?));
    }
    if env_flag("GREENT_STACK_CACHE", true)? {
        let cache = Arc::new(greent_wasmtime::stack_cache::StackCache::default());
        config.with_host_stack(Arc::new(greent_wasmtime::stack_cache::CachedStackCreator(cache)));
    }
    #[cfg(feature = "perf-map")]
    if env_flag("GREENT_PERF_MAP", false)? {
        config.profiler(wasmtime::ProfilingStrategy::PerfMap);
    }
    let engine = Engine::new(&config)?;
    let module = Module::new(&engine, &wasm)?;
    if async_preemption {
        greent_wasmtime::preempt::install(module.function_body_ranges())?;
    }
    // A shared instance resets a reused thread's state (`reset_shared_module`);
    // an instance per thread cannot, so it is reused only when nothing carries over.
    let reuse_needs_reset = !rewritten.reusable_instances;
    // An exception object lives in a store's GC heap, and a shared instance
    // runs every thread against the main store's.
    if tuning.shared_instance && rewritten.uses_exceptions {
        tuning.shared_instance = false;
    }
    if tuning.shared_instance {
        if let Err(why) = module.check_shareable_instance() {
            eprintln!("greent: not sharing the instance between threads: {why}");
            tuning.shared_instance = false;
        }
    }
    if reuse_needs_reset && !tuning.shared_instance {
        tuning.reuse_instances = false;
    }
    // For reading the generated machine code (it is an ELF: llvm-objdump -d).
    if let Ok(path) = std::env::var("GREENT_SAVE_CODE") {
        std::fs::write(path, module.serialize()?)?;
    }

    let ticking = Arc::new(AtomicBool::new(true));
    {
        let (engine, ticking, tick) = (engine.clone(), ticking.clone(), args.tick);
        std::thread::spawn(move || {
            while ticking.load(Ordering::Relaxed) {
                std::thread::sleep(tick);
                engine.increment_epoch();
            }
        });
    }

    let started = Instant::now();
    let (code, shared) = match executor.as_str() {
        "tokio" => run_on_tokio(&args, engine, module, runtime::Tuning { release_guest_stacks: false, ..tuning }, started)?,
        "mn" => {
            let compact_ms: u64 = env_flag("GREENT_COMPACT_MS", DEFAULT_COMPACT_MS)?;
            let compact = (compact_ms > 0).then(|| Duration::from_millis(compact_ms));
            let tuning = runtime::Tuning { release_guest_stacks: tuning.release_guest_stacks && compact.is_some(), ..tuning };
            let ex = greent_wasmtime::executor::Executor::new(args.workers, compact);
            if async_preemption {
                let (ex, ticking, tick) = (ex.clone(), ticking.clone(), args.tick);
                std::thread::spawn(move || {
                    while ticking.load(Ordering::Relaxed) {
                        std::thread::sleep(tick);
                        #[cfg(unix)]
                        ex.preempt_running();
                    }
                });
            }
            let backend = runtime::Backend::Mn(ex.clone());
            let r = ex.block_on(runtime::run(engine, module, &args.wasi, tuning, backend))?;
            if args.stats {
                eprintln!("greent: executor {:?}", ex.stats());
            }
            r
        }
        other => return Err(wasmtime::Error::msg(format!("GREENT_EXECUTOR must be mn or tokio, got {other}"))),
    };
    let elapsed = started.elapsed();
    ticking.store(false, Ordering::Relaxed);

    if args.stats {
        let s = &shared.stats;
        // Returning from _start ends the program while the last threads may
        // still be merging their counters; give them a moment.
        let running = s.wait_for_threads(STATS_WAIT);
        if running > 0 {
            eprintln!("greent: {running} threads still running; their counters are not included");
        }
        eprintln!(
            "greent: {tuning:?} workers={} elapsed={elapsed:?} rewritten_atomics={replaced} threads_spawned={} preemptions={} parks={} wait_not_equal={} notifies_woken={}",
            args.workers,
            s.threads_spawned.load(Ordering::Relaxed),
            s.preemptions.load(Ordering::Relaxed),
            s.parks.load(Ordering::Relaxed),
            s.wait_not_equal.load(Ordering::Relaxed),
            s.notifies_woken.load(Ordering::Relaxed),
        );
        eprintln!("greent: notify_calls={}", s.notify_calls.load(Ordering::Relaxed));
        let addrs = s.addrs.lock().unwrap();
        let mut top: Vec<_> = addrs.iter().collect();
        top.sort_by_key(|(_, c)| std::cmp::Reverse(c.waits + c.notifies));
        if !top.is_empty() {
            eprintln!("greent: {} distinct wait/notify addresses; busiest:", top.len());
        }
        if let Ok(path) = std::env::var(DUMP_ADDRS_ENV) {
            let lines: String = top.iter().map(|(a, _)| format!("{a:#x}\n")).collect();
            std::fs::write(path, lines)?;
        }
        for (addr, c) in top.iter().take(TOP_ADDRS) {
            eprintln!("  {addr:#010x} waits={} notifies={}", c.waits, c.notifies);
        }
    }
    std::process::exit(code);
}
