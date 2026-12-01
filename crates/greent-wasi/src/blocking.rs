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
        if st.idle > 0 {
            self.work.notify_one();
        } else if st.threads < MAX_THREADS {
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
