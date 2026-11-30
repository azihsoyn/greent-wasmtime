//! Probe: does a guest's `memory.atomic.wait32` block the whole tokio worker
//! (and thus every other guest scheduled on it)?
//!
//! One worker, two guests. Guest 0 spins and counts; guest 1 either spins too
//! (baseline) or calls `memory.atomic.wait32` with a timeout of WAIT_MS.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use wasmtime::{Config, Engine, Linker, MemoryType, Module, SharedMemory, Store, UpdateDeadline};

const EPOCH_TICK: Duration = Duration::from_millis(1);
const RUN_FOR: Duration = Duration::from_millis(500);
const WAIT_NS: i64 = 300_000_000;
const STOP_FLAG_ADDR: u64 = 0;
const COUNTERS_BASE: u64 = 64;

const GUEST_WAT: &str = r#"
(module
  (import "env" "memory" (memory 1 1 shared))
  (func $spin (export "spin") (param $slot i32)
    (loop $l
      (drop (i64.atomic.rmw.add
        (i32.add (i32.const 64) (i32.shl (local.get $slot) (i32.const 3)))
        (i64.const 1)))
      (br_if $l (i32.eqz (i32.atomic.load (i32.const 0))))))
  ;; wait on addr 32 (value stays 0, nobody notifies) until timeout, then spin
  (func (export "wait_then_spin") (param $slot i32) (param $timeout i64)
    (drop (memory.atomic.wait32 (i32.const 32) (i32.const 0) (local.get $timeout)))
    (call $spin (local.get $slot))))
"#;

fn atomic_u32(mem: &SharedMemory, addr: u64) -> &AtomicU32 {
    // SAFETY: addr is in bounds and 4-byte aligned; accessed only atomically.
    unsafe { &*mem.data()[addr as usize].get().cast::<AtomicU32>() }
}

fn atomic_u64(mem: &SharedMemory, addr: u64) -> &AtomicU64 {
    // SAFETY: addr is in bounds and 8-byte aligned; accessed only atomically.
    unsafe { &*mem.data()[addr as usize].get().cast::<AtomicU64>() }
}

async fn guest(engine: Engine, module: Module, memory: SharedMemory, slot: i32, wait: bool) -> Result<()> {
    let mut store = Store::new(&engine, ());
    store.set_epoch_deadline(1);
    store.epoch_deadline_callback(|_| Ok(UpdateDeadline::Yield(1)));
    let mut linker = Linker::new(&engine);
    linker.define(&mut store, "env", "memory", memory)?;
    let instance = linker.instantiate_async(&mut store, &module).await?;
    if wait {
        let f = instance.get_typed_func::<(i32, i64), ()>(&mut store, "wait_then_spin")?;
        Ok(f.call_async(&mut store, (slot, WAIT_NS)).await?)
    } else {
        let f = instance.get_typed_func::<i32, ()>(&mut store, "spin")?;
        Ok(f.call_async(&mut store, slot).await?)
    }
}

fn run(engine: &Engine, module: &Module, guest1_waits: bool) -> Result<(u64, Duration)> {
    let memory = SharedMemory::new(engine, MemoryType::shared(1, 1)?)?;
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()?;
    let started = Instant::now();
    let mut first_sample = None;
    rt.block_on(async {
        let a = tokio::spawn(guest(engine.clone(), module.clone(), memory.clone(), 0, false));
        let b = tokio::spawn(guest(engine.clone(), module.clone(), memory.clone(), 1, guest1_waits));
        // Sample guest 0's counter from outside the worker to see when it stalls.
        let mut stalled = Duration::ZERO;
        let mut last = 0;
        let sample = Duration::from_millis(5);
        while started.elapsed() < RUN_FOR {
            std::thread::sleep(sample);
            let now = atomic_u64(&memory, COUNTERS_BASE).load(Ordering::SeqCst);
            if now == last && first_sample.is_some() {
                stalled += sample;
            }
            first_sample.get_or_insert(now);
            last = now;
        }
        atomic_u32(&memory, STOP_FLAG_ADDR).store(1, Ordering::SeqCst);
        a.await??;
        b.await??;
        anyhow::Ok(stalled)
    })
    .map(|stalled| (atomic_u64(&memory, COUNTERS_BASE).load(Ordering::SeqCst), stalled))
}

fn main() -> Result<()> {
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

    for (label, waits) in [("baseline (guest 1 spins)", false), ("guest 1 atomic.wait 300ms", true)] {
        let (iters, stalled) = run(&engine, &module, waits)?;
        println!("{label:<28} guest0 iterations={:>6.1}M  guest0 stalled≈{stalled:?}", iters as f64 / 1e6);
    }

    ticking.store(false, Ordering::Relaxed);
    ticker.join().unwrap();
    Ok(())
}
