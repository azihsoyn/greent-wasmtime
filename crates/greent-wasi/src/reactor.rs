//! Readiness for sockets and stdin without blocking a worker: one thread waits
//! in epoll / kqueue (the `polling` crate) and wakes the green threads that
//! wait on a descriptor.
//!
//! A descriptor is registered edge-triggered the first time a green thread
//! waits on it and stays registered until `forget`, so waiting makes no system
//! call. An edge that comes while nobody waits is kept as a flag, which the next
//! wait takes and returns at once; an edge that wakes waiters is used up by
//! them. So after a wake the caller must retry its operation until it would
//! block again, as with any edge-triggered readiness: with several green
//! threads on one descriptor, one that got `WouldBlock` but had not started to
//! wait when the edge came is not woken by it.
//!
//! Each registration has its own key. The reactor thread may have taken an edge
//! from the kernel, but not handled it yet, when the descriptor closes and a new
//! one gets its number; by the key it drops such an edge.
//!
//! The waiters are kept in shards by descriptor, each with its own lock, so
//! the workers and the reactor thread do not queue on one lock.

use std::collections::HashMap;
use std::future::Future;
use std::io;
use std::os::fd::{BorrowedFd, RawFd};
use std::pin::Pin;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::task::{Context, Poll, Waker};

use parking_lot::Mutex;
use polling::{Event, Events, PollMode, Poller};

#[derive(Default)]
struct Waiters {
    /// The key of this registration.
    key: usize,
    readers: Vec<Waker>,
    writers: Vec<Waker>,
    /// An edge came while nobody waited on that side.
    readable: bool,
    writable: bool,
    /// The registration includes writability (added the first time a writer
    /// waits: most descriptors are only ever waited on for reading, and a
    /// writable edge after every send would wake the reactor for nothing).
    write_interest: bool,
}

/// Shards of the waiters (a power of two).
const SHARDS: usize = 64;

struct Reactor {
    poller: Poller,
    /// Registered descriptors, with the green threads waiting on them, in
    /// shards by descriptor.
    fds: [Mutex<HashMap<RawFd, Waiters>>; SHARDS],
    /// Registrations so far, which makes their keys differ.
    registrations: AtomicU32,
}

static REACTOR: OnceLock<&'static Reactor> = OnceLock::new();

fn reactor() -> &'static Reactor {
    REACTOR.get_or_init(|| {
        let r: &'static Reactor = Box::leak(Box::new(Reactor {
            poller: Poller::new().expect("create poller"),
            fds: std::array::from_fn(|_| Mutex::default()),
            registrations: AtomicU32::new(0),
        }));
        std::thread::Builder::new().name("greent-wasi-reactor".into()).spawn(move || r.run()).expect("spawn reactor");
        r
    })
}

/// The descriptor in the low half, the number of the registration in the high one.
fn key(fd: RawFd, registration: u32) -> usize {
    const { assert!(usize::BITS == 64) };
    (registration as usize) << 32 | fd as usize
}

fn interest(key: usize, write: bool) -> Event {
    if write { Event::all(key) } else { Event::readable(key) }
}

enum Wait {
    /// An edge came since the last wait: retry now.
    Ready,
    /// Woken by the next edge.
    Pending,
    /// The descriptor cannot be polled (a regular file): it is always ready.
    Unpollable,
}

impl Reactor {
    fn shard(&self, fd: RawFd) -> &Mutex<HashMap<RawFd, Waiters>> {
        &self.fds[fd as usize & (SHARDS - 1)]
    }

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
            for ev in events.iter() {
                let fd = ev.key as u32 as RawFd;
                let mut fds = self.shard(fd).lock();
                let Some(w) = fds.get_mut(&fd).filter(|w| w.key == ev.key) else { continue };
                // Hang-ups and errors arrive as readable and/or writable; waking both
                // sides lets each waiter retry and see the error itself.
                let err = ev.is_err().unwrap_or(false);
                if ev.readable || err {
                    if w.readers.is_empty() {
                        w.readable = true;
                    } else {
                        w.readers.drain(..).for_each(Waker::wake);
                    }
                }
                if ev.writable || err {
                    if w.writers.is_empty() {
                        w.writable = true;
                    } else {
                        w.writers.drain(..).for_each(Waker::wake);
                    }
                }
            }
        }
    }

    fn wait(&self, fd: RawFd, write: bool, waker: &Waker) -> Wait {
        let mut fds = self.shard(fd).lock();
        let w = match fds.get_mut(&fd) {
            Some(w) => w,
            None => {
                let key = key(fd, self.registrations.fetch_add(1, Ordering::Relaxed));
                // SAFETY: the owner calls `forget` before closing the descriptor.
                if unsafe { self.poller.add_with_mode(fd, interest(key, write), PollMode::Edge) }.is_err() {
                    return Wait::Unpollable;
                }
                fds.entry(fd).or_insert(Waiters { key, write_interest: write, ..Waiters::default() })
            }
        };
        if write && !w.write_interest {
            // SAFETY: as above.
            let borrowed = unsafe { BorrowedFd::borrow_raw(fd) };
            if self.poller.modify_with_mode(borrowed, interest(w.key, true), PollMode::Edge).is_err() {
                return Wait::Unpollable;
            }
            w.write_interest = true;
        }
        let (flag, list) = if write { (&mut w.writable, &mut w.writers) } else { (&mut w.readable, &mut w.readers) };
        if std::mem::take(flag) {
            return Wait::Ready;
        }
        if !list.iter().any(|x| x.will_wake(waker)) {
            list.push(waker.clone());
        }
        Wait::Pending
    }

    /// A waiter gave up (a timeout won): later edges are kept for the next
    /// wait instead of being used up on it.
    fn unwait(&self, fd: RawFd, write: bool, waker: &Waker) {
        if let Some(w) = self.shard(fd).lock().get_mut(&fd) {
            let list = if write { &mut w.writers } else { &mut w.readers };
            list.retain(|x| !x.will_wake(waker));
        }
    }

    fn forget(&self, fd: RawFd) {
        if self.shard(fd).lock().remove(&fd).is_some() {
            // SAFETY: the descriptor is still open; the caller closes it afterwards.
            let _ = self.poller.delete(unsafe { BorrowedFd::borrow_raw(fd) });
        }
    }
}

/// Completes after an edge on `fd` since the last wait on it (or at once if it
/// cannot be polled). The caller retries its operation and waits again on
/// `WouldBlock`.
pub fn ready(fd: RawFd, write: bool) -> Ready {
    Ready { fd, write, state: State::New }
}

pub struct Ready {
    fd: RawFd,
    write: bool,
    state: State,
}

enum State {
    New,
    /// Registered with this waker.
    Waiting(Waker),
    Done,
}

impl Future for Ready {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        match self.state {
            State::New => match reactor().wait(self.fd, self.write, cx.waker()) {
                Wait::Pending => {
                    self.state = State::Waiting(cx.waker().clone());
                    Poll::Pending
                }
                Wait::Ready | Wait::Unpollable => {
                    self.state = State::Done;
                    Poll::Ready(())
                }
            },
            // Polled again: woken by an edge (or, among other futures, by
            // something else, which the caller's retry sorts out).
            State::Waiting(_) | State::Done => {
                self.state = State::Done;
                Poll::Ready(())
            }
        }
    }
}

impl Drop for Ready {
    fn drop(&mut self) {
        if let State::Waiting(waker) = &self.state
            && let Some(r) = REACTOR.get()
        {
            r.unwait(self.fd, self.write, waker);
        }
    }
}

/// Must be called before a descriptor that may have been waited on closes:
/// the registration stays until then, and a new descriptor with the same
/// number would otherwise inherit it.
pub fn forget(fd: RawFd) {
    if let Some(r) = REACTOR.get() {
        r.forget(fd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::os::fd::AsRawFd;
    use std::os::unix::net::UnixStream;
    use std::sync::Arc;
    use std::task::Wake;
    use std::time::{Duration, Instant};

    struct Unpark {
        thread: std::thread::Thread,
        woken: std::sync::atomic::AtomicBool,
    }
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.woken.store(true, std::sync::atomic::Ordering::SeqCst);
            self.thread.unpark();
        }
    }

    /// Polls `ready` once, then again only when woken, for at most `limit`.
    fn wait(fd: RawFd, write: bool, limit: Duration) -> bool {
        let unpark = Arc::new(Unpark { thread: std::thread::current(), woken: Default::default() });
        let waker = Waker::from(unpark.clone());
        let mut cx = Context::from_waker(&waker);
        let mut f = ready(fd, write);
        if Pin::new(&mut f).poll(&mut cx).is_ready() {
            return true;
        }
        let end = Instant::now() + limit;
        while !unpark.woken.load(std::sync::atomic::Ordering::SeqCst) {
            let now = Instant::now();
            if now >= end {
                return false;
            }
            std::thread::park_timeout(end - now);
        }
        Pin::new(&mut f).poll(&mut cx).is_ready()
    }

    const SOON: Duration = Duration::from_secs(5);
    const NOT_YET: Duration = Duration::from_millis(100);

    fn pair() -> (UnixStream, UnixStream) {
        let (a, b) = UnixStream::pair().unwrap();
        a.set_nonblocking(true).unwrap();
        (a, b)
    }

    fn drain(s: &mut UnixStream) {
        let mut buf = [0u8; 64];
        while s.read(&mut buf).is_ok() {}
    }

    #[test]
    fn data_before_the_first_wait_is_ready() {
        let (a, mut b) = pair();
        b.write_all(b"x").unwrap();
        assert!(wait(a.as_raw_fd(), false, SOON));
        forget(a.as_raw_fd());
    }

    #[test]
    fn an_edge_while_nobody_waits_is_kept_for_the_next_wait() {
        let (mut a, mut b) = pair();
        let fd = a.as_raw_fd();
        assert!(!wait(fd, false, NOT_YET), "nothing to read yet");
        b.write_all(b"1").unwrap();
        assert!(wait(fd, false, SOON));
        drain(&mut a);
        // Arrives between `WouldBlock` and the next wait.
        b.write_all(b"2").unwrap();
        std::thread::sleep(NOT_YET);
        assert!(wait(fd, false, SOON));
        drain(&mut a);
        assert!(!wait(fd, false, NOT_YET), "the edge was used up");
        forget(fd);
    }

    #[test]
    fn a_waiter_that_gave_up_does_not_use_up_an_edge() {
        let (a, mut b) = pair();
        let fd = a.as_raw_fd();
        assert!(!wait(fd, false, NOT_YET));
        b.write_all(b"x").unwrap();
        std::thread::sleep(NOT_YET);
        assert!(wait(fd, false, SOON));
        forget(fd);
    }

    /// The reactor may have taken an edge from the kernel, but not handled it,
    /// when the descriptor closes and a new one gets its number.
    #[test]
    fn an_edge_of_a_closed_descriptor_does_not_reach_the_next_one() {
        let mut reused = 0;
        for i in 0..20_000 {
            let (a, mut b) = pair();
            let fd = a.as_raw_fd();
            assert!(!wait(fd, false, Duration::ZERO), "round {i}: nothing to read yet");
            b.write_all(b"x").unwrap();
            forget(fd);
            drop(a);
            let (a, _b) = pair();
            reused += u32::from(a.as_raw_fd() == fd);
            let woken = wait(a.as_raw_fd(), false, Duration::from_micros(20));
            assert!(!woken, "round {i}: an edge of the closed one");
            forget(a.as_raw_fd());
        }
        assert!(reused > 0, "no descriptor number was used again");
    }

    #[test]
    fn a_waiter_is_woken_by_an_edge() {
        let (a, b) = pair();
        let fd = a.as_raw_fd();
        let writer = std::thread::spawn(move || {
            std::thread::sleep(NOT_YET);
            (&b).write_all(b"x").unwrap();
            b
        });
        assert!(wait(fd, false, SOON));
        writer.join().unwrap();
        forget(fd);
    }

    #[test]
    fn a_reused_descriptor_number_is_registered_again() {
        let (a, b) = pair();
        let fd = a.as_raw_fd();
        assert!(!wait(fd, false, NOT_YET));
        forget(fd);
        drop((a, b));
        let (c, mut d) = pair();
        d.write_all(b"x").unwrap();
        assert!(wait(c.as_raw_fd(), false, SOON));
        forget(c.as_raw_fd());
    }

    #[test]
    fn waiting_to_write_after_reading_adds_writability() {
        let (a, _b) = pair();
        let fd = a.as_raw_fd();
        assert!(!wait(fd, false, NOT_YET));
        assert!(wait(fd, true, SOON), "an empty socket is writable");
        forget(fd);
    }
}
