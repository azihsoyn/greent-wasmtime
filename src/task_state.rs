//! A task's scheduling state. Whoever moves the state to RUNNING (a worker)
//! or COMPACTING (the compactor) owns the task until it moves it on, and a
//! wake is never lost: it either queues the task (`Woken::Schedule`) or is
//! recorded for the current owner, who then requeues the task.

use crate::sync::{AtomicU8, Ordering};

const IDLE: u8 = 0;
const SCHEDULED: u8 = 1;
const RUNNING: u8 = 2;
const NOTIFIED: u8 = 3;
const DONE: u8 = 4;
/// Owned by the compactor; a wake is recorded and acted on when it finishes.
const COMPACTING: u8 = 5;
const COMPACTING_NOTIFIED: u8 = 6;

pub struct TaskState(AtomicU8);

/// What a wake asks of the waker.
#[derive(Debug, PartialEq, Eq)]
pub enum Woken {
    /// The task was idle: the waker must queue it.
    Schedule,
    /// A worker runs the task (or holds it in its handoff chain); it will requeue it.
    Owned,
    /// Already queued, already woken, or finished.
    Nothing,
}

impl TaskState {
    /// A new task, about to be queued.
    pub fn scheduled() -> Self {
        Self(AtomicU8::new(SCHEDULED))
    }

    /// Always a read-modify-write, also when there is nothing to change: the
    /// waker's writes before the wake (the event it signals) must reach the
    /// worker whose next `run` or `claim_*` reads this state. With a plain
    /// load, a wake could see SCHEDULED while a worker had already started the
    /// poll that misses the event (found with the loom model checker).
    pub fn wake(&self) -> Woken {
        let mut s = self.0.load(Ordering::Relaxed);
        loop {
            let next = match s {
                IDLE => SCHEDULED,
                RUNNING => NOTIFIED,
                COMPACTING => COMPACTING_NOTIFIED,
                other => other,
            };
            match self.0.compare_exchange_weak(s, next, Ordering::AcqRel, Ordering::Relaxed) {
                Ok(_) => {
                    return match (s, next) {
                        (IDLE, _) => Woken::Schedule,
                        (RUNNING, _) => Woken::Owned,
                        _ => Woken::Nothing,
                    };
                }
                Err(actual) => s = actual,
            }
        }
    }

    /// A worker took the task out of a queue (where it is always SCHEDULED).
    /// A swap, not a store: it must read the latest wake (see `wake`).
    pub fn run(&self) {
        self.0.swap(RUNNING, Ordering::AcqRel);
    }

    /// A worker claims a SCHEDULED task it found in its runnext slot.
    pub fn claim_scheduled(&self) -> bool {
        self.0.compare_exchange(SCHEDULED, RUNNING, Ordering::AcqRel, Ordering::Acquire).is_ok()
    }

    /// A worker claims a task of its chain that was woken while parked.
    pub fn claim_notified(&self) -> bool {
        self.0.compare_exchange(NOTIFIED, RUNNING, Ordering::AcqRel, Ordering::Acquire).is_ok()
    }

    /// The owning worker is done with a parked task. False if it was woken
    /// while running: it is then SCHEDULED and the worker must queue it.
    pub fn park(&self) -> bool {
        if self.0.compare_exchange(RUNNING, IDLE, Ordering::AcqRel, Ordering::Acquire).is_ok() {
            return true;
        }
        self.0.store(SCHEDULED, Ordering::Release);
        false
    }

    /// The owning worker queues the task again whatever happened to it
    /// (woken, or its fiber finished while handed to).
    pub fn reschedule(&self) {
        self.0.store(SCHEDULED, Ordering::Release);
    }

    pub fn finish(&self) {
        self.0.store(DONE, Ordering::Release);
    }

    pub fn is_idle(&self) -> bool {
        self.0.load(Ordering::Relaxed) == IDLE
    }

    /// The compactor takes an idle task.
    pub fn begin_compact(&self) -> bool {
        self.0.compare_exchange(IDLE, COMPACTING, Ordering::Acquire, Ordering::Relaxed).is_ok()
    }

    /// The compactor gives the task back. False if it was woken meanwhile: it
    /// is then SCHEDULED and the compactor must queue it, having acquired the
    /// waker's writes so that the worker that runs the task sees them (a
    /// Relaxed failure here lost the wake; found with the loom model checker).
    pub fn end_compact(&self) -> bool {
        if self.0.compare_exchange(COMPACTING, IDLE, Ordering::Release, Ordering::Acquire).is_ok() {
            return true;
        }
        self.0.store(SCHEDULED, Ordering::Release);
        false
    }
}
