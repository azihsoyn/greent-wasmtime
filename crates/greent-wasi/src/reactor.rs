//! Readiness for sockets and stdin without blocking a worker: one thread waits
//! in epoll / kqueue (the `polling` crate) and wakes the green threads that
//! wait on a descriptor. A descriptor is registered (oneshot) while green
//! threads wait on it and removed when the last one is woken.

use std::collections::HashMap;
use std::future::Future;
use std::io;
use std::os::fd::{BorrowedFd, RawFd};
use std::pin::Pin;
use std::sync::OnceLock;
use std::task::{Context, Poll, Waker};

use parking_lot::Mutex;
use polling::{Event, Events, Poller};

#[derive(Default)]
struct Waiters {
    readers: Vec<Waker>,
    writers: Vec<Waker>,
}

impl Waiters {
    fn interest(&self, fd: RawFd) -> Event {
        let key = fd as usize;
        match (!self.readers.is_empty(), !self.writers.is_empty()) {
            (true, true) => Event::all(key),
            (true, false) => Event::readable(key),
            (false, true) => Event::writable(key),
            (false, false) => Event::none(key),
        }
    }
}

struct Reactor {
    poller: Poller,
    /// Descriptors added to the poller, with the green threads waiting on them.
    fds: Mutex<HashMap<RawFd, Waiters>>,
}

static REACTOR: OnceLock<&'static Reactor> = OnceLock::new();

fn reactor() -> &'static Reactor {
    REACTOR.get_or_init(|| {
        let r: &'static Reactor =
            Box::leak(Box::new(Reactor { poller: Poller::new().expect("create poller"), fds: Mutex::default() }));
        std::thread::Builder::new().name("greent-wasi-reactor".into()).spawn(move || r.run()).expect("spawn reactor");
        r
    })
}

impl Reactor {
    fn run(&self) {
        let mut events = Events::new();
        loop {
            events.clear();
            if let Err(e) = self.poller.wait(&mut events, None) {
                if e.kind() != io::ErrorKind::Interrupted {
                    panic!("greent-wasi reactor: {e}");
                }
                continue;
            }
            let mut fds = self.fds.lock();
            for ev in events.iter() {
                let fd = ev.key as RawFd;
                let Some(w) = fds.get_mut(&fd) else { continue };
                // Hang-ups and errors arrive as readable and/or writable; waking both
                // sides lets each waiter retry and see the error itself.
                if ev.readable || ev.is_err().unwrap_or(false) {
                    w.readers.drain(..).for_each(Waker::wake);
                }
                if ev.writable || ev.is_err().unwrap_or(false) {
                    w.writers.drain(..).for_each(Waker::wake);
                }
                // SAFETY: registered descriptors are deleted before they close (`forget`).
                let borrowed = unsafe { BorrowedFd::borrow_raw(fd) };
                if w.readers.is_empty() && w.writers.is_empty() {
                    // Nobody waits any more: drop the registration (the next wait adds it
                    // again), so idle connections cost the poller nothing.
                    fds.remove(&fd);
                    let _ = self.poller.delete(borrowed);
                } else {
                    let _ = self.poller.modify(borrowed, w.interest(fd));
                }
            }
        }
    }

    /// Returns false if the descriptor cannot be polled (a regular file), which
    /// means it is always ready.
    fn wait(&self, fd: RawFd, write: bool, waker: &Waker) -> bool {
        let mut fds = self.fds.lock();
        let new = !fds.contains_key(&fd);
        let w = fds.entry(fd).or_default();
        let list = if write { &mut w.writers } else { &mut w.readers };
        if !list.iter().any(|x| x.will_wake(waker)) {
            list.push(waker.clone());
        }
        let interest = w.interest(fd);
        let r = if new {
            // SAFETY: the owner calls `forget` before closing the descriptor.
            unsafe { self.poller.add(fd, interest) }
        } else {
            // SAFETY: as above.
            self.poller.modify(unsafe { BorrowedFd::borrow_raw(fd) }, interest)
        };
        if r.is_err() {
            fds.remove(&fd);
            return false;
        }
        true
    }

    fn forget(&self, fd: RawFd) {
        if self.fds.lock().remove(&fd).is_some() {
            // SAFETY: the descriptor is still open; the caller closes it afterwards.
            let _ = self.poller.delete(unsafe { BorrowedFd::borrow_raw(fd) });
        }
    }
}

/// Completes after `fd` was reported ready once (or at once if it cannot be
/// polled). The caller retries its operation and waits again on `WouldBlock`.
pub fn ready(fd: RawFd, write: bool) -> Ready {
    Ready { fd, write, registered: false }
}

pub struct Ready {
    fd: RawFd,
    write: bool,
    registered: bool,
}

impl Future for Ready {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.registered {
            return Poll::Ready(());
        }
        self.registered = true;
        if reactor().wait(self.fd, self.write, cx.waker()) { Poll::Pending } else { Poll::Ready(()) }
    }
}

/// Must be called before a descriptor that may have been waited on closes.
pub fn forget(fd: RawFd) {
    if let Some(r) = REACTOR.get() {
        r.forget(fd);
    }
}
