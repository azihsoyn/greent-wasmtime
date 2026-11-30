//! Probe: does re-queueing a preempted guest through tokio's global (inject)
//! queue rebalance guests across busy workers, and what does it cost?
//!
//! Usage: probe_balance <local|global>
//!   local  : UpdateDeadline::Yield (re-queued on the same worker)
//!   global : YieldCustom whose future hands the waker to a non-worker thread,
//!            so tokio schedules the task via the inject queue (like Go's globrunqput)

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::thread::ThreadId;
use std::time::Duration;

use anyhow::{bail, Result};
use wasmtime::{Config, Engine, Linker, MemoryType, Module, SharedMemory, Store, UpdateDeadline};

const GUESTS: u32 = 8;
const WORKERS: usize = 2;
const TRIALS: usize = 5;
const EPOCH_TICK: Duration = Duration::from_millis(1);
const RUN_FOR: Duration = Duration::from_millis(500);
const STOP_FLAG_ADDR: u64 = 0;
const COUNTERS_BASE: u64 = 64;

const GUEST_WAT: &str = r#"
(module
  (import "env" "memory" (memory 1 1 shared))
  (func (export "spin") (param $slot i32)
    (loop $l
      (drop (i64.atomic.rmw.add
        (i32.add (i32.const 64) (i32.shl (local.get $slot) (i32.const 3)))
        (i64.const 1)))
      (br_if $l (i32.eqz (i32.atomic.load (i32.const 0)))))))
"#;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Local,
    Global,
}

/// Pending once, after handing the waker to a non-worker thread to wake.
struct RequeueGlobal {
    tx: Option<mpsc::Sender<Waker>>,
}

impl Future for RequeueGlobal {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        match self.tx.take() {
            Some(tx) => {
                tx.send(cx.waker().clone()).expect("requeue thread alive");
                Poll::Pending
            }
            None => Poll::Ready(()),
        }
    }
}

struct GuestState {
    yields: u64,
    migrations: u64,
    last_thread: Option<ThreadId>,
}

fn atomic_u32(mem: &SharedMemory, addr: u64) -> &AtomicU32 {
    // SAFETY: addr is in bounds and 4-byte aligned; accessed only atomically.
    unsafe { &*mem.data()[addr as usize].get().cast::<AtomicU32>() }
}

fn atomic_u64(mem: &SharedMemory, addr: u64) -> &AtomicU64 {
    // SAFETY: addr is in bounds and 8-byte aligned; accessed only atomically.
    unsafe { &*mem.data()[addr as usize].get().cast::<AtomicU64>() }
}

struct TrialResult {
    iterations: Vec<u64>,
    migrations: u64,
}

fn run_trial(engine: &Engine, module: &Module, mode: Mode, requeue_tx: &mpsc::Sender<Waker>) -> Result<TrialResult> {
    let memory = SharedMemory::new(engine, MemoryType::shared(1, 1)?)?;
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(WORKERS)
        .enable_all()
        .build()?;

    let states = rt.block_on(async {
        let mut handles = Vec::new();
        for slot in 0..GUESTS {
            let (engine, module, memory) = (engine.clone(), module.clone(), memory.clone());
            let requeue_tx = requeue_tx.clone();
            handles.push(tokio::spawn(async move {
                let mut store = Store::new(
                    &engine,
                    GuestState { yields: 0, migrations: 0, last_thread: None },
                );
                store.set_epoch_deadline(1);
                store.epoch_deadline_callback(move |mut s| {
                    let d = s.data_mut();
                    d.yields += 1;
                    let now = std::thread::current().id();
                    if d.last_thread.is_some_and(|t| t != now) {
                        d.migrations += 1;
                    }
                    d.last_thread = Some(now);
                    Ok(match mode {
                        Mode::Local => UpdateDeadline::Yield(1),
                        Mode::Global => UpdateDeadline::YieldCustom(
                            1,
                            Box::pin(RequeueGlobal { tx: Some(requeue_tx.clone()) }),
                        ),
                    })
                });
                let mut linker = Linker::new(&engine);
                linker.define(&mut store, "env", "memory", memory)?;
                let instance = linker.instantiate_async(&mut store, &module).await?;
                let spin = instance.get_typed_func::<i32, ()>(&mut store, "spin")?;
                spin.call_async(&mut store, slot as i32).await?;
                anyhow::Ok(store.into_data())
            }));
        }
        tokio::time::sleep(RUN_FOR).await;
        atomic_u32(&memory, STOP_FLAG_ADDR).store(1, Ordering::SeqCst);
        let mut out = Vec::new();
        for h in handles {
            out.push(h.await??);
        }
        anyhow::Ok(out)
    })?;

    let iterations = (0..GUESTS)
        .map(|slot| atomic_u64(&memory, COUNTERS_BASE + u64::from(slot) * 8).load(Ordering::SeqCst))
        .collect();
    Ok(TrialResult { iterations, migrations: states.iter().map(|s| s.migrations).sum() })
}

fn main() -> Result<()> {
    let mode = match std::env::args().nth(1).as_deref() {
        Some("local") => Mode::Local,
        Some("global") => Mode::Global,
        _ => bail!("usage: probe_balance <local|global>"),
    };

    let mut config = Config::new();
    config.wasm_threads(true).shared_memory(true).epoch_interruption(true);
    let engine = Engine::new(&config)?;
    let module = Module::new(&engine, GUEST_WAT)?;

    let ticking = Arc::new(AtomicBool::new(true));
    let ticker = {
        let (engine, ticking) = (engine.clone(), ticking.clone());
        std::thread::spawn(move || {
            while ticking.load(Ordering::Relaxed) {
                std::thread::sleep(EPOCH_TICK);
                engine.increment_epoch();
            }
        })
    };
    let (requeue_tx, requeue_rx) = mpsc::channel::<Waker>();
    std::thread::spawn(move || {
        for waker in requeue_rx {
            waker.wake();
        }
    });

    for trial in 0..TRIALS {
        let r = run_trial(&engine, &module, mode, &requeue_tx)?;
        let total: u64 = r.iterations.iter().sum();
        let max = *r.iterations.iter().max().unwrap();
        let min = *r.iterations.iter().min().unwrap();
        println!(
            "trial {trial}: total={:>6.1}M  max/min={:>5.2}  migrations={:>5}",
            total as f64 / 1e6,
            max as f64 / min as f64,
            r.migrations
        );
    }

    ticking.store(false, Ordering::Relaxed);
    ticker.join().unwrap();
    Ok(())
}
