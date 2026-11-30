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
const USAGE: &str = "usage: mnwasm [--workers N] [--tick-us N] [--stats] <guest.wasm> [guest args...]";

struct Args {
    workers: usize,
    tick: Duration,
    stats: bool,
    path: String,
    guest_args: Vec<String>,
}

fn parse_args() -> wasmtime::Result<Args> {
    let mut workers = std::thread::available_parallelism()?.get();
    let mut tick = DEFAULT_TICK;
    let mut stats = false;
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
            _ => {
                guest_args.push(a.clone());
                path = Some(a);
                guest_args.extend(it.by_ref());
            }
        }
    }
    Ok(Args { workers, tick, stats, path: path.ok_or_else(|| wasmtime::Error::msg(USAGE))?, guest_args })
}

fn main() -> wasmtime::Result<()> {
    let args = parse_args()?;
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
    let (code, shared) = rt.block_on(runtime::run(engine, module, args.guest_args.clone()))?;
    let elapsed = started.elapsed();
    ticking.store(false, Ordering::Relaxed);
    // spinning guests only stop at their next yield; don't wait for them
    rt.shutdown_background();

    if args.stats {
        let s = &shared.stats;
        eprintln!(
            "mnwasm: workers={} elapsed={elapsed:?} rewritten_atomics={replaced} threads_spawned={} preemptions={} parks={} wait_not_equal={} notifies_woken={}",
            args.workers,
            s.threads_spawned.load(Ordering::Relaxed),
            s.preemptions.load(Ordering::Relaxed),
            s.parks.load(Ordering::Relaxed),
            s.wait_not_equal.load(Ordering::Relaxed),
            s.notifies_woken.load(Ordering::Relaxed),
        );
    }
    std::process::exit(code);
}
