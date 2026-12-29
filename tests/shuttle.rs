//! Concurrency checks of the scheduler's lock-free protocols with shuttle.
//! The protocol files are compiled here as they are, against shuttle's
//! types (`shuttle_support/sync.rs`). shuttle runs each test body under many
//! random and PCT schedules; a thread that blocks forever fails the test.
//! It assumes sequential consistency, so it finds interleaving bugs, not
//! memory-ordering bugs.

#[path = "shuttle_support/sync.rs"]
mod sync;

#[allow(dead_code)]
#[path = "../src/idle.rs"]
mod idle;
#[allow(dead_code)]
#[path = "../src/runnext.rs"]
mod runnext;
#[allow(dead_code)]
#[path = "../src/saved_stack.rs"]
mod saved_stack;
#[allow(dead_code)]
#[path = "../src/task_state.rs"]
mod task_state;
#[allow(dead_code)]
#[path = "../src/waiter.rs"]
mod waiter;

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Wake, Waker};

use shuttle::sync::Mutex;
use shuttle::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use shuttle::thread;

const RANDOM_ITERATIONS: usize = 20_000;
const PCT_ITERATIONS: usize = 20_000;
const PCT_DEPTH: usize = 3;

/// Random schedules, then PCT schedules (which find bugs that need a few
/// specific preemptions with high probability).
fn check(f: impl Fn() + Send + Sync + Clone + 'static) {
    shuttle::check_random(f.clone(), RANDOM_ITERATIONS);
    shuttle::check_pct(f, PCT_ITERATIONS, PCT_DEPTH);
}

/// A waker that counts its wakes.
struct CountingWaker(AtomicUsize);

impl Wake for CountingWaker {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn counting_waker() -> (Arc<CountingWaker>, Waker) {
    let c = Arc::new(CountingWaker(AtomicUsize::new(0)));
    (c.clone(), Waker::from(c))
}

// ---- waiter ----

/// A wait that returns Pending is always woken: the notifier either sees the
/// registered waker or the waiter sees the flag.
#[test]
fn waiter_pending_wait_is_woken() {
    check(|| {
        let w = Arc::new(waiter::Waiter::new());
        let notifier = {
            let w = w.clone();
            thread::spawn(move || w.wake())
        };
        let (count, waker) = counting_waker();
        let mut fut = pin!(w.notified());
        let first = fut.as_mut().poll(&mut Context::from_waker(&waker));
        notifier.join().unwrap();
        if first.is_pending() {
            assert_eq!(count.0.load(Ordering::SeqCst), 1, "pending wait was never woken");
        }
        assert!(fut.as_mut().poll(&mut Context::from_waker(&waker)).is_ready());
    });
}

/// The waiter switches to a new waker between polls (the task moved): the
/// wake goes to the new waker or the second poll sees the flag.
#[test]
fn waiter_new_waker_is_woken() {
    check(|| {
        let w = Arc::new(waiter::Waiter::new());
        let (_, old) = counting_waker();
        let (count, new) = counting_waker();
        let mut fut = pin!(w.notified());
        assert!(fut.as_mut().poll(&mut Context::from_waker(&old)).is_pending());
        let notifier = {
            let w = w.clone();
            thread::spawn(move || w.wake())
        };
        let second = fut.as_mut().poll(&mut Context::from_waker(&new));
        notifier.join().unwrap();
        if second.is_pending() {
            assert_eq!(count.0.load(Ordering::SeqCst), 1, "the new waker was never woken");
        }
    });
}

// ---- runnext ----

/// The owner puts two tasks (the second displaces the first) and takes; a
/// thief steals. Every task comes out exactly once.
#[test]
fn runnext_each_task_comes_out_once() {
    check(|| {
        let slot = Arc::new(runnext::RunNext::<usize>::default());
        let thief = {
            let slot = slot.clone();
            thread::spawn(move || slot.steal(runnext::RUNNEXT_GRACE).map(|t| *t))
        };
        let mut got = Vec::new();
        got.extend(slot.put(Arc::new(1)).map(|t| *t));
        got.extend(slot.put(Arc::new(2)).map(|t| *t));
        got.extend(slot.take().map(|t| *t));
        got.extend(thief.join().unwrap());
        got.sort();
        assert_eq!(got, [1, 2]);
    });
}

/// The owner's handoff path: take the task, decide it cannot be handed to,
/// put it back; a thief stealing meanwhile must not get it twice.
#[test]
fn runnext_take_and_put_back_races_a_thief() {
    check(|| {
        let slot = Arc::new(runnext::RunNext::<usize>::default());
        slot.put(Arc::new(7));
        let thief = {
            let slot = slot.clone();
            thread::spawn(move || slot.steal(runnext::RUNNEXT_GRACE).map(|t| *t))
        };
        let mut got = Vec::new();
        if let Some(t) = slot.take() {
            assert!(slot.put(t).is_none(), "only the owner puts, so the slot is empty");
        }
        got.extend(slot.take().map(|t| *t));
        got.extend(thief.join().unwrap());
        assert_eq!(got, [7]);
    });
}

// ---- idle: workers looking for work, sleeping and waking ----

/// Tokens in a queue that workers take; a worker that takes one is done.
struct Tokens(Mutex<usize>);

impl Tokens {
    fn take(&self) -> Option<()> {
        let mut n = self.0.lock().unwrap();
        (*n > 0).then(|| *n -= 1)
    }
    fn any(&self) -> bool {
        *self.0.lock().unwrap() > 0
    }
    fn push(&self) {
        *self.0.lock().unwrap() += 1;
    }
}

struct NoEvents;
impl idle::Events for NoEvents {}

/// Worker `id` runs the real worker loop until it takes one token, then calls
/// `then`. With `stolen`, the tokens sit in another worker's queue: only a
/// spinner takes one.
fn worker(
    id: usize,
    idle: Arc<idle::Idle>,
    tokens: Arc<Tokens>,
    stolen: bool,
    then: impl FnOnce() + Send + 'static,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        idle.register(id);
        let mut spinning = false;
        let find = |_: bool, steal: bool| if stolen && !steal { None } else { tokens.take() };
        idle.next_task(id, &mut spinning, 1, find, || tokens.any(), &mut NoEvents);
        then();
    })
}

/// `close` while workers look for work or sleep: each ends (`None`), none
/// sleeps through it, and a token queued before `close` is still taken.
#[test]
fn idle_close_ends_every_worker() {
    check(|| {
        let idle = Arc::new(idle::Idle::new(2));
        let tokens = Arc::new(Tokens(Mutex::new(1)));
        let taken = Arc::new(AtomicUsize::new(0));
        let handles: Vec<_> = (0..2)
            .map(|id| {
                let (idle, tokens, taken) = (idle.clone(), tokens.clone(), taken.clone());
                thread::spawn(move || {
                    idle.register(id);
                    let mut spinning = false;
                    while idle
                        .next_task_or_closed(id, &mut spinning, 1, |_, _| tokens.take(), || tokens.any(), &mut NoEvents)
                        .is_some()
                    {
                        taken.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    }
                })
            })
            .collect();
        idle.close();
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(taken.load(std::sync::atomic::Ordering::SeqCst), 1);
    });
}

/// One worker, work arriving from outside: the worker never sleeps through it.
#[test]
fn idle_one_worker_gets_outside_work() {
    check(|| {
        let idle = Arc::new(idle::Idle::new(1));
        let tokens = Arc::new(Tokens(Mutex::new(0)));
        let w = worker(0, idle.clone(), tokens.clone(), false, || {});
        tokens.push();
        idle.wake_one();
        w.join().unwrap();
    });
}

/// `workers` workers and one token from outside. Each worker that takes a
/// token pushes another one for the next worker, as a running task wakes
/// another task, until every worker has had one.
fn hand_work_on(workers: usize, stolen: bool) {
    check(move || {
        let idle = Arc::new(idle::Idle::new(workers));
        let tokens = Arc::new(Tokens(Mutex::new(0)));
        let served = Arc::new(AtomicUsize::new(0));
        let handles: Vec<_> = (0..workers)
            .map(|id| {
                let (i, t, s) = (idle.clone(), tokens.clone(), served.clone());
                worker(id, idle.clone(), tokens.clone(), stolen, move || {
                    if s.fetch_add(1, Ordering::SeqCst) + 1 < workers {
                        t.push();
                        i.wake_one();
                    }
                })
            })
            .collect();
        tokens.push();
        idle.wake_one();
        handles.into_iter().for_each(|h| h.join().unwrap());
    });
}

#[test]
fn idle_two_workers_hand_work_on() {
    hand_work_on(2, false);
}

#[test]
fn idle_three_workers_hand_work_on() {
    hand_work_on(3, false);
}

/// Work only a spinner may take: a worker that does not spin can sleep while
/// it is queued, and the spinners must still take every token.
#[test]
fn idle_two_workers_hand_stolen_work_on() {
    hand_work_on(2, true);
}

#[test]
fn idle_three_workers_hand_stolen_work_on() {
    hand_work_on(3, true);
}

// ---- task state ----

/// A worker runs the task from a queue, a waker wakes it, and the compactor
/// takes it while idle. The task is never queued twice, its fiber stack is
/// only touched by one owner at a time, and the wake is never lost: once
/// everything settles, the task has been polled after the wake.
#[test]
fn task_state_wake_is_never_lost() {
    check(|| {
        let state = Arc::new(task_state::TaskState::scheduled());
        let stack_owned = Arc::new(AtomicBool::new(false));
        let queued = Arc::new(AtomicUsize::new(1));
        let event = Arc::new(AtomicUsize::new(0));
        let enqueue = |q: &AtomicUsize| assert_eq!(q.fetch_add(1, Ordering::SeqCst), 0, "queued twice");
        let own = |s: &AtomicBool| assert!(!s.swap(true, Ordering::SeqCst), "stack touched by two owners");
        let release = |s: &AtomicBool| s.store(false, Ordering::SeqCst);

        // One poll: owns the stack, consumes the event, parks.
        let poll = {
            let (state, stack_owned, queued, event) = (state.clone(), stack_owned.clone(), queued.clone(), event.clone());
            move || {
                assert_eq!(queued.fetch_sub(1, Ordering::SeqCst), 1);
                state.run();
                own(&stack_owned);
                event.store(0, Ordering::SeqCst);
                release(&stack_owned);
                if !state.park() {
                    enqueue(&queued);
                }
            }
        };
        let worker = {
            let (poll, queued) = (poll.clone(), queued.clone());
            thread::spawn(move || {
                while queued.load(Ordering::SeqCst) == 1 {
                    poll();
                }
            })
        };
        let waker = {
            let (state, queued, event) = (state.clone(), queued.clone(), event.clone());
            thread::spawn(move || {
                event.store(1, Ordering::SeqCst);
                if state.wake() == task_state::Woken::Schedule {
                    enqueue(&queued);
                }
            })
        };
        let compactor = {
            let (state, stack_owned, queued) = (state.clone(), stack_owned.clone(), queued.clone());
            thread::spawn(move || {
                if state.is_idle() && state.begin_compact() {
                    own(&stack_owned);
                    release(&stack_owned);
                    if !state.end_compact() {
                        enqueue(&queued);
                    }
                }
            })
        };
        worker.join().unwrap();
        waker.join().unwrap();
        compactor.join().unwrap();
        // Whatever is still queued runs now.
        while queued.load(Ordering::SeqCst) == 1 {
            poll();
        }
        assert_eq!(event.load(Ordering::SeqCst), 0, "the wake was lost: no poll after it");
    });
}

// ---- saved stack ----

/// A collection of a shared GC heap starts while the compactor empties a
/// parked stack: once it has taken the saved stack back, the stack is whole
/// and stays so until the collection ends.
#[test]
fn collection_never_reads_an_emptied_stack() {
    check(|| {
        let slot = Arc::new(saved_stack::SavedStack::new());
        let pauses = Arc::new(AtomicUsize::new(0));
        let whole = Arc::new(AtomicBool::new(true));
        let compactor = {
            let (slot, pauses, whole) = (slot.clone(), pauses.clone(), whole.clone());
            thread::spawn(move || {
                slot.save(&pauses, || {
                    whole.store(false, Ordering::SeqCst);
                    Some(())
                });
            })
        };
        pauses.fetch_add(1, Ordering::SeqCst);
        slot.take(|()| whole.store(true, Ordering::SeqCst));
        for _ in 0..2 {
            assert!(whole.load(Ordering::SeqCst), "the collection read an emptied stack");
        }
        pauses.fetch_sub(1, Ordering::SeqCst);
        compactor.join().unwrap();
        // The worker that runs the thread next finds the stack whole too.
        slot.take_settled(|()| whole.store(true, Ordering::SeqCst));
        assert!(whole.load(Ordering::SeqCst), "the thread resumed on an emptied stack");
    });
}
