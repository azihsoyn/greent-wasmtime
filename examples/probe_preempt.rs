//! Probe: can Wasmtime run N guests sharing one SharedMemory as tokio tasks on
//! M worker threads, preempted by epoch interruption, migrating across workers?
//!
//! Guests never call the host; the only way they give up the CPU is the epoch
//! deadline callback returning `UpdateDeadline::Yield`.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::ThreadId;
use std::time::Duration;

use anyhow::Result;
use wasmtime::{Config, Engine, Linker, MemoryType, Module, SharedMemory, Store, UpdateDeadline};

const GUESTS: u32 = 8;
const WORKERS: usize = 2;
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

struct GuestState {
    yields: u64,
    threads: HashSet<ThreadId>,
}

fn atomic_u32(mem: &SharedMemory, addr: u64) -> &AtomicU32 {
    let cell = &mem.data()[addr as usize];
    // SAFETY: addr is in bounds and 4-byte aligned; shared memory is only accessed atomically here.
    unsafe { &*cell.get().cast::<AtomicU32>() }
}

fn atomic_u64(mem: &SharedMemory, addr: u64) -> &AtomicU64 {
    let cell = &mem.data()[addr as usize];
    // SAFETY: addr is in bounds and 8-byte aligned; shared memory is only accessed atomically here.
    unsafe { &*cell.get().cast::<AtomicU64>() }
}

fn main() -> Result<()> {
    let mut config = Config::new();
    config.wasm_threads(true).shared_memory(true).epoch_interruption(true);
    let engine = Engine::new(&config)?;
    let module = Module::new(&engine, GUEST_WAT)?;
    let memory = SharedMemory::new(&engine, MemoryType::shared(1, 1)?)?;

    let ticking = Arc::new(AtomicBool::new(true));
    let ticker = {
        let engine = engine.clone();
        let ticking = ticking.clone();
        std::thread::spawn(move || {
            while ticking.load(Ordering::Relaxed) {
                std::thread::sleep(EPOCH_TICK);
                engine.increment_epoch();
            }
        })
    };

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(WORKERS)
        .enable_all()
        .build()?;

    let results = rt.block_on(async {
        let mut handles = Vec::new();
        for slot in 0..GUESTS {
            let (engine, module, memory) = (engine.clone(), module.clone(), memory.clone());
            handles.push(tokio::spawn(async move {
                let mut store = Store::new(
                    &engine,
                    GuestState { yields: 0, threads: HashSet::new() },
                );
                store.set_epoch_deadline(1);
                store.epoch_deadline_callback(|mut s| {
                    let d = s.data_mut();
                    d.yields += 1;
                    d.threads.insert(std::thread::current().id());
                    Ok(UpdateDeadline::Yield(1))
                });
                
                let mut linker = Linker::new(&engine);
                linker.define(&mut store, "env", "memory", memory)?;
                let instance = linker.instantiate_async(&mut store, &module).await?;
                let spin = instance.get_typed_func::<i32, ()>(&mut store, "spin")?;
                spin.call_async(&mut store, slot as i32).await?;
                anyhow::Ok((slot, store.into_data()))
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

    ticking.store(false, Ordering::Relaxed);
    ticker.join().unwrap();

    println!("guests={GUESTS} workers={WORKERS} run_for={RUN_FOR:?}");
    let mut all_threads = HashSet::new();
    for (slot, st) in &results {
        let count = atomic_u64(&memory, COUNTERS_BASE + u64::from(*slot) * 8).load(Ordering::SeqCst);
        all_threads.extend(st.threads.iter().copied());
        println!(
            "guest {slot}: iterations={count:>12} yields={:>4} os_threads_seen={}",
            st.yields,
            st.threads.len()
        );
    }
    println!("distinct OS threads across all guests: {}", all_threads.len());
    Ok(())
}
