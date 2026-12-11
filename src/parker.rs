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

use std::sync::atomic::{AtomicU32, Ordering, fence};
use std::sync::LazyLock;
use std::time::Duration;

use crossbeam_deque::{Injector, Steal};
use parking_lot::Mutex;
use smallvec::SmallVec;

pub use crate::waiter::Waiter;

pub const WAIT_OK: i32 = 0;
pub const WAIT_NOT_EQUAL: i32 = 1;
pub const WAIT_TIMED_OUT: i32 = 2;

/// Fibonacci hashing: guest park words sit at similar offsets inside per-thread
/// blocks, so plain `addr % n` piled many threads onto a few shards.
const FIB_MULTIPLIER: u64 = 0x9E37_79B9_7F4A_7C15;

/// Waiters are recycled, never freed. A late wake from a notifier that popped
/// a waiter just before its previous owner returned is a spurious wake for the
/// next owner, which re-checks `notified`. A queue without a lock: every new
/// store takes one and every dropped store returns one, on all workers at once.
static WAITER_POOL: LazyLock<Injector<&'static Waiter>> = LazyLock::new(Injector::new);

/// A pooled waiter, returned to the pool on drop.
pub struct WaiterHandle(&'static Waiter);

impl WaiterHandle {
    pub fn new() -> Self {
        let w = std::iter::repeat_with(|| WAITER_POOL.steal())
            .find(|s| !s.is_retry())
            .and_then(Steal::success)
            .unwrap_or_else(|| Box::leak(Box::new(Waiter::new())));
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
        WAITER_POOL.push(self.0);
    }
}

/// Waiters kept inline in a shard before spilling to the heap. Inline storage
/// keeps a shard's whole queue on the shard's own cache line: a heap buffer per
/// shard is small enough that malloc packs two shards' buffers into one line,
/// which made cores working on different shards contend (16 workers: +18%).
const INLINE_WAITERS: usize = 4;

/// The waiters one notify wakes, on the stack unless there are many: a
/// channel that wakes all its waiters on every send allocated a vector each
/// time (about 5% of Ayu's pingpong on one worker).
type Taken = SmallVec<[&'static Waiter; 8]>;

/// Taken entries pile up at the front of a queue until there are this many,
/// and at least as many as live ones; then they are dropped in one go.
const DROP_TAKEN_AT: usize = 64;

/// One shard's waiters in arrival order. Almost always 0-2 entries, kept
/// inline. When a lock convoy queues thousands on one address (threads
/// exiting at once all wait for wasi-libc's thread list lock), taking the
/// oldest only advances `head`: removing it shifted all the others, which made
/// every notify O(n) and cost the echo benchmark a sixth of the server's time.
#[derive(Default)]
struct Shard {
    items: SmallVec<[(u64, &'static Waiter); INLINE_WAITERS]>,
    /// Entries before `head` are already taken.
    head: usize,
}

impl Shard {
    fn push(&mut self, addr: u64, waiter: &'static Waiter) {
        self.items.push((addr, waiter));
    }

    fn position(&self, mut pred: impl FnMut(&(u64, &'static Waiter)) -> bool) -> Option<usize> {
        self.items[self.head..].iter().position(&mut pred)
    }

    /// Removes the `i`th live entry.
    fn take(&mut self, i: usize) -> (u64, &'static Waiter) {
        let at = self.head + i;
        let entry = self.items[at];
        if i == 0 {
            self.head += 1;
        } else {
            self.items.remove(at);
        }
        self.drop_taken();
        entry
    }

    /// Takes up to `n` entries for `addr`, oldest first.
    fn take_all(&mut self, addr: u64, n: usize) -> Taken {
        self.items.drain(..self.head);
        self.head = 0;
        let mut taken = Taken::new();
        self.items.retain(|&mut (a, w)| {
            let take = a == addr && taken.len() < n;
            if take {
                taken.push(w);
            }
            !take
        });
        taken
    }

    fn drop_taken(&mut self) {
        if self.head == self.items.len() {
            self.items.clear();
            self.head = 0;
        } else if self.head >= DROP_TAKEN_AT && self.head * 2 >= self.items.len() {
            self.items.drain(..self.head);
            self.head = 0;
        }
    }
}

/// Apple M-series and recent x86 prefetch pairs use 128-byte lines; keep each
/// shard's lock on its own line so locking one shard does not contend with its neighbour.
#[derive(Default)]
#[repr(align(128))]
struct PaddedShard {
    queue: Mutex<Shard>,
    /// Waiters in `queue`. Changed under its lock; `notify` reads it without
    /// the lock to skip shards nobody waits in (most notifies: wasi-libc's
    /// unlock paths notify whether or not anyone waits).
    waiters: AtomicU32,
}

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
        if self.armed && !self.waiter.is_notified() {
            self.parker.remove(self.addr, self.waiter);
        }
    }
}

impl Parker {
    pub fn new(shards: usize) -> Self {
        Self { shards: (0..shards.max(1)).map(|_| PaddedShard::default()).collect() }
    }

    fn shard(&self, addr: u64) -> &PaddedShard {
        let mixed = addr.wrapping_mul(FIB_MULTIPLIER) >> 32;
        &self.shards[(mixed % self.shards.len() as u64) as usize]
    }

    /// True if `waiter` was still queued (so no notify will come for it).
    fn remove(&self, addr: u64, waiter: &'static Waiter) -> bool {
        let shard = self.shard(addr);
        let mut q = shard.queue.lock();
        match q.position(|(a, w)| *a == addr && std::ptr::eq(*w, waiter)) {
            Some(i) => {
                q.take(i);
                shard.waiters.fetch_sub(1, Ordering::Relaxed);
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
        waiter.reset();
        {
            let shard = self.shard(addr);
            let mut q = shard.queue.lock();
            // Counted before the value check, which pairs with the fence in
            // `notify`: either the notifier sees this waiter, or the check sees
            // the value the guest stored before notifying.
            shard.waiters.fetch_add(1, Ordering::SeqCst);
            if !still_expected() {
                shard.waiters.fetch_sub(1, Ordering::Relaxed);
                return WAIT_NOT_EQUAL;
            }
            q.push(addr, waiter);
        }
        let mut guard = Enqueued { parker: self, waiter, addr, armed: true };
        let Some(timeout) = timeout else {
            waiter.notified().await;
            guard.armed = false;
            return WAIT_OK;
        };
        if crate::timer::timeout(timeout, waiter.notified()).await.is_some() {
            guard.armed = false;
            return WAIT_OK;
        }
        guard.armed = false;
        if self.remove(addr, waiter) {
            return WAIT_TIMED_OUT;
        }
        // A notify already popped us; wait for its flag so it cannot leak into our next wait.
        waiter.notified().await;
        WAIT_OK
    }

    /// Wakes every queued waiter, whatever its address (as if each had been
    /// notified). For stopping a run; not a hot path.
    pub fn wake_all(&self) -> usize {
        let mut woken = 0;
        for shard in &self.shards {
            let popped: Vec<&'static Waiter> = {
                let mut q = shard.queue.lock();
                let head = q.head;
                let taken: Vec<_> = q.items.drain(head..).map(|(_, w)| w).collect();
                q.items.clear();
                q.head = 0;
                shard.waiters.fetch_sub(taken.len() as u32, Ordering::Relaxed);
                taken
            };
            woken += popped.len();
            popped.iter().for_each(|w| w.wake());
        }
        woken
    }

    pub fn notify(&self, addr: u64, count: u32) -> u32 {
        let shard = self.shard(addr);
        // Pairs with the counting in `wait` (as in the kernel's futex_wake).
        fence(Ordering::SeqCst);
        if shard.waiters.load(Ordering::Relaxed) == 0 {
            return 0;
        }
        // Waking may unpark another worker (a syscall); keep it outside the lock.
        if count == 1 {
            let popped = {
                let mut q = shard.queue.lock();
                let popped = q.position(|(a, _)| *a == addr).map(|i| q.take(i));
                if popped.is_some() {
                    shard.waiters.fetch_sub(1, Ordering::Relaxed);
                }
                popped
            };
            return popped.map_or(0, |(_, w)| {
                w.wake();
                1
            });
        }
        let popped: Taken = {
            let mut q = shard.queue.lock();
            let taken = q.take_all(addr, count as usize);
            shard.waiters.fetch_sub(taken.len() as u32, Ordering::Relaxed);
            taken
        };
        popped.iter().for_each(|w| w.wake());
        popped.len() as u32
    }
}
