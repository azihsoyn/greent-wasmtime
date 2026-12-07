//! shuttle's versions of `src/sync.rs`, for the protocol files that
//! `tests/shuttle.rs` compiles. Every atomic operation is a point where
//! shuttle may switch threads; it explores interleavings under sequential
//! consistency (not weaker memory orderings).

#![allow(dead_code)]

pub use shuttle::sync::atomic::{AtomicBool, AtomicPtr, AtomicU8, AtomicUsize, Ordering, fence};
pub use shuttle::sync::{Arc, Mutex};

use std::time::Duration;

/// Same as `src/sync.rs`: shuttle does not track `UnsafeCell` accesses.
pub struct UnsafeCell<T>(std::cell::UnsafeCell<T>);

impl<T> UnsafeCell<T> {
    pub const fn new(v: T) -> Self {
        Self(std::cell::UnsafeCell::new(v))
    }

    pub fn with<R>(&self, f: impl FnOnce(*const T) -> R) -> R {
        f(self.0.get())
    }

    pub fn with_mut<R>(&self, f: impl FnOnce(*mut T) -> R) -> R {
        f(self.0.get())
    }
}

/// A parking token per thread, from a Mutex and a Condvar.
#[derive(Default)]
pub struct ThreadSlot {
    token: Mutex<bool>,
    cv: shuttle::sync::Condvar,
}

impl ThreadSlot {
    pub fn register_current(&self) {}

    pub fn unpark(&self) {
        *self.token.lock().unwrap() = true;
        self.cv.notify_one();
    }

    pub fn unpark_if_registered(&self) {
        self.unpark();
    }

    pub fn park(&self) {
        let mut t = self.token.lock().unwrap();
        while !*t {
            t = self.cv.wait(t).unwrap();
        }
        *t = false;
    }
}

pub fn spin_loop() {
    shuttle::thread::yield_now();
}

/// Time does not pass under shuttle: give other threads one chance to run.
pub fn spin_for(_d: Duration, mut changed: impl FnMut() -> bool) -> bool {
    shuttle::thread::yield_now();
    changed()
}
