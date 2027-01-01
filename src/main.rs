#[cfg(all(feature = "mimalloc", feature = "jemalloc"))]
compile_error!("choose one of the mimalloc and jemalloc features");
#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
#[cfg(feature = "jemalloc")]
#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

#[cfg(feature = "components")]
mod component;
#[cfg(feature = "components")]
mod serve;

use greent_wasi::WasiCtxBuilder;
use greent_wasmtime::embed::{DEFAULT_TICK, ExecutorKind, GuestFile, KnownFile, Options, Program, digest};
use greent_wasmtime::runtime;
#[cfg(feature = "tsc")]
use greent_wasmtime::typed_ts;

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use wasmtime::{Engine, Module};

/// How long `--stats` waits for threads still finishing when the program ends.
const STATS_WAIT: Duration = Duration::from_secs(1);
const TOP_ADDRS: usize = 8;
/// tokio's default 61 checks timers/I/O (a kevent syscall plus clock reads) so often
/// that it cost ~50 ns per park at one worker. A poll here is well under 1 µs, so
/// 1024 polls still look at timers within tokio's 1 ms timer resolution.
const DEFAULT_EVENT_INTERVAL: u32 = 1024;
/// Set GREENT_DUMP_ADDRS=<path> to write every traced address (one hex per line).
const DUMP_ADDRS_ENV: &str = "GREENT_DUMP_ADDRS";
const LISTEN_BACKLOG: i32 = 4096;
const USAGE: &str = "usage: greent [OPTIONS] <guest.wasm|guest.wat|app.ts|app.js> [guest args...]";
/// QuickJS for the programs that greent-tsc cannot compile.
#[cfg(feature = "tsc")]
const QUICKJS_ENV: &str = "GREENT_QUICKJS";
const HELP: &str = "\
Runs a WebAssembly program with WASI preview 1, scheduling its threads
(wasi-threads) as M:N green threads. A component (WASI 0.2 or 0.3) runs on one
thread with Wasmtime's WASI; --dir, --env, the network options and the guest
arguments apply to it. A program in TypeScript or JavaScript (.ts, .mts, .js,
.mjs or .cjs) is compiled to WebAssembly first. If that is not possible, it
runs on the QuickJS that GREENT_QUICKJS=<qjs.wasm> names (built by
guests/quickjs/build.sh), which reads it through the directories of --dir.

usage: greent [OPTIONS] <guest.wasm|guest.wat|app.ts|app.js> [guest args...]
       greent serve [OPTIONS] <component>   (a wasi:http server; greent serve --help)

Options:
  --dir HOST[::GUEST]   Give the guest the host directory HOST, named GUEST
                        (default: the same as HOST). Repeatable.
  --env KEY=VALUE       Set an environment variable for the guest. Repeatable.
  --tcplisten ADDR      Listen on ADDR (for example 127.0.0.1:8080) and give
                        the guest the socket. Sockets get the fds after the
                        directories (fd 3 if there are none). Repeatable.
  --inherit-network     Let a component open TCP and UDP sockets on the
                        host's network (components only)
  --allow-ip-name-lookup
                        Let a component resolve host names (components only)
  --max-resources N     Resources a component may hold at once (components
                        only; default: Wasmtime's limit)
  --file-io-pool        Run file reads, writes and syncs on a pool of OS
                        threads, so a slow disk or network file system
                        stalls only the calling green thread (each call
                        costs a few microseconds more)
  --max-memory-size BYTES
                        Bytes the guest's memory may grow to, or with a K, M
                        or G suffix (default: the module's maximum)
  --max-threads N       Green threads the guest may have alive at once; past
                        it thread-spawn fails (default: no limit)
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
    /// `None`: one per CPU.
    workers: Option<usize>,
    max_memory_size: Option<usize>,
    max_threads: Option<usize>,
    tick: Duration,
    stats: bool,
    metrics: bool,
    path: String,
    rest: Vec<String>,
    wasi: WasiCtxBuilder,
    /// The same options for a component.
    #[cfg(feature = "components")]
    component: component::ComponentArgs,
    #[cfg_attr(not(feature = "components"), allow(dead_code))]
    tcplisten: bool,
    /// An option that only a component can use was given.
    component_only: Option<&'static str>,
}

fn usage_error(msg: impl std::fmt::Display) -> wasmtime::Error {
    wasmtime::Error::msg(format!("{msg}\n{USAGE}\nRun `greent --help` for the options."))
}

fn parse_number<T: std::str::FromStr>(name: &str, v: &str) -> wasmtime::Result<T> {
    v.parse().map_err(|_| usage_error(format!("{name} takes a number, got `{v}`")))
}

/// Bytes, or with a K, M or G suffix (powers of 1024).
fn parse_size(s: &str) -> Result<usize, String> {
    let split = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    let (n, unit) = s.split_at(split);
    let n: usize = n.parse().map_err(|_| "needs a number".to_string())?;
    let shift = match unit {
        "" => 0,
        "K" | "KiB" => 10,
        "M" | "MiB" => 20,
        "G" | "GiB" => 30,
        _ => return Err(format!("unknown unit {unit}")),
    };
    n.checked_mul(1 << shift).ok_or_else(|| "too large".to_string())
}

/// `None` when --help or --version was handled.
fn parse_args() -> wasmtime::Result<Option<Args>> {
    let mut workers = None;
    let mut max_memory_size = None;
    let mut max_threads = None;
    // The environment variable lets a test battery run with a finer tick.
    let mut tick = Duration::from_micros(env_flag("GREENT_TICK_US", DEFAULT_TICK.as_micros() as u64)?);
    let mut stats = false;
    let mut metrics = false;
    let mut wasi = WasiCtxBuilder::new();
    #[cfg(feature = "components")]
    let mut component = component::ComponentArgs::default();
    let mut tcplisten = false;
    let mut component_only = None;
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
                #[cfg(feature = "components")]
                component.dirs.push((host.to_string(), guest.to_string()));
            }
            "--env" => {
                let v = value()?;
                let (k, val) = v.split_once('=').ok_or_else(|| usage_error("--env takes KEY=VALUE"))?;
                wasi.env(k, val);
                #[cfg(feature = "components")]
                component.env.push((k.to_string(), val.to_string()));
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
                tcplisten = true;
            }
            "--workers" => {
                workers = Some(parse_number("--workers", &value()?)?);
                if workers == Some(0) {
                    return Err(usage_error("--workers must be at least 1"));
                }
            }
            "--max-memory-size" => {
                let v = value()?;
                max_memory_size = Some(parse_size(&v).map_err(|e| usage_error(format!("--max-memory-size {v}: {e}")))?);
            }
            "--max-threads" => max_threads = Some(parse_number("--max-threads", &value()?)?),
            "--tick-us" => tick = Duration::from_micros(parse_number("--tick-us", &value()?)?),
            "--file-io-pool" => {
                wasi.file_io_pool(true);
            }
            "--inherit-network" => {
                component_only = Some("--inherit-network");
                #[cfg(feature = "components")]
                {
                    component.inherit_network = true;
                }
            }
            "--allow-ip-name-lookup" => {
                component_only = Some("--allow-ip-name-lookup");
                #[cfg(feature = "components")]
                {
                    component.allow_ip_name_lookup = true;
                }
            }
            "--max-resources" => {
                component_only = Some("--max-resources");
                let _n: usize = parse_number("--max-resources", &value()?)?;
                #[cfg(feature = "components")]
                {
                    component.max_resources = Some(_n);
                }
            }
            "--stats" => stats = true,
            "--metrics" => metrics = true,
            _ => return Err(usage_error(format!("unknown option `{a}`"))),
        }
    };
    let rest: Vec<String> = it.collect();
    #[cfg(feature = "components")]
    {
        component.args = std::iter::once(path.clone()).chain(rest.iter().cloned()).collect();
    }
    #[cfg(feature = "components")]
    {
        component.max_memory_size = max_memory_size;
    }
    Ok(Some(Args {
        workers,
        max_memory_size,
        max_threads,
        tick,
        stats,
        metrics,
        path,
        rest,
        wasi,
        #[cfg(feature = "components")]
        component,
        tcplisten,
        component_only,
    }))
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
    workers: usize,
    engine: Engine,
    module: Module,
    tuning: runtime::Tuning,
    started: Instant,
) -> wasmtime::Result<(i32, &'static runtime::Shared)> {
    let mut builder = tokio::runtime::Builder::new_multi_thread();
    builder
        .worker_threads(workers)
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
    let result = rt.block_on(runtime::run(engine, module, &args.wasi, tuning, args.max_memory_size, backend))?;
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

/// The hidden command of the process that compiles a guest with LLVM.
const TIER_COMMAND: &str = "__tier";
/// As `TIER_COMMAND`, with Cranelift, for a program that started on quickly
/// compiled code (`Options::quick_start`).
const COMPILE_COMMAND: &str = "__compile";

/// Starts a process that compiles the guest with LLVM into the cache, for
/// the runs after this one (`Options::tier`). It has a process group of its
/// own, so that Ctrl-C on this run does not stop it, and outlives this run:
/// it starts compiling when this run ends (`wait_for_run`). With
/// `GREENT_TIER_WAIT=true`, compiles first and runs then (to measure LLVM's
/// code from the next run on). Best effort: this run goes on without it.
fn tier_up(command: &str, path: &str) {
    use std::os::unix::process::CommandExt;
    let Ok(exe) = std::env::current_exe() else { return };
    let child = std::process::Command::new(exe)
        .arg(command)
        .arg(path)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0)
        .spawn();
    let Ok(mut child) = child else { return };
    if std::env::var("GREENT_TIER_WAIT").is_ok_and(|v| v == "true") {
        // Closes the pipe first.
        let _ = child.wait();
    } else {
        // The pipe stays open until this process ends, however it ends.
        std::mem::forget(child.stdin.take());
    }
}

/// How long a run may keep `tier_up`'s process waiting: past this, the time
/// compiling takes from the guest is small next to the run.
const TIER_DELAY: Duration = Duration::from_secs(10);

/// In the process `tier_up` starts: waits until that run ends (its end of the
/// pipe closes) or `TIER_DELAY` passes. Compiling at once, even at the lowest
/// priority, made the first run of QuickJS 0.5 s longer.
fn wait_for_run() {
    let mut pipe = libc::pollfd { fd: libc::STDIN_FILENO, events: libc::POLLIN, revents: 0 };
    // SAFETY: one valid pollfd.
    unsafe { libc::poll(&mut pipe, 1, TIER_DELAY.as_millis() as libc::c_int) };
}

/// Leaves the cores to the guest that runs meanwhile: on macOS the
/// background band (efficiency cores, throttled I/O), elsewhere the lowest
/// nice value.
fn lower_priority() {
    #[cfg(target_os = "macos")]
    // SAFETY: changes only this process's own scheduling.
    unsafe {
        libc::setpriority(libc::PRIO_DARWIN_PROCESS, 0, libc::PRIO_DARWIN_BG);
    }
    #[cfg(not(target_os = "macos"))]
    // SAFETY: as above.
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 19);
    }
}

/// The guest's module, and the file it is from if that is not `path`. That of
/// a program in TypeScript or JavaScript is compiled from it; if greent-tsc
/// cannot do that, the module is QuickJS.
fn read_guest(path: &str, options: &Options) -> wasmtime::Result<(GuestFile, Option<String>)> {
    let read = |path: &str| {
        GuestFile::read(path.as_ref(), options.cache).map_err(|e| wasmtime::Error::msg(format!("cannot read {path}: {e}")))
    };
    #[cfg(feature = "tsc")]
    if typed_ts::is_source(path) {
        let error = match typed_ts::compile(path, options.cache) {
            Ok(wasm) => return Ok((GuestFile::compiled(wasm), None)),
            Err(e) => e,
        };
        let Ok(quickjs) = std::env::var(QUICKJS_ENV) else { return Err(wasmtime::Error::msg(error)) };
        eprintln!("greent: {error}\ngreent: running it with {quickjs}, much more slowly");
        return Ok((read(&quickjs)?, Some(quickjs)));
    }
    Ok((read(path)?, None))
}

/// The program at `args.path` if the file has not changed since a run
/// remembered it and the cache has its code. A component runs here and ends
/// the process.
fn known_guest(args: &Args, options: &Options) -> wasmtime::Result<Option<Program>> {
    if !options.cache {
        return Ok(None);
    }
    #[cfg(feature = "tsc")]
    if typed_ts::is_source(&args.path) {
        return Ok(None);
    }
    let Some(file) = KnownFile::find(args.path.as_ref()) else { return Ok(None) };
    if file.note == 0 {
        // An option for components only is an error, which `new_guest` gives.
        return Ok(args.component_only.is_none().then(|| Program::from_known(options, &file)).flatten());
    }
    #[cfg(feature = "components")]
    if !args.tcplisten
        && let Some(code) = component::run_known(&file, &args.component)?
    {
        std::process::exit(code);
    }
    Ok(None)
}

/// The program at `args.path`, and the file it is from as `read_guest` gives
/// it. A component runs here and ends the process.
fn new_guest(args: &Args, options: &Options) -> wasmtime::Result<(Program, Option<String>)> {
    let (source, from) = read_guest(&args.path, options)?;
    #[cfg(feature = "components")]
    {
        // A binary is returned as it is; only text is parsed here.
        let binary = wat::parse_bytes(&source.bytes)?;
        if wasmparser::Parser::is_component(&binary) {
            if args.tcplisten {
                return Err(usage_error("--tcplisten is not supported for components"));
            }
            std::process::exit(component::run(&binary, &source, options.cache, &args.component)?);
        }
    }
    #[cfg(not(feature = "components"))]
    if wasmparser::Parser::is_component(&source.bytes) {
        return Err(wasmtime::Error::msg("this greent was built without the `components` feature"));
    }
    if let Some(option) = args.component_only {
        return Err(usage_error(format!("{option} is supported only for components")));
    }
    let digest = options.cache.then(|| digest(&source.bytes));
    let program = Program::with_digest(options, &source.bytes, digest.as_ref())?;
    if let Some(digest) = &digest {
        source.remember(digest, 0);
    }
    Ok((program, from))
}

fn main() -> wasmtime::Result<()> {
    #[cfg(feature = "components")]
    if std::env::args().nth(1).as_deref() == Some("serve") {
        raise_fd_limit();
        return serve::main(std::env::args().skip(2));
    }
    // The process `tier_up` starts: compiles the guest with LLVM into the cache.
    if std::env::args().nth(1).as_deref() == Some(TIER_COMMAND) {
        let path = std::env::args().nth(2).ok_or_else(|| usage_error("__tier needs the guest's path"))?;
        lower_priority();
        wait_for_run();
        let options = Options::from_env()?;
        return Program::tier_up(&options, &read_guest(&path, &options)?.0.bytes);
    }
    if std::env::args().nth(1).as_deref() == Some(COMPILE_COMMAND) {
        let path = std::env::args().nth(2).ok_or_else(|| usage_error("__compile needs the guest's path"))?;
        lower_priority();
        wait_for_run();
        let options = Options::from_env()?;
        return Program::compile_for_next_run(&options, &read_guest(&path, &options)?.0.bytes);
    }
    let Some(mut args) = parse_args()? else { return Ok(()) };
    raise_fd_limit();
    let mut options = Options::from_env()?;
    if let Some(n) = args.workers {
        options.workers = n;
    }
    options.tick = args.tick;
    options.max_memory_size = args.max_memory_size;
    if let Some(n) = args.max_threads {
        options.tuning.max_threads = n;
    }
    // `GREENT_SAVE_CODE` saves the usual code.
    options.quick_start |= std::env::var_os("GREENT_QUICK_START").is_none();
    options.quick_start &= std::env::var_os("GREENT_SAVE_CODE").is_none();
    let (program, from) = match known_guest(&args, &options)? {
        Some(program) => (program, None),
        None => new_guest(&args, &options)?,
    };
    args.wasi.args(from.iter().chain([&args.path]).chain(&args.rest).cloned());
    if program.tier_pending() {
        tier_up(TIER_COMMAND, from.as_ref().unwrap_or(&args.path));
    } else if program.started_quickly() && options.cache {
        tier_up(COMPILE_COMMAND, from.as_ref().unwrap_or(&args.path));
    }
    let tuning = program.tuning();
    let replaced = program.rewritten_atomics();
    // For reading the generated machine code (it is an ELF: llvm-objdump -d).
    if let Ok(path) = std::env::var("GREENT_SAVE_CODE") {
        std::fs::write(path, program.module().serialize()?)?;
    }
    let (engine, module) = (program.engine().clone(), program.module().clone());

    let started = Instant::now();
    let (code, shared) = match options.executor {
        ExecutorKind::Tokio => {
            run_on_tokio(&args, options.workers, engine, module, program.run_tuning(ExecutorKind::Tokio), started)?
        },
        ExecutorKind::Mn => {
            let ex = program.new_executor();
            let backend = runtime::Backend::Mn(ex.clone());
            let tuning = program.run_tuning(ExecutorKind::Mn);
            let r = ex.block_on(runtime::run(engine, module, &args.wasi, tuning, options.max_memory_size, backend))?;
            if args.stats {
                eprintln!("greent: executor {:?}", ex.stats());
            }
            r
        }
    };
    let elapsed = started.elapsed();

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
            options.workers,
            s.threads_spawned.load(Ordering::Relaxed),
            s.preemptions.load(Ordering::Relaxed),
            s.parks.load(Ordering::Relaxed),
            s.wait_not_equal.load(Ordering::Relaxed),
            s.notifies_woken.load(Ordering::Relaxed),
        );
        eprintln!(
            "greent: notify_calls={} thread_instances_created={}",
            s.notify_calls.load(Ordering::Relaxed),
            s.thread_instances_created.load(Ordering::Relaxed),
        );
        if let Some(gate) = &shared.gc_gate {
            let ms = |ns: &std::sync::atomic::AtomicU64| ns.load(Ordering::Relaxed) as f64 / 1e6;
            eprintln!(
                "greent: gc collections={} stopping={:.1}ms collecting={:.1}ms",
                gate.collections.load(Ordering::Relaxed),
                ms(&gate.stopping_ns),
                ms(&gate.collecting_ns),
            );
        }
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
