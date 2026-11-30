use greent_wasi::WasiCtxBuilder;
use greent_wasmtime::{rewrite, runtime};

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use wasmtime::{Config, Engine, Module};

const DEFAULT_TICK: Duration = Duration::from_millis(1);
/// pingpong (200 threads, 16 workers): 256 shards still collide, 1024 and above are on par.
const DEFAULT_PARKER_SHARDS: usize = 1024;
const TOP_ADDRS: usize = 8;
const DEFAULT_EXECUTOR: &str = "mn";
/// tokio's default 61 checks timers/I/O (a kevent syscall plus clock reads) so often
/// that it cost ~50 ns per park at one worker. A poll here is well under 1 µs, so
/// 1024 polls still look at timers within tokio's 1 ms timer resolution.
const DEFAULT_EVENT_INTERVAL: u32 = 1024;
/// Set GREENT_DUMP_ADDRS=<path> to write every traced address (one hex per line).
const DUMP_ADDRS_ENV: &str = "GREENT_DUMP_ADDRS";
const USAGE: &str = "usage: greent [--workers N] [--tick-us N] [--stats] [--metrics] [--dir HOST[::GUEST]]... [--env KEY=VALUE]... <guest.wasm|guest.wat> [guest args...]";

struct Args {
    workers: usize,
    tick: Duration,
    stats: bool,
    metrics: bool,
    path: String,
    wasi: WasiCtxBuilder,
}

fn parse_args() -> wasmtime::Result<Args> {
    let mut workers = std::thread::available_parallelism()?.get();
    let mut tick = DEFAULT_TICK;
    let mut stats = false;
    let mut metrics = false;
    let mut path = None;
    let mut wasi = WasiCtxBuilder::new();
    let mut it = std::env::args().skip(1);
    let value = |it: &mut std::iter::Skip<std::env::Args>| it.next().ok_or_else(|| wasmtime::Error::msg(USAGE));
    while let Some(a) = it.next() {
        match a.as_str() {
            // Same syntax as the wasmtime CLI.
            "--dir" => {
                let v = value(&mut it)?;
                let (host, guest) = v.split_once("::").unwrap_or((&v, &v));
                wasi.preopen_dir(host, guest);
            }
            "--env" => {
                let v = value(&mut it)?;
                let (k, val) = v.split_once('=').ok_or_else(|| wasmtime::Error::msg("--env takes KEY=VALUE"))?;
                wasi.env(k, val);
            }
            "--workers" => workers = it.next().ok_or_else(|| wasmtime::Error::msg(USAGE))?.parse()?,
            "--tick-us" => {
                tick = Duration::from_micros(it.next().ok_or_else(|| wasmtime::Error::msg(USAGE))?.parse()?)
            }
            "--stats" => stats = true,
            "--metrics" => metrics = true,
            _ => {
                wasi.args([a.clone()]).args(it.by_ref());
                path = Some(a);
            }
        }
    }
    Ok(Args { workers, tick, stats, metrics, path: path.ok_or_else(|| wasmtime::Error::msg(USAGE))?, wasi })
}

/// Direct fiber-to-fiber switching is implemented only for aarch64 unix (see
/// patches/wasmtime-fiber-main-handoff.patch).
const HANDOFF_SUPPORTED: bool = cfg!(all(unix, target_arch = "aarch64"));

fn handoff_flag() -> wasmtime::Result<bool> {
    let on = env_flag("GREENT_HANDOFF", HANDOFF_SUPPORTED)?;
    if on && !HANDOFF_SUPPORTED {
        wasmtime::bail!("GREENT_HANDOFF=true needs aarch64 unix");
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

fn main() -> wasmtime::Result<()> {
    let args = parse_args()?;
    let tuning = runtime::Tuning {
        reset_deadline_on_resume: env_flag("GREENT_RESET_DEADLINE", true)?,
        parker_shards: env_flag("GREENT_PARKER_SHARDS", DEFAULT_PARKER_SHARDS)?,
        trace_addrs: env_flag("GREENT_TRACE_ADDRS", false)?,
        reuse_instances: env_flag("GREENT_REUSE_INSTANCES", true)?,
        handoff: handoff_flag()?,
    };
    let (wasm, replaced) = rewrite::rewrite(&wat::parse_file(&args.path)?)?;

    let mut config = Config::new();
    config
        .wasm_threads(true)
        .shared_memory(true)
        .epoch_interruption(env_flag("GREENT_EPOCH", true)?);
    if env_flag("GREENT_STACK_CACHE", true)? {
        let cache = Arc::new(greent_wasmtime::stack_cache::StackCache::default());
        config.with_host_stack(Arc::new(greent_wasmtime::stack_cache::CachedStackCreator(cache)));
    }
    let engine = Engine::new(&config)?;
    let module = Module::new(&engine, &wasm)?;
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

    let executor = std::env::var("GREENT_EXECUTOR").unwrap_or_else(|_| DEFAULT_EXECUTOR.into());
    let started = Instant::now();
    let (code, shared) = match executor.as_str() {
        "tokio" => run_on_tokio(&args, engine, module, tuning, started)?,
        "mn" => {
            let ex = greent_wasmtime::executor::Executor::new(args.workers);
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
