//! Shared helpers: a futex-style counter built on the parker (the way wasi-libc
//! builds its locks on `memory.atomic.wait` / `notify`), and a watchdog so a
//! lost wakeup fails the test instead of hanging it.

#![allow(dead_code)]

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use greent_wasmtime::executor::Executor;
use greent_wasmtime::parker::{Parker, WaiterHandle};

pub const WATCHDOG: Duration = Duration::from_secs(60);
pub const SHARDS: usize = 64;

/// A counter that tasks can wait on until it reaches a value. `addr` is the
/// parker key, as a guest address would be.
pub struct Counter {
    pub value: AtomicU32,
    pub addr: u64,
}

impl Counter {
    pub fn new(addr: u64) -> Self {
        Self { value: AtomicU32::new(0), addr }
    }

    pub fn add(&self, parker: &Parker, n: u32) {
        self.value.fetch_add(n, Ordering::Release);
        parker.notify(self.addr, u32::MAX);
    }

    pub async fn wait_for(&self, parker: &Parker, target: u32) {
        let waiter = WaiterHandle::new();
        loop {
            let seen = self.value.load(Ordering::Acquire);
            if seen >= target {
                return;
            }
            parker.wait(waiter.get(), self.addr, || self.value.load(Ordering::Acquire) == seen, None).await;
        }
    }
}

/// Runs `fut` on the calling thread and fails the test if it does not finish in time.
pub fn block_on_with_watchdog<T>(exec: &Executor, what: &str, fut: impl Future<Output = T>) -> T {
    let out = exec.block_on(greent_wasmtime::timer::timeout(WATCHDOG, Box::pin(fut)));
    out.unwrap_or_else(|| panic!("{what}: not finished after {WATCHDOG:?} (lost wakeup?)"))
}

/// Spawns `n` tasks built by `make(i)` and waits until all of them have finished.
pub fn run_all<F>(exec: &Arc<Executor>, parker: &Arc<Parker>, n: u32, what: &str, make: impl Fn(u32) -> F)
where
    F: Future<Output = ()> + Send + 'static,
{
    let done = Arc::new(Counter::new(u64::MAX));
    for i in 0..n {
        let (fut, done, parker) = (make(i), done.clone(), parker.clone());
        exec.spawn(async move {
            fut.await;
            done.add(&parker, 1);
        });
    }
    block_on_with_watchdog(exec, what, done.wait_for(parker, n));
}
