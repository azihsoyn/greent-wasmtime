//! How workers look for work, spin, sleep and wake each other (Go's
//! `findrunnable` / `wakep` / `resetspinning`). The guarantee: work made
//! visible before `wake_one` is found by some worker, never left queued while
//! every worker sleeps.

use crate::sync::{AtomicBool, AtomicUsize, Mutex, Ordering, ThreadSlot, fence, spin_loop};

#[derive(Default)]
struct Sleeper {
    /// Registered by the worker itself before it can ever go idle.
    thread: ThreadSlot,
    woken: AtomicBool,
}

pub struct Idle {
    sleepers: Box<[Sleeper]>,
    /// Ids of sleeping workers; `idle_count` mirrors its length for a lock-free check.
    idle: Mutex<Vec<usize>>,
    idle_count: AtomicUsize,
    /// Workers currently searching for work (Go's `nmspinning`).
    spinning: AtomicUsize,
    /// Set by `close`: workers that find no task end.
    closed: AtomicBool,
    /// Called with the id of a worker that was just woken: it may wait in
    /// `Events::wait` instead of being parked.
    pub on_wake: std::sync::OnceLock<Box<dyn Fn(usize) + Send + Sync>>,
    /// The worker in `Events::wait`, plus 1: woken only if no other sleeps.
    pub last: AtomicUsize,
}

/// How `Events::wait` ended.
pub enum Wait {
    /// Nothing to wait for but a wake: park the thread.
    Park,
    /// The worker was woken, or the wait ended for no reason.
    Woken,
    /// The worker queued a task for itself meanwhile.
    Found,
}

/// Callbacks for the executor's counters.
pub trait Events {
    /// This worker is about to park.
    fn parking(&mut self) {}
    /// This worker woke a sleeper.
    fn woke_one(&mut self) {}
    /// How often to look for work before sleeping, at most `rounds` times.
    fn spin(&self, rounds: u32) -> u32 {
        rounds
    }
    /// Waits for `woken` in place of parking.
    fn wait(&mut self, _woken: &AtomicBool) -> Wait {
        Wait::Park
    }
}

impl Idle {
    pub fn new(workers: usize) -> Self {
        Self {
            sleepers: (0..workers).map(|_| Sleeper::default()).collect(),
            idle: Mutex::new(Vec::with_capacity(workers)),
            idle_count: AtomicUsize::new(0),
            spinning: AtomicUsize::new(0),
            closed: AtomicBool::new(false),
            on_wake: std::sync::OnceLock::new(),
            last: AtomicUsize::new(0),
        }
    }

    /// Workers that find no task end (`next_task_or_closed` returns None);
    /// sleeping ones are woken to find out. Tasks still queued are run first.
    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        // Every sleeper, listed as idle or about to be: a worker past its
        // check of `closed` finds `woken` set and does not park. A worker
        // that has not started yet (a Program dropped at once) is not parked.
        for s in self.sleepers.iter() {
            // A worker woken from `sleep` takes itself as counted spinning.
            self.spinning.fetch_add(1, Ordering::AcqRel);
            s.woken.store(true, Ordering::Release);
            s.thread.unpark_if_registered();
        }
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    /// Called once by worker `id` on its own thread, before `next_task`.
    pub fn register(&self, id: usize) {
        self.sleepers[id].thread.register_current();
    }

    /// Whether `wake_one` would wake a sleeper now (none spinning, one asleep).
    pub fn would_wake(&self) -> bool {
        self.spinning.load(Ordering::Relaxed) == 0 && self.idle_count.load(Ordering::Relaxed) != 0
    }

    /// How many workers do not sleep.
    pub fn busy(&self) -> usize {
        self.sleepers.len() - self.idle_count.load(Ordering::Relaxed)
    }

    /// Whether no worker is asleep or looking for work.
    pub fn all_busy(&self) -> bool {
        self.spinning.load(Ordering::Relaxed) == 0 && self.idle_count.load(Ordering::Relaxed) == 0
    }

    /// Wakes a sleeper as the new spinner, unless someone is already spinning.
    /// Call after making work visible. True if a sleeper was woken.
    pub fn wake_one(&self) -> bool {
        // Pairs with the fence in `sleep`: either we see the sleeper, or it sees our push.
        fence(Ordering::SeqCst);
        if self.spinning.load(Ordering::Relaxed) != 0 || self.idle_count.load(Ordering::Relaxed) == 0 {
            return false;
        }
        if self.spinning.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Relaxed).is_err() {
            return false;
        }
        let id = {
            let mut idle = self.idle.lock().unwrap();
            let Some(mut id) = idle.pop() else {
                self.spinning.fetch_sub(1, Ordering::AcqRel);
                return false;
            };
            if id + 1 == self.last.load(Ordering::Relaxed) {
                if let Some(other) = idle.last_mut() {
                    std::mem::swap(other, &mut id);
                }
            }
            self.idle_count.store(idle.len(), Ordering::Relaxed);
            id
        };
        let s = &self.sleepers[id];
        s.woken.store(true, Ordering::Release);
        s.thread.unpark();
        if let Some(f) = self.on_wake.get() {
            f(id);
        }
        true
    }

    /// Worker `id`'s loop between tasks: `find(first, steal)` looks for a
    /// task (`first` is false while spinning; only a spinner steals, as in
    /// Go's `findrunnable`), `has_work` says whether any queue
    /// holds a task. Spins up to `spin_rounds` times when allowed, then sleeps
    /// until woken. `spinning` carries over between calls.
    pub fn next_task<T>(
        &self,
        id: usize,
        spinning: &mut bool,
        spin_rounds: u32,
        find: impl FnMut(bool, bool) -> Option<T>,
        has_work: impl Fn() -> bool,
        events: &mut impl Events,
    ) -> T {
        self.next_task_or_closed(id, spinning, spin_rounds, find, has_work, events)
            .expect("next_task on a closed Idle")
    }

    /// `next_task`, or `None` once `close` was called and no task is found.
    pub fn next_task_or_closed<T>(
        &self,
        id: usize,
        spinning: &mut bool,
        spin_rounds: u32,
        mut find: impl FnMut(bool, bool) -> Option<T>,
        has_work: impl Fn() -> bool,
        events: &mut impl Events,
    ) -> Option<T> {
        loop {
            if let Some(t) = find(true, *spinning) {
                self.stop_spinning(spinning, &has_work, events);
                return Some(t);
            }
            if self.closed.load(Ordering::Acquire) {
                if *spinning {
                    *spinning = false;
                    self.spinning.fetch_sub(1, Ordering::AcqRel);
                }
                return None;
            }
            // Go caps spinners at half the busy workers so idle cores don't burn CPU.
            if !*spinning {
                let busy = self.sleepers.len() - self.idle_count.load(Ordering::Relaxed);
                if 2 * self.spinning.load(Ordering::Relaxed) < busy {
                    self.spinning.fetch_add(1, Ordering::AcqRel);
                    *spinning = true;
                }
            }
            if *spinning {
                let spun = (0..events.spin(spin_rounds)).find_map(|_| {
                    spin_loop();
                    find(false, true)
                });
                if let Some(t) = spun {
                    self.stop_spinning(spinning, &has_work, events);
                    return Some(t);
                }
                self.spinning.fetch_sub(1, Ordering::AcqRel);
            }
            *spinning = self.sleep(id, &has_work, events);
        }
    }

    /// A spinner that found work stops searching; if it was the last one, wake a
    /// sleeper to take over in case more work is queued (Go's `resetspinning`).
    fn stop_spinning(&self, spinning: &mut bool, has_work: &impl Fn() -> bool, events: &mut impl Events) {
        if !*spinning {
            return;
        }
        *spinning = false;
        if self.spinning.fetch_sub(1, Ordering::AcqRel) == 1 && has_work() && self.wake_one() {
            events.woke_one();
        }
    }

    /// Returns true when woken by `wake_one`, which counted this worker as spinning.
    fn sleep(&self, id: usize, has_work: &impl Fn() -> bool, events: &mut impl Events) -> bool {
        {
            let mut idle = self.idle.lock().unwrap();
            idle.push(id);
            self.idle_count.store(idle.len(), Ordering::Relaxed);
        }
        // Pairs with the fence in `wake_one`.
        fence(Ordering::SeqCst);
        // Work in another worker's queue is a spinner's to steal: one is
        // searching, and the last to stop wakes a sleeper if work is left.
        if self.spinning.load(Ordering::SeqCst) == 0 && has_work() {
            if self.unlist(id) {
                return false;
            }
            // A waker already popped us; fall through to consume its wake.
        }
        events.parking();
        let me = &self.sleepers[id];
        while !me.woken.swap(false, Ordering::Acquire) {
            match events.wait(&me.woken) {
                Wait::Park => me.thread.park(),
                Wait::Woken => {}
                // Otherwise a waker popped us: consume its wake.
                Wait::Found if self.unlist(id) => return false,
                Wait::Found => {}
            }
        }
        true
    }

    /// Takes worker `id` off the list of sleepers; false if a waker did.
    fn unlist(&self, id: usize) -> bool {
        let mut idle = self.idle.lock().unwrap();
        let Some(pos) = idle.iter().position(|&i| i == id) else { return false };
        idle.swap_remove(pos);
        self.idle_count.store(idle.len(), Ordering::Relaxed);
        true
    }
}
