//! A pool of OS threads for calls that may block for a long time (file I/O on a
//! slow disk or a network file system, reading stdin), so that the green
//! thread waits instead of its worker. Threads start on demand, up to
//! `MAX_THREADS`, and exit after `IDLE_TIMEOUT` without work.

use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::sync::OnceLock;
use std::task::{Context, Poll};
use std::time::Duration;

use parking_lot::{Condvar, Mutex};

/// Beyond this, calls queue up; stdin readers and stuck network file systems
/// can hold threads for a long time, so leave room.
const MAX_THREADS: usize = 512;
const IDLE_TIMEOUT: Duration = Duration::from_secs(10);

type Job = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct State {
    queue: VecDeque<Job>,
    threads: usize,
    idle: usize,
}

struct Pool {
    state: Mutex<State>,
    work: Condvar,
}

fn pool() -> &'static Pool {
    static P: OnceLock<Pool> = OnceLock::new();
    P.get_or_init(|| Pool { state: Mutex::default(), work: Condvar::new() })
}

impl Pool {
    fn submit(&'static self, job: Job) {
        let mut st = self.state.lock();
        st.queue.push_back(job);
        // A notified thread counts as idle until it wakes and takes a job, so
        // compare the jobs waiting with the idle threads, not just "any idle":
        // two jobs submitted before one idle thread wakes need a second thread.
        if st.idle > 0 {
            self.work.notify_one();
        }
        if st.queue.len() > st.idle && st.threads < MAX_THREADS {
            st.threads += 1;
            std::thread::Builder::new()
                .name("greent-wasi-blocking".into())
                .spawn(move || self.run())
                .expect("spawn blocking thread");
        }
    }

    fn run(&self) {
        let mut st = self.state.lock();
        loop {
            if let Some(job) = st.queue.pop_front() {
                drop(st);
                job();
                st = self.state.lock();
                continue;
            }
            st.idle += 1;
            let timed_out = self.work.wait_for(&mut st, IDLE_TIMEOUT).timed_out();
            st.idle -= 1;
            if timed_out && st.queue.is_empty() {
                st.threads -= 1;
                return;
            }
        }
    }
}

/// Runs `f` on the blocking pool; the returned future completes with its result.
pub fn run<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> Recv<R> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    pool().submit(Box::new(move || {
        let _ = tx.send(f());
    }));
    Recv(rx)
}

pub struct Recv<R>(tokio::sync::oneshot::Receiver<R>);

impl<R> Future for Recv<R> {
    type Output = R;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<R> {
        Pin::new(&mut self.0).poll(cx).map(|r| r.expect("blocking job finished"))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    /// A job queued right behind a long one, while one pool thread is idle,
    /// does not wait for the long one (it used to: the second notify found
    /// no waiter and no thread was started).
    #[test]
    fn a_job_behind_a_long_one_gets_its_own_thread() {
        for _ in 0..50 {
            // Leave a thread idle in the pool.
            futures_block_on(super::run(|| ()));
            std::thread::sleep(Duration::from_millis(5));
            let (release, held) = mpsc::channel::<()>();
            let long = super::run(move || held.recv().ok());
            let short = super::run(|| ());
            let done = futures_block_on_for(short, Duration::from_secs(2)).is_some();
            // Released either way, so a failure does not leave the test stuck.
            release.send(()).unwrap();
            futures_block_on(long);
            assert!(done, "the short job waited for the long one");
        }
    }

    fn futures_block_on<F: std::future::Future>(f: F) -> F::Output {
        futures_block_on_for(f, Duration::MAX).expect("no time limit")
    }

    /// Polls a future on this thread until it completes or `limit` passes.
    fn futures_block_on_for<F: std::future::Future>(f: F, limit: Duration) -> Option<F::Output> {
        use std::sync::Arc;
        use std::task::{Context, Poll, Wake, Waker};
        struct Unpark(std::thread::Thread);
        impl Wake for Unpark {
            fn wake(self: Arc<Self>) {
                self.0.unpark();
            }
        }
        let waker = Waker::from(Arc::new(Unpark(std::thread::current())));
        let mut cx = Context::from_waker(&waker);
        let mut f = std::pin::pin!(f);
        let start = Instant::now();
        loop {
            if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
                return Some(v);
            }
            if start.elapsed() >= limit {
                return None;
            }
            std::thread::park_timeout(Duration::from_millis(100));
        }
    }
}
