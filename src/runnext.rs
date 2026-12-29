//! A worker's `runnext` slot: the task it runs next, which other workers may
//! steal once it has sat there for a while (Go's `runqsteal` with
//! `stealRunNextG`). Each task goes out of the slot exactly once, through
//! `take` or `steal`.

use std::time::Duration;

use crate::sync::{Arc, AtomicPtr, Ordering, spin_for};

/// How long a thief leaves a running worker's `runnext` task alone, so that a
/// waker about to park can still run it on its own core (Go waits 3 us too).
pub const RUNNEXT_GRACE: Duration = Duration::from_micros(3);
/// The same with `Executor::steal_early`. With no wait at all, `greent serve`
/// got slower with four connections on a Xeon 6973P.
pub const RUNNEXT_GRACE_EARLY: Duration = Duration::from_micros(1);

/// Holds an `Arc<T>` turned into a raw pointer. Only the owning worker puts a
/// task in; any worker may take it out.
#[repr(align(128))]
pub struct RunNext<T>(AtomicPtr<T>);

impl<T> Default for RunNext<T> {
    fn default() -> Self {
        Self(AtomicPtr::new(std::ptr::null_mut()))
    }
}

impl<T> RunNext<T> {
    /// Owner only. Returns the task it displaces.
    pub fn put(&self, t: Arc<T>) -> Option<Arc<T>> {
        Self::arc(self.0.swap(Arc::into_raw(t).cast_mut(), Ordering::AcqRel))
    }

    pub fn take(&self) -> Option<Arc<T>> {
        Self::arc(self.0.swap(std::ptr::null_mut(), Ordering::AcqRel))
    }

    pub fn is_empty(&self) -> bool {
        self.0.load(Ordering::Relaxed).is_null()
    }

    /// Takes the task if it is still in the slot after `grace`.
    pub fn steal(&self, grace: Duration) -> Option<Arc<T>> {
        let seen = self.0.load(Ordering::Acquire);
        if seen.is_null() || spin_for(grace, || self.0.load(Ordering::Relaxed) != seen) {
            return None;
        }
        let won = self.0.compare_exchange(seen, std::ptr::null_mut(), Ordering::AcqRel, Ordering::Relaxed);
        Self::arc(won.unwrap_or(std::ptr::null_mut()))
    }

    fn arc(p: *mut T) -> Option<Arc<T>> {
        // SAFETY: every non-null pointer in the slot came from `Arc::into_raw`,
        // and swapping or exchanging it out hands that reference to the caller.
        (!p.is_null()).then(|| unsafe { Arc::from_raw(p) })
    }
}

impl<T> Drop for RunNext<T> {
    fn drop(&mut self) {
        drop(self.take());
    }
}
