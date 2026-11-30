//! Virtualized `memory.atomic.wait` / `notify`: a waiting green thread becomes a
//! pending future instead of blocking its worker thread.
//!
//! The value check and the enqueue happen under the same lock that `notify`
//! takes, so a notify issued after the guest's store can never be missed.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::sync::oneshot;

pub const WAIT_OK: i32 = 0;
pub const WAIT_NOT_EQUAL: i32 = 1;
pub const WAIT_TIMED_OUT: i32 = 2;

type Queue = VecDeque<(u64, oneshot::Sender<()>)>;

#[derive(Default)]
pub struct Parker {
    queues: Mutex<HashMap<u64, Queue>>,
    next_id: AtomicU64,
}

impl Parker {
    pub async fn wait(&self, addr: u64, still_expected: impl FnOnce() -> bool, timeout: Option<Duration>) -> i32 {
        let (id, rx) = {
            let mut queues = self.queues.lock().unwrap();
            if !still_expected() {
                return WAIT_NOT_EQUAL;
            }
            let (tx, rx) = oneshot::channel();
            let id = self.next_id.fetch_add(1, Ordering::Relaxed);
            queues.entry(addr).or_default().push_back((id, tx));
            (id, rx)
        };
        let Some(timeout) = timeout else {
            let _ = rx.await;
            return WAIT_OK;
        };
        if tokio::time::timeout(timeout, rx).await.is_ok() {
            return WAIT_OK;
        }
        let mut queues = self.queues.lock().unwrap();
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
        let mut queues = self.queues.lock().unwrap();
        let Some(queue) = queues.get_mut(&addr) else {
            return 0;
        };
        let mut woken = 0;
        while woken < count {
            let Some((_, tx)) = queue.pop_front() else { break };
            // a receiver dropped by a cancelled task is not a waiter any more
            if tx.send(()).is_ok() {
                woken += 1;
            }
        }
        if queue.is_empty() {
            queues.remove(&addr);
        }
        woken
    }
}
