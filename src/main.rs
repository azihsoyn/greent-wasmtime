mod guest_memory;
mod parker;
mod rewrite;
mod runtime;
mod sched;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use wasmtime::{Config, Engine, Module};

const DEFAULT_TICK: Duration = Duration::from_millis(1);
/// 16 shards still contend at 8 workers in the pingpong benchmark; 64 and 256 are on par.
const DEFAULT_PARKER_SHARDS: usize = 256;
const TOP_ADDRS: usize = 8;
const USAGE: &str = "usage: mnwasm [--workers N] [--tick-us N] [--stats] [--metrics] <guest.wasm> [guest args...]";

struct Args {
    workers: usize,
    tick: Duration,
    stats: bool,
    metrics: bool,
    path: String,
    guest_args: Vec<String>,
}

fn parse_args() -> wasmtime::Result<Args> {
    let mut workers = std::thread::available_parallelism()?.get();
    let mut tick = DEFAULT_TICK;
    let mut stats = false;
    let mut metrics = false;
    let mut path = None;
    let mut guest_args = Vec::new();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--workers" => workers = it.next().ok_or_else(|| wasmtime::Error::msg(USAGE))?.parse()?,
            "--tick-us" => {
                tick = Duration::from_micros(it.next().ok_or_else(|| wasmtime::Error::msg(USAGE))?.parse()?)
            }
            "--stats" => stats = true,
            "--metrics" => metrics = true,
            _ => {
                guest_args.push(a.clone());
                path = Some(a);
                guest_args.extend(it.by_ref());
            }
        }
    }
    Ok(Args { workers, tick, stats, metrics, path: path.ok_or_else(|| wasmtime::Error::msg(USAGE))?, guest_args })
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
fn print_scheduler_metrics(m: &tokio::runtime::RuntimeMetrics) {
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
}

fn main() -> wasmtime::Result<()> {
    let args = parse_args()?;
    let tuning = runtime::Tuning {
        reset_deadline_on_resume: env_flag("MNWASM_RESET_DEADLINE", true)?,
        parker_shards: env_flag("MNWASM_PARKER_SHARDS", DEFAULT_PARKER_SHARDS)?,
        trace_addrs: env_flag("MNWASM_TRACE_ADDRS", false)?,
    };
    let (wasm, replaced) = rewrite::rewrite(&std::fs::read(&args.path)?)?;

    let mut config = Config::new();
    config.wasm_threads(true).shared_memory(true).epoch_interruption(true);
    let engine = Engine::new(&config)?;
    let module = Module::new(&engine, &wasm)?;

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

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(args.workers)
        .enable_all()
        .build()?;
    let started = Instant::now();
    let (code, shared) = rt.block_on(runtime::run(engine, module, args.guest_args.clone(), tuning))?;
    let elapsed = started.elapsed();
    ticking.store(false, Ordering::Relaxed);
    if args.metrics {
        print_scheduler_metrics(&rt.metrics());
    }
    // spinning guests only stop at their next yield; don't wait for them
    rt.shutdown_background();

    if args.stats {
        let s = &shared.stats;
        eprintln!(
            "mnwasm: {tuning:?} workers={} elapsed={elapsed:?} rewritten_atomics={replaced} threads_spawned={} preemptions={} parks={} wait_not_equal={} notifies_woken={}",
            args.workers,
            s.threads_spawned.load(Ordering::Relaxed),
            s.preemptions.load(Ordering::Relaxed),
            s.parks.load(Ordering::Relaxed),
            s.wait_not_equal.load(Ordering::Relaxed),
            s.notifies_woken.load(Ordering::Relaxed),
        );
        eprintln!("mnwasm: notify_calls={}", s.notify_calls.load(Ordering::Relaxed));
        let addrs = s.addrs.lock().unwrap();
        let mut top: Vec<_> = addrs.iter().collect();
        top.sort_by_key(|(_, c)| std::cmp::Reverse(c.waits + c.notifies));
        if !top.is_empty() {
            eprintln!("mnwasm: {} distinct wait/notify addresses; busiest:", top.len());
        }
        for (addr, c) in top.iter().take(TOP_ADDRS) {
            eprintln!("  {addr:#010x} waits={} notifies={}", c.waits, c.notifies);
        }
    }
    std::process::exit(code);
}
