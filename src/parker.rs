//! Virtualized `memory.atomic.wait` / `notify`: a waiting green thread becomes a
//! pending future instead of blocking its worker thread.
//!
//! The value check and the enqueue happen under the same lock that `notify`
//! takes, so a notify issued after the guest's store can never be missed.
//!
//! Each shard is one FIFO of (address, waiter): with 1024 shards a shard holds
//! almost always 0–2 waiters, so scanning it beats hashing into a map. Waiters
//! come from a recycled pool and are never freed, so queue entries are plain
//! `&'static` references (no refcount traffic between the waiting and the
//! notifying core) and a notifier can never touch freed memory.

use std::cell::UnsafeCell;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use parking_lot::Mutex;
use smallvec::SmallVec;

pub const WAIT_OK: i32 = 0;
pub const WAIT_NOT_EQUAL: i32 = 1;
pub const WAIT_TIMED_OUT: i32 = 2;

/// Fibonacci hashing: guest park words sit at similar offsets inside per-thread
/// blocks, so plain `addr % n` piled many threads onto a few shards.
const FIB_MULTIPLIER: u64 = 0x9E37_79B9_7F4A_7C15;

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
// read by notifiers with `lock` held (or by the waiting thread itself).
unsafe impl Sync for Waiter {}

impl Waiter {
    const fn new() -> Self {
        Self { notified: AtomicBool::new(false), lock: AtomicBool::new(false), waker: UnsafeCell::new(None) }
    }

    fn with_lock<R>(&self, f: impl FnOnce(&mut Option<Waker>) -> R) -> R {
        while self.lock.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
            std::hint::spin_loop();
        }
        // SAFETY: `lock` is held.
        let r = f(unsafe { &mut *self.waker.get() });
        self.lock.store(false, Ordering::Release);
        r
    }

    /// Called only by the waiting thread. A task's waker does not change between
    /// waits, so after the first wait this is a comparison and nothing else.
    fn register(&self, w: &Waker) {
        // SAFETY: only this thread writes `waker`; a notifier may read it
        // concurrently, which is fine for a read.
        if unsafe { (*self.waker.get()).as_ref().is_some_and(|cur| cur.will_wake(w)) } {
            return;
        }
        self.with_lock(|slot| *slot = Some(w.clone()));
    }

    fn wake(&self) {
        self.notified.store(true, Ordering::Release);
        self.with_lock(|slot| {
            if let Some(w) = slot {
                w.wake_by_ref();
            }
        });
    }
}

/// Waiters are recycled, never freed. A late wake from a notifier that popped
/// a waiter just before its previous owner returned is a spurious wake for the
/// next owner, which re-checks `notified`.
static WAITER_POOL: Mutex<Vec<&'static Waiter>> = Mutex::new(Vec::new());

/// A pooled waiter, returned to the pool on drop.
pub struct WaiterHandle(&'static Waiter);

impl WaiterHandle {
    pub fn new() -> Self {
        let w = WAITER_POOL.lock().pop().unwrap_or_else(|| Box::leak(Box::new(Waiter::new())));
        Self(w)
    }

    pub fn get(&self) -> &'static Waiter {
        self.0
    }
}

impl Default for WaiterHandle {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for WaiterHandle {
    fn drop(&mut self) {
        WAITER_POOL.lock().push(self.0);
    }
}

struct Notified(&'static Waiter);

impl Future for Notified {
    type Output = ();
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0.notified.load(Ordering::Acquire) {
            return Poll::Ready(());
        }
        self.0.register(cx.waker());
        if self.0.notified.load(Ordering::Acquire) {
            return Poll::Ready(());
        }
        Poll::Pending
    }
}

/// Waiters kept inline in a shard before spilling to the heap. Inline storage
/// keeps a shard's whole queue on the shard's own cache line: a heap buffer per
/// shard is small enough that malloc packs two shards' buffers into one line,
/// which made cores working on different shards contend (16 workers: +18%).
const INLINE_WAITERS: usize = 4;

/// FIFO in insertion order; removal shifts the (almost always tiny) tail.
type Shard = SmallVec<[(u64, &'static Waiter); INLINE_WAITERS]>;

/// Apple M-series and recent x86 prefetch pairs use 128-byte lines; keep each
/// shard's lock on its own line so locking one shard does not contend with its neighbour.
#[derive(Default)]
#[repr(align(128))]
struct PaddedShard(Mutex<Shard>);

pub struct Parker {
    shards: Box<[PaddedShard]>,
}

/// Removes a waiter that is still queued when its wait future is dropped
/// (cancellation), so the stale entry cannot swallow a notify meant for others.
struct Enqueued<'a> {
    parker: &'a Parker,
    waiter: &'static Waiter,
    addr: u64,
    armed: bool,
}

impl Drop for Enqueued<'_> {
    fn drop(&mut self) {
        if self.armed && !self.waiter.notified.load(Ordering::Acquire) {
            self.parker.remove(self.addr, self.waiter);
        }
    }
}

impl Parker {
    pub fn new(shards: usize) -> Self {
        Self { shards: (0..shards.max(1)).map(|_| PaddedShard::default()).collect() }
    }

    fn shard(&self, addr: u64) -> &Mutex<Shard> {
        let mixed = addr.wrapping_mul(FIB_MULTIPLIER) >> 32;
        &self.shards[(mixed % self.shards.len() as u64) as usize].0
    }

    /// True if `waiter` was still queued (so no notify will come for it).
    fn remove(&self, addr: u64, waiter: &'static Waiter) -> bool {
        let mut q = self.shard(addr).lock();
        match q.iter().position(|(a, w)| *a == addr && std::ptr::eq(*w, waiter)) {
            Some(i) => {
                q.remove(i);
                true
            }
            None => false,
        }
    }

    pub async fn wait(
        &self,
        waiter: &'static Waiter,
        addr: u64,
        still_expected: impl FnOnce() -> bool,
        timeout: Option<Duration>,
    ) -> i32 {
        // Not in any queue now, so no notify can race with this reset.
        waiter.notified.store(false, Ordering::Relaxed);
        {
            let mut q = self.shard(addr).lock();
            if !still_expected() {
                return WAIT_NOT_EQUAL;
            }
            q.push((addr, waiter));
        }
        let mut guard = Enqueued { parker: self, waiter, addr, armed: true };
        let Some(timeout) = timeout else {
            Notified(waiter).await;
            guard.armed = false;
            return WAIT_OK;
        };
        if crate::timer::timeout(timeout, Notified(waiter)).await.is_some() {
            guard.armed = false;
            return WAIT_OK;
        }
        guard.armed = false;
        if self.remove(addr, waiter) {
            return WAIT_TIMED_OUT;
        }
        // A notify already popped us; wait for its flag so it cannot leak into our next wait.
        Notified(waiter).await;
        WAIT_OK
    }

    pub fn notify(&self, addr: u64, count: u32) -> u32 {
        // Waking may unpark another worker (a syscall); keep it outside the lock.
        if count == 1 {
            let popped = {
                let mut q = self.shard(addr).lock();
                q.iter().position(|(a, _)| *a == addr).map(|i| q.remove(i))
            };
            return popped.map_or(0, |(_, w)| {
                w.wake();
                1
            });
        }
        let popped: Vec<&'static Waiter> = {
            let mut q = self.shard(addr).lock();
            let mut taken = Vec::new();
            q.retain(|entry| {
                let (a, w) = *entry;
                if a == addr && taken.len() < count as usize {
                    taken.push(w);
                    false
                } else {
                    true
                }
            });
            taken
        };
        popped.iter().for_each(|w| w.wake());
        popped.len() as u32
    }
}
