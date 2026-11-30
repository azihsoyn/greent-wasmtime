//! Virtualized `memory.atomic.wait` / `notify`: a waiting green thread becomes a
//! pending future instead of blocking its worker thread.
//!
//! The value check and the enqueue happen under the same lock that `notify`
//! takes, so a notify issued after the guest's store can never be missed.
//! Critical sections avoid allocation and hashing work: macOS pthread mutexes
//! sleep in the kernel as soon as they are contended, so hold time is expensive.

use std::collections::{HashMap, VecDeque};
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::Mutex;
use std::time::Duration;

use tokio::sync::oneshot;

pub const WAIT_OK: i32 = 0;
pub const WAIT_NOT_EQUAL: i32 = 1;
pub const WAIT_TIMED_OUT: i32 = 2;

/// Fibonacci hashing: guest park words sit at similar offsets inside per-thread
/// blocks, so plain `addr % n` piled many threads onto a few shards / buckets.
const FIB_MULTIPLIER: u64 = 0x9E37_79B9_7F4A_7C15;
/// Empty queues are kept for reuse; prune them once a shard holds this many addresses.
const PRUNE_THRESHOLD: usize = 64;

type Queue = VecDeque<(u64, oneshot::Sender<()>)>;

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
    /// Identifies a waiter for removal on timeout; per shard so no core-shared counter is touched.
    next_id: u64,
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

    pub async fn wait(&self, addr: u64, still_expected: impl FnOnce() -> bool, timeout: Option<Duration>) -> i32 {
        let (tx, rx) = oneshot::channel();
        let id = {
            let mut shard = self.shard(addr).lock().unwrap();
            if !still_expected() {
                return WAIT_NOT_EQUAL;
            }
            let id = shard.next_id;
            shard.next_id += 1;
            shard.queues.entry(addr).or_default().push_back((id, tx));
            id
        };
        let Some(timeout) = timeout else {
            let _ = rx.await;
            return WAIT_OK;
        };
        if crate::timer::timeout(timeout, rx).await.is_some() {
            return WAIT_OK;
        }
        let mut shard = self.shard(addr).lock().unwrap();
        let Some(queue) = shard.queues.get_mut(&addr) else {
            return WAIT_OK;
        };
        let Some(pos) = queue.iter().position(|(w, _)| *w == id) else {
            // notify popped us between the timeout firing and taking the lock
            return WAIT_OK;
        };
        let removed = queue.remove(pos);
        shard.prune_if_large();
        drop(shard);
        drop(removed);
        WAIT_TIMED_OUT
    }

    pub fn notify(&self, addr: u64, count: u32) -> u32 {
        // Waking may unpark another worker (a syscall); keep it outside the lock.
        // A receiver dropped by a cancelled task is not a waiter any more.
        if count == 1 {
            let popped = {
                let mut shard = self.shard(addr).lock().unwrap();
                let popped = shard.queues.get_mut(&addr).and_then(VecDeque::pop_front);
                shard.prune_if_large();
                popped
            };
            return popped.map_or(0, |(_, tx)| u32::from(tx.send(()).is_ok()));
        }
        let popped: Vec<_> = {
            let mut shard = self.shard(addr).lock().unwrap();
            let Some(queue) = shard.queues.get_mut(&addr) else {
                return 0;
            };
            let n = queue.len().min(count as usize);
            let popped = queue.drain(..n).collect();
            shard.prune_if_large();
            popped
        };
        popped.into_iter().filter_map(|(_, tx)| tx.send(()).ok()).count() as u32
    }
}
