//! Stress tests for the greent executor: wakes from workers and from outside
//! threads, yields through the global queue, and work stealing.

mod common;

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use common::{Counter, SHARDS, block_on_with_watchdog, run_all};
use greent_wasmtime::executor::Executor;
use greent_wasmtime::parker::Parker;

const WORKER_COUNTS: [usize; 4] = [1, 2, 4, 16];
/// How long the busy task in `task_woken_by_a_busy_task_runs` waits.
const BUSY_LIMIT: Duration = Duration::from_secs(5);

/// Fails if the wrapped future is ever polled by two workers at once.
struct Exclusive<F> {
    polling: AtomicBool,
    inner: F,
}

impl<F: Future + Unpin> Future for Exclusive<F> {
    type Output = F::Output;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
        assert!(!self.polling.swap(true, Ordering::AcqRel), "task polled twice at once");
        let r = Pin::new(&mut self.inner).poll(cx);
        self.polling.store(false, Ordering::Release);
        r
    }
}

fn exclusive<F: Future + Send + 'static>(f: F) -> Exclusive<Pin<Box<dyn Future<Output = F::Output> + Send>>> {
    Exclusive { polling: AtomicBool::new(false), inner: Box::pin(f) }
}

/// Wakes itself once per poll, alternating between a plain self-wake (local
/// queue) and a yield through the global queue.
struct Bounce {
    left: u32,
}

impl Future for Bounce {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.left == 0 {
            return Poll::Ready(());
        }
        self.left -= 1;
        if self.left % 2 == 0 && greent_wasmtime::executor::yield_to_global() {
            cx.waker().wake_by_ref();
        } else {
            cx.waker().wake_by_ref();
        }
        Poll::Pending
    }
}

#[test]
fn self_wakes_and_global_yields_finish() {
    const TASKS: u32 = 2_000;
    const BOUNCES: u32 = 200;
    for workers in WORKER_COUNTS {
        let exec = Executor::new(workers, None);
        let parker = Arc::new(Parker::new(SHARDS));
        run_all(&exec, &parker, TASKS, "bounce", |_| exclusive(Bounce { left: BOUNCES }));
    }
}

/// A chain of tasks where each one waits for its predecessor and then wakes
/// its successor from inside its own poll (the runnext path), around a ring.
#[test]
fn wake_chains_around_a_ring() {
    const RING: u32 = 100;
    const LAPS: u32 = 300;
    for workers in WORKER_COUNTS {
        let exec = Executor::new(workers, None);
        let parker = Arc::new(Parker::new(SHARDS));
        let turn = Arc::new(Counter::new(0x2000));
        run_all(&exec, &parker, RING, "ring", |i| {
            let (parker, turn) = (parker.clone(), turn.clone());
            exclusive(async move {
                for lap in 0..LAPS {
                    turn.wait_for(&parker, lap * RING + i).await;
                    turn.add(&parker, 1);
                }
            })
        });
        assert_eq!(turn.value.load(Ordering::Relaxed), RING * LAPS);
    }
}

/// A future woken only by a waker that a plain OS thread holds.
struct External {
    slot: Arc<Mutex<(bool, Option<Waker>)>>,
}

impl Future for External {
    type Output = ();
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let mut s = self.slot.lock().unwrap();
        if s.0 {
            return Poll::Ready(());
        }
        s.1 = Some(cx.waker().clone());
        Poll::Pending
    }
}

/// Wakes from threads that are not workers go through the global queue and
/// must reach a sleeping worker.
#[test]
fn wakes_from_outside_threads_arrive() {
    const TASKS: usize = 500;
    const ROUNDS: u32 = 20;
    for workers in WORKER_COUNTS {
        let exec = Executor::new(workers, None);
        let parker = Arc::new(Parker::new(SHARDS));
        let slots: Vec<_> = (0..TASKS).map(|_| Arc::new(Mutex::new((false, None::<Waker>)))).collect();
        let stop = Arc::new(AtomicBool::new(false));
        let wakers: Vec<_> = slots
            .chunks(TASKS / 4)
            .map(|chunk| {
                let (chunk, stop) = (chunk.to_vec(), stop.clone());
                std::thread::spawn(move || {
                    while !stop.load(Ordering::Acquire) {
                        for s in &chunk {
                            let mut s = s.lock().unwrap();
                            s.0 = true;
                            if let Some(w) = s.1.take() {
                                w.wake();
                            }
                        }
                        std::thread::yield_now();
                    }
                })
            })
            .collect();
        let slots = Arc::new(slots);
        run_all(&exec, &parker, TASKS as u32, "outside wakes", |i| {
            let slots = slots.clone();
            exclusive(async move {
                let slot = slots[i as usize].clone();
                for _ in 0..ROUNDS {
                    External { slot: slot.clone() }.await;
                    slot.lock().unwrap().0 = false;
                }
            })
        });
        stop.store(true, Ordering::Release);
        wakers.into_iter().for_each(|t| t.join().unwrap());
    }
}

/// A task that keeps running after waking another one: the woken task must not
/// wait for the waker to stop (it sits in the waker's runnext slot, which an
/// idle worker has to steal). Nothing preempts the spinning task here.
#[test]
fn task_woken_by_a_busy_task_runs() {
    for workers in [2, 4] {
        let exec = Executor::new(workers, None);
        let parker = Arc::new(Parker::new(SHARDS));
        let started = Arc::new(Counter::new(0x3000));
        let ran = Arc::new(AtomicBool::new(false));
        let timed_out = Arc::new(AtomicBool::new(false));
        let (p, s, r) = (parker.clone(), started.clone(), ran.clone());
        // Waits until the spinner below exists, then marks that it ran.
        exec.spawn(async move {
            s.wait_for(&p, 1).await;
            r.store(true, Ordering::Release);
        });
        let (p, s, r, t) = (parker.clone(), started.clone(), ran.clone(), timed_out.clone());
        let done = Arc::new(Counter::new(0x3008));
        let d = done.clone();
        exec.spawn(async move {
            // Wakes the waiter from inside this poll, then never yields.
            s.add(&p, 1);
            let deadline = Instant::now() + BUSY_LIMIT;
            while !r.load(Ordering::Acquire) {
                if Instant::now() > deadline {
                    t.store(true, Ordering::Release);
                    break;
                }
                std::hint::spin_loop();
            }
            d.add(&p, 1);
        });
        block_on_with_watchdog(&exec, "busy waker", done.wait_for(&parker, 1));
        assert!(!timed_out.load(Ordering::Acquire), "workers={workers}: the woken task never ran while its waker was busy");
    }
}

/// With deferred wakes, a task spawned by one that then runs on without
/// yielding still runs on another worker: `tick` wakes a sleeper for it.
/// Each round lets the workers fall asleep first, so no spinner steals it.
#[test]
fn deferred_wake_is_sent_by_tick() {
    for workers in [2, 4] {
        let exec = Executor::new(workers, None);
        exec.defer_wakes();
        let ticking = Arc::new(AtomicBool::new(true));
        let ticker = {
            let (exec, ticking) = (exec.clone(), ticking.clone());
            std::thread::spawn(move || {
                while ticking.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(1));
                    exec.tick();
                }
            })
        };
        let parker = Arc::new(Parker::new(SHARDS));
        for round in 0..20u64 {
            std::thread::sleep(Duration::from_millis(5));
            let ran = Arc::new(AtomicBool::new(false));
            let timed_out = Arc::new(AtomicBool::new(false));
            let done = Arc::new(Counter::new(0x5000 + round * 8));
            let (spawner, r, t, d, p) = (exec.clone(), ran.clone(), timed_out.clone(), done.clone(), parker.clone());
            exec.spawn(async move {
                let child = r.clone();
                spawner.spawn(async move { child.store(true, Ordering::Release) });
                // Never yields: only another worker can run the child.
                let deadline = Instant::now() + BUSY_LIMIT;
                while !r.load(Ordering::Acquire) {
                    if Instant::now() > deadline {
                        t.store(true, Ordering::Release);
                        break;
                    }
                    std::hint::spin_loop();
                }
                d.add(&p, 1);
            });
            block_on_with_watchdog(&exec, "deferred wake", done.wait_for(&parker, 1));
            assert!(!timed_out.load(Ordering::Acquire), "workers={workers} round={round}: the spawned task never ran");
        }
        ticking.store(false, Ordering::Relaxed);
        ticker.join().unwrap();
    }
}

/// Many tasks spawned from inside tasks (as `thread-spawn` does) spread over
/// the workers and all finish.
#[test]
fn spawns_from_tasks_finish() {
    const PARENTS: u32 = 50;
    const CHILDREN: u32 = 100;
    for workers in WORKER_COUNTS {
        let exec = Executor::new(workers, None);
        let parker = Arc::new(Parker::new(SHARDS));
        let children_done = Arc::new(Counter::new(0x4000));
        let sum = Arc::new(AtomicU64::new(0));
        let spawner = exec.clone();
        run_all(&exec, &parker, PARENTS, "spawns", |i| {
            let (exec, parker, children_done, sum) = (spawner.clone(), parker.clone(), children_done.clone(), sum.clone());
            exclusive(async move {
                for k in 0..CHILDREN {
                    let (parker, children_done, sum) = (parker.clone(), children_done.clone(), sum.clone());
                    exec.spawn(exclusive(async move {
                        Bounce { left: k % 5 }.await;
                        sum.fetch_add(u64::from(i * CHILDREN + k), Ordering::Relaxed);
                        children_done.add(&parker, 1);
                    }));
                }
            })
        });
        block_on_with_watchdog(&exec, "children", children_done.wait_for(&parker, PARENTS * CHILDREN));
        let n = u64::from(PARENTS * CHILDREN);
        assert_eq!(sum.load(Ordering::Relaxed), n * (n - 1) / 2, "workers={workers}");
    }
}

/// Counts drops, to check that finished futures are dropped exactly once when
/// their tasks and blocks are reused.
struct Dropped(Arc<AtomicU64>);

impl Drop for Dropped {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

/// Spawns from tasks with futures of three sizes, so spare blocks of one size
/// are not handed to another, and spare tasks are reused across them.
#[test]
fn reused_tasks_and_future_blocks_run_and_drop_each_future_once() {
    const PARENTS: u32 = 20;
    const CHILDREN: u32 = 300;
    for workers in WORKER_COUNTS {
        let exec = Executor::new(workers, None);
        let parker = Arc::new(Parker::new(SHARDS));
        let done = Arc::new(Counter::new(0x4001));
        let sum = Arc::new(AtomicU64::new(0));
        let drops = Arc::new(AtomicU64::new(0));
        let spawner = exec.clone();
        run_all(&exec, &parker, PARENTS, "parents", |i| {
            let (exec, parker, done, sum, drops) = (spawner.clone(), parker.clone(), done.clone(), sum.clone(), drops.clone());
            exclusive(async move {
                for k in 0..CHILDREN {
                    let (parker, done, sum) = (parker.clone(), done.clone(), sum.clone());
                    let guard = Dropped(drops.clone());
                    let v = u64::from(i * CHILDREN + k);
                    match k % 3 {
                        0 => exec.spawn(async move {
                            let _guard = guard;
                            sum.fetch_add(v, Ordering::Relaxed);
                            done.add(&parker, 1);
                        }),
                        1 => exec.spawn(async move {
                            let _guard = guard;
                            let pad = [v; 16];
                            Bounce { left: 2 }.await;
                            sum.fetch_add(pad.iter().sum::<u64>() / 16, Ordering::Relaxed);
                            done.add(&parker, 1);
                        }),
                        _ => exec.spawn(async move {
                            let _guard = guard;
                            let pad = [v; 64];
                            Bounce { left: 1 }.await;
                            sum.fetch_add(pad[63], Ordering::Relaxed);
                            done.add(&parker, 1);
                        }),
                    }
                }
            })
        });
        block_on_with_watchdog(&exec, "children", done.wait_for(&parker, PARENTS * CHILDREN));
        let n = u64::from(PARENTS * CHILDREN);
        assert_eq!(sum.load(Ordering::Relaxed), n * (n - 1) / 2, "workers={workers}");
        // A child counts itself done before its future is dropped.
        let deadline = Instant::now() + Duration::from_secs(5);
        while drops.load(Ordering::Relaxed) < n && Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert_eq!(drops.load(Ordering::Relaxed), n, "workers={workers}");
    }
}

/// Sleeps through the timer thread: wakes that come from outside every worker
/// while all of them may be asleep.
#[test]
fn timer_wakes_reach_sleeping_workers() {
    const TASKS: u32 = 300;
    for workers in WORKER_COUNTS {
        let exec = Executor::new(workers, None);
        let parker = Arc::new(Parker::new(SHARDS));
        let woke = Arc::new(AtomicU32::new(0));
        run_all(&exec, &parker, TASKS, "timer", |i| {
            let woke = woke.clone();
            exclusive(async move {
                for k in 0..5 {
                    greent_wasmtime::timer::sleep(Duration::from_micros(u64::from((i * 7 + k) % 500))).await;
                }
                woke.fetch_add(1, Ordering::Relaxed);
            })
        });
        assert_eq!(woke.load(Ordering::Relaxed), TASKS);
    }
}

/// Ping-pong between an OS thread and a task: every round the task's worker
/// runs out of work and goes to sleep just as the OS thread's wake arrives,
/// which exercises the window between a worker registering as idle and
/// parking (a wake lost there leaves the task asleep for good).
#[test]
fn pingpong_with_an_outside_thread() {
    const ROUNDS: u32 = 100_000;
    for workers in [1, 2] {
        let exec = Executor::new(workers, None);
        let parker = Arc::new(Parker::new(SHARDS));
        let slot = Arc::new(Mutex::new((false, None::<Waker>)));
        let ping = Arc::new((Mutex::new(0u32), std::sync::Condvar::new()));
        let (s, p) = (slot.clone(), ping.clone());
        let ponger = std::thread::spawn(move || {
            for round in 1..=ROUNDS {
                let mut seen = p.0.lock().unwrap();
                while *seen < round {
                    seen = p.1.wait(seen).unwrap();
                }
                drop(seen);
                let mut s = s.lock().unwrap();
                s.0 = true;
                if let Some(w) = s.1.take() {
                    w.wake();
                }
            }
        });
        run_all(&exec, &parker, 1, "pingpong with an OS thread", |_| {
            let (slot, ping) = (slot.clone(), ping.clone());
            async move {
                for round in 1..=ROUNDS {
                    *ping.0.lock().unwrap() = round;
                    ping.1.notify_one();
                    External { slot: slot.clone() }.await;
                    slot.lock().unwrap().0 = false;
                }
            }
        });
        ponger.join().unwrap();
    }
}

/// `shutdown` ends the workers once they find no task; tasks queued before it
/// still run.
#[test]
fn shutdown_ends_the_workers_after_queued_tasks() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};
    let ex = greent_wasmtime::executor::Executor::new(3, Some(Duration::from_millis(5)));
    let deadline = Instant::now() + Duration::from_secs(3);
    while ex.live_workers() < 3 {
        assert!(Instant::now() < deadline, "workers did not start");
        std::thread::sleep(Duration::from_millis(1));
    }
    let ran = std::sync::Arc::new(AtomicUsize::new(0));
    for _ in 0..100 {
        let ran = ran.clone();
        ex.spawn(async move {
            ran.fetch_add(1, Ordering::SeqCst);
        });
    }
    ex.shutdown();
    let deadline = Instant::now() + Duration::from_secs(3);
    while ex.live_workers() > 0 {
        assert!(Instant::now() < deadline, "{} workers still running", ex.live_workers());
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(ran.load(Ordering::SeqCst), 100);
}

/// Shutting down right after creating, before the workers have started.
#[test]
fn shutdown_before_the_workers_start() {
    for _ in 0..200 {
        let ex = Executor::new(4, None);
        ex.shutdown();
    }
}

/// An executor made for a program that may have no threads starts its own with
/// the first spawn, once, however many threads spawn together.
#[test]
fn threads_start_with_the_first_spawn() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};
    let started = Arc::new(AtomicUsize::new(0));
    let hook = started.clone();
    let on_start = Box::new(move |ex: Arc<Executor>| {
        assert_eq!(ex.workers(), 3);
        hook.fetch_add(1, Ordering::SeqCst);
    });
    let ex = Executor::on_demand(3, None, Some(on_start));
    assert_eq!(ex.block_on(async { 7 }), 7);
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!((ex.live_workers(), started.load(Ordering::SeqCst)), (0, 0));
    let ran = Arc::new(AtomicUsize::new(0));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                for _ in 0..100 {
                    let ran = ran.clone();
                    ex.spawn(async move {
                        ran.fetch_add(1, Ordering::SeqCst);
                    });
                }
            });
        }
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while ran.load(Ordering::SeqCst) < 400 || ex.live_workers() < 3 {
        assert!(Instant::now() < deadline, "{} tasks ran", ran.load(Ordering::SeqCst));
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(started.load(Ordering::SeqCst), 1);
    ex.shutdown();
}
