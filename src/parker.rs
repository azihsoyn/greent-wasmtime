//! Virtualized `memory.atomic.wait` / `notify`: a waiting green thread becomes a
//! pending future instead of blocking its worker thread.
//!
//! The value check and the enqueue happen under the same lock that `notify`
//! takes, so a notify issued after the guest's store can never be missed.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::Duration;

use tokio::sync::oneshot;

pub const WAIT_OK: i32 = 0;
pub const WAIT_NOT_EQUAL: i32 = 1;
pub const WAIT_TIMED_OUT: i32 = 2;

type Queue = VecDeque<(u64, oneshot::Sender<()>)>;

#[derive(Default)]
struct Shard {
    queues: HashMap<u64, Queue>,
    /// Identifies a waiter for removal on timeout; per shard so no core-shared counter is touched.
    next_id: u64,
}

/// Apple M-series and recent x86 prefetch pairs use 128-byte lines; keep each
/// shard's lock on its own line so locking one shard does not contend with its neighbour.
#[derive(Default)]
#[repr(align(128))]
struct PaddedShard(Mutex<Shard>);

pub struct Parker {
    shards: Box<[PaddedShard]>,
}

/// wait/notify addresses are at least 4-byte aligned, so the low bits carry no entropy.
const ADDR_ALIGN_BITS: u32 = 2;

impl Parker {
    pub fn new(shards: usize) -> Self {
        Self {
            shards: (0..shards.max(1)).map(|_| PaddedShard::default()).collect(),
        }
    }

    fn shard(&self, addr: u64) -> &Mutex<Shard> {
        &self.shards[((addr >> ADDR_ALIGN_BITS) % self.shards.len() as u64) as usize].0
    }

    pub async fn wait(&self, addr: u64, still_expected: impl FnOnce() -> bool, timeout: Option<Duration>) -> i32 {
        let (id, rx) = {
            let mut shard = self.shard(addr).lock().unwrap();
            if !still_expected() {
                return WAIT_NOT_EQUAL;
            }
            let (tx, rx) = oneshot::channel();
            let id = shard.next_id;
            shard.next_id += 1;
            shard.queues.entry(addr).or_default().push_back((id, tx));
            (id, rx)
        };
        let Some(timeout) = timeout else {
            let _ = rx.await;
            return WAIT_OK;
        };
        if tokio::time::timeout(timeout, rx).await.is_ok() {
            return WAIT_OK;
        }
        let mut shard = self.shard(addr).lock().unwrap();
        let queues = &mut shard.queues;
        let Some(queue) = queues.get_mut(&addr) else {
            return WAIT_OK;
        };
        let Some(pos) = queue.iter().position(|(w, _)| *w == id) else {
            // notify popped us between the timeout firing and taking the lock
            return WAIT_OK;
        };
        queue.remove(pos);
        if queue.is_empty() {
            queues.remove(&addr);
        }
        WAIT_TIMED_OUT
    }

    pub fn notify(&self, addr: u64, count: u32) -> u32 {
        let popped: Vec<_> = {
            let mut shard = self.shard(addr).lock().unwrap();
            let queues = &mut shard.queues;
            let Some(queue) = queues.get_mut(&addr) else {
                return 0;
            };
            let n = queue.len().min(count as usize);
            let popped = queue.drain(..n).collect();
            if queue.is_empty() {
                queues.remove(&addr);
            }
            popped
        };
        // Waking may unpark another worker (a syscall); keep it outside the lock.
        // A receiver dropped by a cancelled task is not a waiter any more.
        popped.into_iter().filter_map(|(_, tx)| tx.send(()).ok()).count() as u32
    }
}
