//! Virtualized `memory.atomic.wait` / `notify`: a waiting green thread becomes a
//! pending future instead of blocking its worker thread.
//!
//! The value check and the enqueue happen under the same lock that `notify`
//! takes, so a notify issued after the guest's store can never be missed.
//! Critical sections avoid allocation and hashing work. parking_lot's mutex is a
//! single CAS when uncontended and spins before sleeping; macOS pthread mutexes
//! cost tens of ns even uncontended and sleep in the kernel on first contention.

use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::hash::{BuildHasherDefault, Hasher};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;
use std::task::{Context, Poll};
use std::time::Duration;

use atomic_waker::AtomicWaker;

pub const WAIT_OK: i32 = 0;
pub const WAIT_NOT_EQUAL: i32 = 1;
pub const WAIT_TIMED_OUT: i32 = 2;

/// Fibonacci hashing: guest park words sit at similar offsets inside per-thread
/// blocks, so plain `addr % n` piled many threads onto a few shards / buckets.
const FIB_MULTIPLIER: u64 = 0x9E37_79B9_7F4A_7C15;
/// Empty queues are kept for reuse; prune them once a shard holds this many addresses.
const PRUNE_THRESHOLD: usize = 64;

/// One per green thread, reused for every wait so parking allocates nothing.
/// A green thread runs sequentially, so it is in at most one queue at a time.
/// Cache-line aligned because notifiers on other cores write it.
#[derive(Default)]
#[repr(align(128))]
pub struct Waiter {
    notified: AtomicBool,
    waker: AtomicWaker,
}

impl Waiter {
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    fn wake(&self) {
        self.notified.store(true, Ordering::Release);
        self.waker.wake();
    }
}

struct Notified<'a>(&'a Waiter);

impl Future for Notified<'_> {
    type Output = ();
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0.notified.load(Ordering::Acquire) {
            return Poll::Ready(());
        }
        self.0.waker.register(cx.waker());
        if self.0.notified.load(Ordering::Acquire) {
            return Poll::Ready(());
        }
        Poll::Pending
    }
}

type Queue = VecDeque<Arc<Waiter>>;

#[derive(Default)]
struct AddrHasher(u64);

impl Hasher for AddrHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, _: &[u8]) {
        unreachable!("only u64 addresses are hashed");
    }
    fn write_u64(&mut self, addr: u64) {
        self.0 = addr.wrapping_mul(FIB_MULTIPLIER);
    }
}

#[derive(Default)]
struct Shard {
    queues: HashMap<u64, Queue, BuildHasherDefault<AddrHasher>>,
}

impl Shard {
    fn prune_if_large(&mut self) {
        if self.queues.len() > PRUNE_THRESHOLD {
            self.queues.retain(|_, q| !q.is_empty());
        }
    }
}

/// Apple M-series and recent x86 prefetch pairs use 128-byte lines; keep each
/// shard's lock on its own line so locking one shard does not contend with its neighbour.
#[derive(Default)]
#[repr(align(128))]
struct PaddedShard(Mutex<Shard>);

pub struct Parker {
    shards: Box<[PaddedShard]>,
}

impl Parker {
    pub fn new(shards: usize) -> Self {
        Self { shards: (0..shards.max(1)).map(|_| PaddedShard::default()).collect() }
    }

    fn shard(&self, addr: u64) -> &Mutex<Shard> {
        let mixed = addr.wrapping_mul(FIB_MULTIPLIER) >> 32;
        &self.shards[(mixed % self.shards.len() as u64) as usize].0
    }

    pub async fn wait(
        &self,
        waiter: &Arc<Waiter>,
        addr: u64,
        still_expected: impl FnOnce() -> bool,
        timeout: Option<Duration>,
    ) -> i32 {
        // Not in any queue now, so no notify can race with this reset.
        waiter.notified.store(false, Ordering::Relaxed);
        {
            let mut shard = self.shard(addr).lock();
            if !still_expected() {
                return WAIT_NOT_EQUAL;
            }
            shard.queues.entry(addr).or_default().push_back(waiter.clone());
        }
        let Some(timeout) = timeout else {
            Notified(waiter).await;
            return WAIT_OK;
        };
        if crate::timer::timeout(timeout, Notified(waiter)).await.is_some() {
            return WAIT_OK;
        }
        let removed = {
            let mut shard = self.shard(addr).lock();
            let removed = shard.queues.get_mut(&addr).and_then(|q| {
                let pos = q.iter().position(|w| Arc::ptr_eq(w, waiter))?;
                q.remove(pos)
            });
            shard.prune_if_large();
            removed
        };
        if removed.is_some() {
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
                let mut shard = self.shard(addr).lock();
                let popped = shard.queues.get_mut(&addr).and_then(VecDeque::pop_front);
                shard.prune_if_large();
                popped
            };
            return popped.map_or(0, |w| {
                w.wake();
                1
            });
        }
        let popped: Vec<_> = {
            let mut shard = self.shard(addr).lock();
            let Some(queue) = shard.queues.get_mut(&addr) else {
                return 0;
            };
            let n = queue.len().min(count as usize);
            let popped = queue.drain(..n).collect();
            shard.prune_if_large();
            popped
        };
        popped.iter().for_each(|w| w.wake());
        popped.len() as u32
    }
}
