//! The descriptor table. Every thread of the guest shares one table, so a file
//! opened on one thread can be read on another, as with POSIX threads.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, AtomicU64, Ordering};

use std::os::fd::AsRawFd;

use parking_lot::{Mutex, RwLock};

use crate::errno::{BADF, Errno, MFILE};

/// wasi-libc treats fds above `i32::MAX` as invalid.
const MAX_FDS: usize = i32::MAX as usize;

pub enum Kind {
    Stdin,
    Stdout,
    Stderr,
    File(cap_std::fs::File),
    Dir(Dir),
    TcpListener(Socket<std::net::TcpListener>),
    TcpStream(Socket<std::net::TcpStream>),
}

/// A host socket in non-blocking mode: a call that would block waits for
/// readiness in the reactor instead of blocking the worker.
pub struct Socket<S: AsRawFd>(pub S);

impl<S: AsRawFd> Drop for Socket<S> {
    fn drop(&mut self) {
        crate::reactor::forget(self.0.as_raw_fd());
    }
}

pub struct Dir {
    pub dir: cap_std::fs::Dir,
    /// Guest path of a preopened directory, as `fd_prestat_dir_name` reports it.
    pub preopen: Option<Vec<u8>>,
    /// `fd_readdir` listing taken at cookie 0, so later calls continue the same
    /// snapshot instead of listing the directory again for every buffer.
    pub listing: Mutex<Vec<DirEntry>>,
}

pub struct DirEntry {
    pub name: Vec<u8>,
    pub ino: u64,
    pub filetype: u8,
}

pub struct Desc {
    pub kind: Kind,
    pub fdflags: AtomicU16,
    pub rights_base: AtomicU64,
    pub rights_inheriting: AtomicU64,
}

impl Desc {
    pub fn new(kind: Kind, fdflags: u16, rights_base: u64, rights_inheriting: u64) -> Self {
        Desc {
            kind,
            fdflags: AtomicU16::new(fdflags),
            rights_base: AtomicU64::new(rights_base),
            rights_inheriting: AtomicU64::new(rights_inheriting),
        }
    }

    pub fn fdflags(&self) -> u16 {
        self.fdflags.load(Ordering::Relaxed)
    }
}

#[derive(Default)]
struct Slots {
    slots: Vec<Option<Arc<Desc>>>,
    /// Closed slots below `slots.len()`, lowest first, so new fds reuse the
    /// lowest free number as POSIX does.
    free: BinaryHeap<Reverse<u32>>,
}

#[derive(Default)]
pub struct FdTable {
    inner: RwLock<Slots>,
}

impl FdTable {
    pub fn get(&self, fd: i32) -> Result<Arc<Desc>, Errno> {
        let inner = self.inner.read();
        usize::try_from(fd).ok().and_then(|i| inner.slots.get(i)?.clone()).ok_or(BADF)
    }

    pub fn insert(&self, desc: Desc) -> Result<u32, Errno> {
        let mut inner = self.inner.write();
        let desc = Some(Arc::new(desc));
        if let Some(Reverse(fd)) = inner.free.pop() {
            inner.slots[fd as usize] = desc;
            return Ok(fd);
        }
        if inner.slots.len() >= MAX_FDS {
            return Err(MFILE);
        }
        inner.slots.push(desc);
        Ok(inner.slots.len() as u32 - 1)
    }

    /// The descriptor stays alive until other threads using it finish their call.
    pub fn remove(&self, fd: i32) -> Result<Arc<Desc>, Errno> {
        let mut inner = self.inner.write();
        let i = usize::try_from(fd).map_err(|_| BADF)?;
        let desc = inner.slots.get_mut(i).and_then(Option::take).ok_or(BADF)?;
        inner.free.push(Reverse(i as u32));
        Ok(desc)
    }

    /// Moves `from` onto `to`, closing what `to` held. Both must be open.
    pub fn renumber(&self, from: i32, to: i32) -> Result<(), Errno> {
        let mut inner = self.inner.write();
        let (Ok(f), Ok(t)) = (usize::try_from(from), usize::try_from(to)) else { return Err(BADF) };
        if !matches!(inner.slots.get(f), Some(Some(_))) || !matches!(inner.slots.get(t), Some(Some(_))) {
            return Err(BADF);
        }
        if f != t {
            inner.slots[t] = inner.slots[f].take();
            inner.free.push(Reverse(f as u32));
        }
        Ok(())
    }
}
