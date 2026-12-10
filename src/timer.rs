//! Executor-agnostic timers: a few threads keep deadline heaps and wake wakers.
//! `memory.atomic.wait` timeouts and `poll_oneoff` use them.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::task::{Context, Poll, Waker};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

struct Entry {
    deadline: Instant,
    /// When the timer thread must have woken this entry: the deadline plus
    /// some slack, so one wake handles the many deadlines that fall close
    /// together (each `memory.atomic.wait` with a timeout adds one).
    latest: Instant,
    /// Emptied when the `Sleep` is dropped first (a wait woken by `notify`
    /// before its timeout), so the timer thread does not wake a task that
    /// has moved on, usually into its next wait.
    waker: Arc<Mutex<Option<Waker>>>,
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.deadline == other.deadline
    }
}
impl Eq for Entry {}
impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Entry {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.deadline.cmp(&other.deadline)
    }
}

/// Slack allowed past a deadline: an eighth of the timeout, at most this.
/// A timeout only promises not to end early.
const MAX_SLACK: Duration = Duration::from_millis(1);

struct Timers {
    heap: Mutex<BinaryHeap<Reverse<Entry>>>,
    /// New entries due later than `MAX_SLACK` from now, moved into `heap` by
    /// the timer thread at least every `MAX_SLACK`. Most are cancelled first
    /// (a wait woken by `notify` within microseconds) and never reach it.
    incoming: Mutex<Vec<Entry>>,
    changed: Condvar,
    /// When the timer thread will next wake (as an offset from `epoch`, in
    /// ns; u64::MAX while it waits for an entry), so a new entry that can wait
    /// until then needs no wake.
    wakes_at: std::sync::atomic::AtomicU64,
    epoch: Instant,
    /// Sleeps dropped before their deadline since the heap was last swept.
    /// Their entries stay in the heap until due; with long timeouts a guest
    /// that keeps cancelling waits would grow it without bound.
    cancelled: std::sync::atomic::AtomicUsize,
}

/// A heap this small is not worth sweeping.
const SWEEP_MIN: usize = 1024;

/// Timer shards, each with its own heap and thread, so that workers adding
/// timeouts at once do not contend for one lock.
const SHARDS: usize = 8;

/// The calling worker's shard (any shard off the workers).
fn timers() -> &'static Timers {
    static T: OnceLock<&'static [Timers]> = OnceLock::new();
    let all = T.get_or_init(|| {
        let epoch = Instant::now();
        let all: &'static [Timers] = Box::leak(
            (0..SHARDS)
                .map(|_| Timers {
                    heap: Mutex::default(),
                    incoming: Mutex::default(),
                    changed: Condvar::new(),
                    wakes_at: std::sync::atomic::AtomicU64::new(u64::MAX),
                    epoch,
                    cancelled: std::sync::atomic::AtomicUsize::new(0),
                })
                .collect(),
        );
        for t in all {
            std::thread::Builder::new().name("greent-timer".into()).spawn(move || run(t)).expect("spawn timer thread");
        }
        all
    });
    &all[crate::executor::current_worker().unwrap_or(0) % SHARDS]
}

fn run(t: &Timers) {
    let mut heap = t.heap.lock().unwrap();
    let mut batch = Vec::new();
    loop {
        std::mem::swap(&mut batch, &mut *t.incoming.lock().unwrap());
        heap.extend(batch.drain(..).filter(|e| e.waker.lock().unwrap().is_some()).map(Reverse));
        // Half the heap may be cancelled: drop those. At least that many
        // cancels paid for this pass, so each costs O(1) on average.
        if heap.len() >= SWEEP_MIN && t.cancelled.load(Ordering::Relaxed) >= heap.len() / 2 {
            t.cancelled.store(0, Ordering::Relaxed);
            heap.retain(|Reverse(e)| e.waker.lock().unwrap().is_some());
        }
        let now = Instant::now();
        while heap.peek().is_some_and(|Reverse(e)| e.deadline <= now) {
            let Reverse(e) = heap.pop().unwrap();
            let waker = e.waker.lock().unwrap().take();
            if let Some(w) = waker {
                w.wake();
            }
        }
        // Sleep until the entry that is due first must be woken; entries
        // due before then are woken by the same pass. The heap is ordered by
        // deadline, so the earliest `latest` is among the first few.
        let mut wake = heap.iter().take(64).map(|Reverse(e)| e.latest).min();
        if !t.incoming.lock().unwrap().is_empty() {
            wake = Some(wake.map_or(now + MAX_SLACK, |w| w.min(now + MAX_SLACK)));
        }
        heap = match wake {
            Some(wake) => {
                t.wakes_at.store((wake - t.epoch).as_nanos() as u64, Ordering::Relaxed);
                t.changed.wait_timeout(heap, wake.saturating_duration_since(now)).unwrap().0
            }
            None => {
                t.wakes_at.store(u64::MAX, Ordering::Relaxed);
                t.changed.wait(heap).unwrap()
            }
        };
    }
}

pub struct Sleep {
    deadline: Instant,
    registered: Option<(Arc<Mutex<Option<Waker>>>, &'static Timers)>,
}

impl Drop for Sleep {
    fn drop(&mut self) {
        if let Some((waker, t)) = &self.registered
            && waker.lock().unwrap().take().is_some()
        {
            t.cancelled.fetch_add(1, Ordering::Relaxed);
        }
    }
}

impl Future for Sleep {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if Instant::now() >= self.deadline {
            return Poll::Ready(());
        }
        // Register once: a waiting green thread is only polled again after a wake,
        // and a stale extra wake from the heap is harmless.
        if self.registered.is_none() {
            let waker = Arc::new(Mutex::new(Some(cx.waker().clone())));
            let t = timers();
            self.registered = Some((waker.clone(), t));
            let now = Instant::now();
            let slack = (self.deadline.saturating_duration_since(now) / 8).min(MAX_SLACK);
            let latest = self.deadline + slack;
            let entry = Entry { deadline: self.deadline, latest, waker };
            // Due well after the timer thread's next pass: leave it in
            // `incoming`, which that pass moves to the heap.
            let deferred = self.deadline.saturating_duration_since(now) > 2 * MAX_SLACK;
            let (heap, check) = if deferred {
                let first = {
                    let mut incoming = t.incoming.lock().unwrap();
                    incoming.push(entry);
                    incoming.len() == 1
                };
                // Only the first entry needs the thread to come round (within
                // MAX_SLACK); the later ones ride on that pass.
                if !first {
                    return Poll::Pending;
                }
                (t.heap.lock().unwrap(), now + MAX_SLACK)
            } else {
                let mut heap = t.heap.lock().unwrap();
                heap.push(Reverse(entry));
                (heap, latest)
            };
            // Decided under the heap lock, which the timer thread holds from
            // its look at `incoming` until it sleeps (and sets `wakes_at` under):
            // either it has not looked yet and will see this entry, or it
            // sleeps until `wakes_at` and this notify reaches it. It needs a
            // wake (a syscall) only if it would otherwise sleep past `check`.
            if ((check - t.epoch).as_nanos() as u64) < t.wakes_at.load(Ordering::Relaxed) {
                t.changed.notify_one();
            }
            drop(heap);
        }
        Poll::Pending
    }
}

pub fn sleep(d: Duration) -> Sleep {
    sleep_until(Instant::now() + d)
}

pub fn sleep_until(deadline: Instant) -> Sleep {
    Sleep { deadline, registered: None }
}

pub struct Timeout<F> {
    inner: F,
    sleep: Sleep,
}

impl<F: Future + Unpin> Future for Timeout<F> {
    type Output = Option<F::Output>;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        if let Poll::Ready(v) = Pin::new(&mut self.inner).poll(cx) {
            return Poll::Ready(Some(v));
        }
        match Pin::new(&mut self.sleep).poll(cx) {
            Poll::Ready(()) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }
}

/// `None` if `d` elapsed before `inner` completed.
pub fn timeout<F: Future + Unpin>(d: Duration, inner: F) -> Timeout<F> {
    Timeout { inner, sleep: sleep(d) }
}
