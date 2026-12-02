//! A waiting green thread's slot: a `notified` flag plus the waker to call.
//! The notifier sets the flag before it takes the waker; the waiter stores
//! its waker before it reads the flag again. So either the waiter sees the
//! flag, or the notifier sees (and wakes) the waiter's current waker.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

use crate::sync::{AtomicBool, Ordering, UnsafeCell, spin_loop};

/// One per green thread, reused for every wait. A green thread runs
/// sequentially, so it is in at most one queue at a time. Cache-line aligned
/// because notifiers on other cores write it.
#[repr(align(128))]
pub struct Waiter {
    notified: AtomicBool,
    /// Guards `waker` against a concurrent `wake`; only the waiting thread writes it.
    lock: AtomicBool,
    waker: UnsafeCell<Option<Waker>>,
}

// SAFETY: `waker` is written only by the waiting thread with `lock` held, and
// read by notifiers with `lock` held (or by the waiting thread itself); readers
// take only shared references.
unsafe impl Sync for Waiter {}
unsafe impl Send for Waiter {}

impl Default for Waiter {
    fn default() -> Self {
        Self::new()
    }
}

impl Waiter {
    pub fn new() -> Self {
        Self { notified: AtomicBool::new(false), lock: AtomicBool::new(false), waker: UnsafeCell::new(None) }
    }

    fn lock(&self) {
        while self.lock.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
            spin_loop();
        }
    }

    fn unlock(&self) {
        self.lock.store(false, Ordering::Release);
    }

    /// Called only by the waiting thread. A task's waker does not change between
    /// waits, so after the first wait this is a comparison and nothing else.
    fn register(&self, w: &Waker) {
        // SAFETY: only this thread writes `waker`; a notifier may read it
        // concurrently, which is fine for a read.
        if self.waker.with(|cur| unsafe { (*cur).as_ref().is_some_and(|cur| cur.will_wake(w)) }) {
            return;
        }
        self.lock();
        // SAFETY: `lock` is held, and notifiers only read under it.
        self.waker.with_mut(|slot| unsafe { *slot = Some(w.clone()) });
        self.unlock();
    }

    pub fn wake(&self) {
        self.notified.store(true, Ordering::Release);
        self.lock();
        // SAFETY: `lock` is held, so the waiting thread is not writing. Only a
        // shared reference: the waiting thread may be reading without the lock.
        self.waker.with(|slot| {
            if let Some(w) = unsafe { &*slot } {
                w.wake_by_ref();
            }
        });
        self.unlock();
    }

    pub fn is_notified(&self) -> bool {
        self.notified.load(Ordering::Acquire)
    }

    /// Before a new wait; only while the waiter is in no queue, so no notify
    /// can race with it.
    pub fn reset(&self) {
        self.notified.store(false, Ordering::Relaxed);
    }

    /// Completes once `wake` has been called (since the last `reset`).
    pub fn notified(&self) -> Notified<'_> {
        Notified(self)
    }
}

pub struct Notified<'a>(&'a Waiter);

impl Future for Notified<'_> {
    type Output = ();
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0.is_notified() {
            return Poll::Ready(());
        }
        self.0.register(cx.waker());
        if self.0.is_notified() {
            return Poll::Ready(());
        }
        Poll::Pending
    }
}
