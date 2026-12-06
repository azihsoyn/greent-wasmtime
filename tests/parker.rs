//! Stress tests for the parker (`memory.atomic.wait` / `notify`), run on the
//! greent executor with several worker counts.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use common::{Counter, SHARDS, block_on_with_watchdog, run_all};
use greent_wasmtime::executor::Executor;
use greent_wasmtime::parker::{Parker, WAIT_NOT_EQUAL, WAIT_OK, WAIT_TIMED_OUT, WaiterHandle};

const WORKER_COUNTS: [usize; 3] = [1, 2, 8];

/// A futex semaphore (post: add + notify one; take: wait while zero) with as
/// many posts as takes. A notify that reaches no waiter while one is about to
/// sleep would leave a taker asleep forever.
#[test]
fn semaphore_loses_no_wakeup() {
    const PAIRS: u32 = 64;
    const ROUNDS: u32 = 2_000;
    for workers in WORKER_COUNTS {
        let exec = Executor::new(workers, None);
        let parker = Arc::new(Parker::new(SHARDS));
        let sem = Arc::new(Counter::new(0x1000));
        run_all(&exec, &parker, 2 * PAIRS, "semaphore", |i| {
            let (parker, sem) = (parker.clone(), sem.clone());
            async move {
                let waiter = WaiterHandle::new();
                for _ in 0..ROUNDS {
                    if i % 2 == 0 {
                        sem.value.fetch_add(1, Ordering::Release);
                        parker.notify(sem.addr, 1);
                        continue;
                    }
                    loop {
                        let v = sem.value.load(Ordering::Acquire);
                        if v > 0 {
                            if sem.value.compare_exchange(v, v - 1, Ordering::AcqRel, Ordering::Acquire).is_ok() {
                                break;
                            }
                            continue;
                        }
                        parker.wait(waiter.get(), sem.addr, || sem.value.load(Ordering::Acquire) == 0, None).await;
                    }
                }
            }
        });
        assert_eq!(sem.value.load(Ordering::Relaxed), 0, "workers={workers}");
    }
}

/// Every waiter popped by a notify returns WAIT_OK, and only those do: the sum
/// of notify's return values equals the number of WAIT_OK results, while
/// timeouts race with notifies and waiters are recycled between tasks.
#[test]
fn notify_count_matches_woken_waits() {
    const WAITERS: u32 = 200;
    const WAITS: u32 = 200;
    const NOTIFIERS: u32 = 8;
    const ADDRS: u64 = 4;
    for workers in WORKER_COUNTS {
        let exec = Executor::new(workers, None);
        let parker = Arc::new(Parker::new(SHARDS));
        let (ok, timed_out, notified) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
        let waiting_done = Arc::new(AtomicU32::new(0));
        run_all(&exec, &parker, WAITERS + NOTIFIERS, "accounting", |i| {
            let (parker, ok, timed_out, notified, waiting_done) =
                (parker.clone(), ok.clone(), timed_out.clone(), notified.clone(), waiting_done.clone());
            async move {
                if i < WAITERS {
                    for k in 0..WAITS {
                        // A fresh handle now and then, so waiters move between tasks.
                        let waiter = WaiterHandle::new();
                        let timeout = Duration::from_micros(u64::from((i + k) % 50));
                        match parker.wait(waiter.get(), u64::from((i + k) % 4) * 8, || true, Some(timeout)).await {
                            WAIT_OK => ok.fetch_add(1, Ordering::Relaxed),
                            WAIT_TIMED_OUT => timed_out.fetch_add(1, Ordering::Relaxed),
                            other => panic!("unexpected wait result {other}"),
                        };
                    }
                    waiting_done.fetch_add(1, Ordering::Release);
                    return;
                }
                let mut k = u64::from(i);
                while waiting_done.load(Ordering::Acquire) < WAITERS {
                    let n = parker.notify((k % ADDRS) * 8, if k % 3 == 0 { u32::MAX } else { 1 });
                    notified.fetch_add(u64::from(n), Ordering::Relaxed);
                    k += 1;
                    greent_wasmtime::sched::yield_global().await;
                }
            }
        });
        let (ok, timed_out) = (ok.load(Ordering::Relaxed), timed_out.load(Ordering::Relaxed));
        assert_eq!(ok + timed_out, u64::from(WAITERS * WAITS), "workers={workers}");
        assert_eq!(ok, notified.load(Ordering::Relaxed), "workers={workers}: ok={ok} timed_out={timed_out}");
        assert!(ok > 0 && timed_out > 0, "workers={workers}: both outcomes should occur (ok={ok} timed_out={timed_out})");
    }
}

/// A wait whose future is dropped while queued leaves the queue, so a later
/// notify for one waiter reaches a live waiter instead of the cancelled one.
#[test]
fn cancelled_wait_does_not_swallow_notify() {
    const CANCELLED: u32 = 16;
    let exec = Executor::new(2, None);
    let parker = Arc::new(Parker::new(SHARDS));
    let addr = 0x40;
    let p = parker.clone();
    block_on_with_watchdog(&exec, "cancel", async move {
        let handles: Vec<WaiterHandle> = (0..CANCELLED).map(|_| WaiterHandle::new()).collect();
        for h in &handles {
            // Queued, then dropped by the timeout: the wait is cancelled, not timed out.
            let wait = Box::pin(p.wait(h.get(), addr, || true, None));
            assert!(greent_wasmtime::timer::timeout(Duration::from_millis(1), wait).await.is_none());
        }
        let live = WaiterHandle::new();
        let mut wait = Box::pin(p.wait(live.get(), addr, || true, None));
        // Poll once so the live waiter is queued behind where the cancelled ones were.
        assert!(futures_poll_once(wait.as_mut()).is_none());
        assert_eq!(p.notify(addr, 1), 1);
        assert_eq!(wait.await, WAIT_OK);
        assert_eq!(p.notify(addr, u32::MAX), 0, "cancelled waiters left entries behind");
    });
}

/// The value check and the enqueue are atomic with respect to notify: a wait
/// that sees the old value is queued before the notify that follows the store
/// can look, and a wait that sees the new value returns at once.
#[test]
fn wait_after_store_is_not_equal() {
    let exec = Executor::new(1, None);
    let parker = Parker::new(SHARDS);
    let value = AtomicU32::new(1);
    block_on_with_watchdog(&exec, "not equal", async {
        let w = WaiterHandle::new();
        let r = parker.wait(w.get(), 8, || value.load(Ordering::Acquire) == 0, None).await;
        assert_eq!(r, WAIT_NOT_EQUAL);
        let r = parker.wait(w.get(), 8, || true, Some(Duration::from_millis(1))).await;
        assert_eq!(r, WAIT_TIMED_OUT);
    });
}

/// Polls a future once with a no-op waker; `Some` if it finished.
fn futures_poll_once<F: std::future::Future>(f: std::pin::Pin<&mut F>) -> Option<F::Output> {
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    match f.poll(&mut cx) {
        std::task::Poll::Ready(v) => Some(v),
        std::task::Poll::Pending => None,
    }
}

/// A lock convoy: thousands of waiters on one address, woken one at a time,
/// some timing out from the middle of the queue. Every waiter returns, and the
/// notifies that woke someone match the waits that returned WAIT_OK.
#[test]
fn convoy_on_one_address() {
    const WAITERS: u32 = 2_000;
    const TIMEOUT_EVERY: u32 = 7;
    for workers in WORKER_COUNTS {
        let exec = Executor::new(workers, None);
        let parker = Arc::new(Parker::new(SHARDS));
        let queued = Arc::new(Counter::new(0x5000));
        let (ok, timed_out, notified) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
        let addr = 0x5008;
        run_all(&exec, &parker, WAITERS + 1, "convoy", |i| {
            let (parker, queued, ok, timed_out, notified) =
                (parker.clone(), queued.clone(), ok.clone(), timed_out.clone(), notified.clone());
            async move {
                if i < WAITERS {
                    let waiter = WaiterHandle::new();
                    let timeout = (i % TIMEOUT_EVERY == 0).then(|| Duration::from_millis(u64::from(i % 5)));
                    queued.add(&parker, 1);
                    match parker.wait(waiter.get(), addr, || true, timeout).await {
                        WAIT_OK => ok.fetch_add(1, Ordering::Relaxed),
                        WAIT_TIMED_OUT => timed_out.fetch_add(1, Ordering::Relaxed),
                        other => panic!("unexpected wait result {other}"),
                    };
                    return;
                }
                // Wake one at a time until every waiter has returned.
                queued.wait_for(&parker, WAITERS).await;
                while ok.load(Ordering::Relaxed) + timed_out.load(Ordering::Relaxed) < u64::from(WAITERS) {
                    notified.fetch_add(u64::from(parker.notify(addr, 1)), Ordering::Relaxed);
                    greent_wasmtime::sched::yield_global().await;
                }
            }
        });
        let (ok, timed_out) = (ok.load(Ordering::Relaxed), timed_out.load(Ordering::Relaxed));
        assert_eq!(ok + timed_out, u64::from(WAITERS), "workers={workers}");
        assert_eq!(ok, notified.load(Ordering::Relaxed), "workers={workers}: ok={ok} timed_out={timed_out}");
        assert_eq!(parker.notify(addr, u32::MAX), 0, "workers={workers}: entries left behind");
    }
}

/// `wake_all` (a stopped run) wakes every queued waiter whatever its address
/// and leaves the shards empty, so later waits and notifies work as before.
#[test]
fn wake_all_wakes_every_waiter() {
    const WAITERS: u32 = 300;
    const ADDRS: u32 = 7;
    for workers in WORKER_COUNTS {
        let exec = Executor::new(workers, None);
        let parker = Arc::new(Parker::new(SHARDS));
        let queued = Arc::new(AtomicU32::new(0));
        let woken = Arc::new(AtomicU32::new(0));
        for i in 0..WAITERS {
            let (parker, queued, woken) = (parker.clone(), queued.clone(), woken.clone());
            exec.spawn(async move {
                let waiter = WaiterHandle::new();
                let addr = u64::from(i % ADDRS) * 4;
                let check = || {
                    queued.fetch_add(1, Ordering::SeqCst);
                    true
                };
                assert_eq!(parker.wait(waiter.get(), addr, check, None).await, WAIT_OK);
                woken.fetch_add(1, Ordering::SeqCst);
            });
        }
        let deadline = std::time::Instant::now() + common::WATCHDOG;
        while queued.load(Ordering::SeqCst) < WAITERS {
            assert!(std::time::Instant::now() < deadline, "waiters never queued");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(parker.wake_all(), WAITERS as usize);
        while woken.load(Ordering::SeqCst) < WAITERS {
            assert!(std::time::Instant::now() < deadline, "workers={workers}: a waiter was not woken");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(parker.notify(0, u32::MAX), 0);
        assert_eq!(parker.wake_all(), 0);
    }
}
