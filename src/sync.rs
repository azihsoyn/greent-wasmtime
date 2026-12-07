//! Synchronization types for the lock-free protocols in `idle`, `runnext`,
//! `task_state` and `waiter`. Those files name only `crate::sync`, so a test
//! can compile the same files against a concurrency checker's versions.

pub use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU8, AtomicUsize, Ordering, fence};
pub use std::sync::{Arc, Mutex};

use std::time::{Duration, Instant};

/// `std::cell::UnsafeCell` with loom's closure-based access.
pub struct UnsafeCell<T>(std::cell::UnsafeCell<T>);

impl<T> UnsafeCell<T> {
    pub const fn new(v: T) -> Self {
        Self(std::cell::UnsafeCell::new(v))
    }

    #[inline]
    pub fn with<R>(&self, f: impl FnOnce(*const T) -> R) -> R {
        f(self.0.get())
    }

    #[inline]
    pub fn with_mut<R>(&self, f: impl FnOnce(*mut T) -> R) -> R {
        f(self.0.get())
    }
}

/// A thread that others unpark; the thread registers itself before it parks
/// and parks only through its own slot.
#[derive(Default)]
pub struct ThreadSlot(std::sync::OnceLock<std::thread::Thread>);

impl ThreadSlot {
    pub fn register_current(&self) {
        self.0.set(std::thread::current()).expect("thread registered once");
    }

    pub fn unpark(&self) {
        self.0.get().expect("thread registered before it parks").unpark();
    }

    /// Unparks the thread if it has registered; one that has not is not parked.
    pub fn unpark_if_registered(&self) {
        if let Some(t) = self.0.get() {
            t.unpark();
        }
    }

    /// Called by the registered thread itself; may return spuriously.
    pub fn park(&self) {
        std::thread::park();
    }
}

pub fn spin_loop() {
    std::hint::spin_loop();
}

/// Spins for `d`; true if `changed` turned true before then.
pub fn spin_for(d: Duration, mut changed: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < d {
        spin_loop();
        if changed() {
            return true;
        }
    }
    false
}
