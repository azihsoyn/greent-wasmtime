//! A parked green thread's fiber stack while it is copied out, and how the
//! compactor, the worker that next runs the thread and a collection of a
//! shared GC heap take turns on it. The compactor empties the stack before
//! the copy is stored, so nobody may read the stack meanwhile: a worker is
//! kept away by the task's state, a collection by the lock here.

use crate::sync::{AtomicBool, AtomicUsize, Mutex, Ordering};

pub struct SavedStack<T> {
    saved: Mutex<Option<T>>,
    /// Whether `saved` holds a stack, for a worker to skip the lock.
    has_saved: AtomicBool,
}

impl<T> SavedStack<T> {
    pub fn new() -> Self {
        Self { saved: Mutex::new(None), has_saved: AtomicBool::new(false) }
    }

    /// The compactor: stores what `compact` copies out, unless a collection
    /// runs (`pauses`, which a collection raises before `take`). Returns
    /// whether a stack was stored.
    pub fn save(&self, pauses: &AtomicUsize, compact: impl FnOnce() -> Option<T>) -> bool {
        let mut saved = self.saved.lock().unwrap();
        if pauses.load(Ordering::SeqCst) != 0 {
            return false;
        }
        *saved = compact();
        self.has_saved.store(saved.is_some(), Ordering::Release);
        saved.is_some()
    }

    /// A worker that has just made the task RUNNING: no `save` is running, and
    /// the last one happened before. Copies the stack back if it was saved.
    pub fn take_settled(&self, restore: impl FnOnce(T)) -> bool {
        self.has_saved.load(Ordering::Acquire) && self.take(restore)
    }

    /// A collection: a `save` may be running, with the stack already emptied
    /// and `has_saved` not yet set, so this always waits for the lock.
    pub fn take(&self, restore: impl FnOnce(T)) -> bool {
        let mut saved = self.saved.lock().unwrap();
        let Some(stack) = saved.take() else { return false };
        self.has_saved.store(false, Ordering::Relaxed);
        restore(stack);
        true
    }
}
