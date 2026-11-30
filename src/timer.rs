//! Executor-agnostic timers: one thread keeps a deadline heap and wakes wakers.
//! Only `memory.atomic.wait` timeouts and `poll_oneoff` use it, so a single
//! global thread suffices.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Condvar, Mutex, OnceLock};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

struct Entry {
    deadline: Instant,
    waker: Waker,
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

struct Timers {
    heap: Mutex<BinaryHeap<Reverse<Entry>>>,
    changed: Condvar,
}

fn timers() -> &'static Timers {
    static T: OnceLock<&'static Timers> = OnceLock::new();
    T.get_or_init(|| {
        let t: &'static Timers =
            Box::leak(Box::new(Timers { heap: Mutex::default(), changed: Condvar::new() }));
        std::thread::Builder::new().name("greent-timer".into()).spawn(move || run(t)).expect("spawn timer thread");
        t
    })
}

fn run(t: &Timers) {
    let mut heap = t.heap.lock().unwrap();
    loop {
        let now = Instant::now();
        while heap.peek().is_some_and(|Reverse(e)| e.deadline <= now) {
            let Reverse(e) = heap.pop().unwrap();
            e.waker.wake();
        }
        heap = match heap.peek() {
            Some(Reverse(e)) => {
                let wait = e.deadline - now;
                t.changed.wait_timeout(heap, wait).unwrap().0
            }
            None => t.changed.wait(heap).unwrap(),
        };
    }
}

pub struct Sleep {
    deadline: Instant,
    registered: bool,
}

impl Future for Sleep {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if Instant::now() >= self.deadline {
            return Poll::Ready(());
        }
        // Register once: a waiting green thread is only polled again after a wake,
        // and a stale extra wake from the heap is harmless.
        if !self.registered {
            self.registered = true;
            let t = timers();
            t.heap.lock().unwrap().push(Reverse(Entry { deadline: self.deadline, waker: cx.waker().clone() }));
            t.changed.notify_one();
        }
        Poll::Pending
    }
}

pub fn sleep(d: Duration) -> Sleep {
    sleep_until(Instant::now() + d)
}

pub fn sleep_until(deadline: Instant) -> Sleep {
    Sleep { deadline, registered: false }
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
