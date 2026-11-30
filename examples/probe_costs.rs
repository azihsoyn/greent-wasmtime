//! Per-operation cost of the pieces a green-thread park is made of, on one tokio worker.
//!
//! Prints ns per iteration for: an empty wasm loop, a sync host call, an async
//! host call that is immediately ready, an async host call that suspends the
//! fiber once (a future that wakes itself and returns Pending once), the same
//! self-waking future in plain tokio, and a oneshot channel create/send/recv.
//! (tokio::task::yield_now is not used: with no other runnable task it parks the
//! worker and polls the I/O driver, which a busy runtime never does.)

use std::future::Future;
use std::hint::black_box;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Instant;

use wasmtime::{Config, Engine, Linker, Module, Store};

const ITERS: u32 = 2_000_000;
const ROUNDS: usize = 5;

const GUEST_WAT: &str = r#"
(module
  (import "h" "noop" (func $noop))
  (import "h" "ready" (func $ready))
  (import "h" "yield" (func $yield))
  (func (export "empty") (param $n i32)
    (loop $l (br_if $l (local.tee $n (i32.sub (local.get $n) (i32.const 1))))))
  (func (export "noop") (param $n i32)
    (loop $l (call $noop) (br_if $l (local.tee $n (i32.sub (local.get $n) (i32.const 1))))))
  (func (export "ready") (param $n i32)
    (loop $l (call $ready) (br_if $l (local.tee $n (i32.sub (local.get $n) (i32.const 1))))))
  (func (export "yield") (param $n i32)
    (loop $l (call $yield) (br_if $l (local.tee $n (i32.sub (local.get $n) (i32.const 1)))))))
"#;

/// Returns Pending once after waking itself, so the task is re-queued without parking the worker.
struct SelfWake(bool);

impl Future for SelfWake {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            return Poll::Ready(());
        }
        self.0 = true;
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

fn median_ns(mut samples: Vec<f64>) -> f64 {
    samples.sort_by(f64::total_cmp);
    samples[samples.len() / 2]
}

fn main() -> wasmtime::Result<()> {
    let mut config = Config::new();
    // Same compile-time settings as greent, so the epoch checks are in the loop.
    config.wasm_threads(true).shared_memory(true).epoch_interruption(true);
    let engine = Engine::new(&config)?;
    let module = Module::new(&engine, GUEST_WAT)?;

    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build()?;
    rt.block_on(async {
        tokio::spawn(async move {
            let mut linker = Linker::new(&engine);
            linker.func_wrap("h", "noop", || {})?;
            linker.func_wrap_async("h", "ready", |_, (): ()| Box::new(async {}))?;
            linker.func_wrap_async("h", "yield", |_, (): ()| Box::new(SelfWake(false)))?;
            let mut store = Store::new(&engine, ());
            store.set_epoch_deadline(u64::MAX / 2);
            let instance = linker.instantiate_async(&mut store, &module).await?;

            for name in ["empty", "noop", "ready", "yield"] {
                let f = instance.get_typed_func::<i32, ()>(&mut store, name)?;
                let mut samples = Vec::new();
                for _ in 0..ROUNDS {
                    let t = Instant::now();
                    f.call_async(&mut store, ITERS as i32).await?;
                    samples.push(t.elapsed().as_nanos() as f64 / f64::from(ITERS));
                }
                println!("wasm {name:<6} {:>7.1} ns/iter", median_ns(samples));
            }

            let mut samples = Vec::new();
            for _ in 0..ROUNDS {
                let t = Instant::now();
                for _ in 0..ITERS {
                    SelfWake(false).await;
                }
                samples.push(t.elapsed().as_nanos() as f64 / f64::from(ITERS));
            }
            println!("tokio selfwake   {:>7.1} ns/iter", median_ns(samples));

            let mut samples = Vec::new();
            for _ in 0..ROUNDS {
                let t = Instant::now();
                for i in 0..ITERS {
                    let (tx, rx) = tokio::sync::oneshot::channel::<u32>();
                    tx.send(i).unwrap();
                    black_box(rx.await.unwrap());
                }
                samples.push(t.elapsed().as_nanos() as f64 / f64::from(ITERS));
            }
            println!("oneshot round    {:>7.1} ns/iter", median_ns(samples));
            wasmtime::Result::Ok(())
        })
        .await
        .expect("probe task panicked")
    })
}
