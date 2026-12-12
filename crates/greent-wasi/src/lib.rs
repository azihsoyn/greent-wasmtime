//! WASI preview 1 (`wasi_snapshot_preview1`) for guests that run every thread in
//! its own Store over one shared memory, as greent does.
//!
//! - One `WasiCtx` serves every thread: one descriptor table, args, env.
//! - Host calls copy between guest memory and host buffers; nothing borrows the
//!   shared memory across a system call, because other threads may write it.
//! - Calls that can block indefinitely (reading stdin, `poll_oneoff`) suspend
//!   only the calling green thread through [`WasiView::block_on`]. File reads,
//!   writes and syncs run on the calling worker by default (a 4 KiB read from
//!   the page cache takes about 1 µs there, and about 8 µs through the pool);
//!   [`WasiCtxBuilder::file_io_pool`] moves them to a pool of OS threads.
//! - Paths resolve with cap-std, so a guest cannot leave its preopened directories.
//! - Sockets: listening TCP sockets handed in by the embedder
//!   ([`WasiCtxBuilder::preopen_tcp_listener`]) and the connections accepted
//!   from them. Host sockets are non-blocking; a call that would block parks the
//!   green thread until a reactor thread (epoll / kqueue) reports readiness.

pub mod blocking;
mod errno;
mod fd;
mod memory;
mod p1;
pub mod reactor;

use std::future::Future;
use std::io;
use std::path::PathBuf;
use std::pin::Pin;
use std::time::Instant;

use cap_std::ambient_authority;
use wasmtime::{Caller, Linker};

pub use memory::GuestMemory;

use fd::{Desc, FdTable, Kind};

pub struct WasiCtx {
    memory: GuestMemory,
    /// NUL-terminated argv strings, argv[0] first.
    args: Vec<Vec<u8>>,
    /// NUL-terminated `KEY=VALUE` strings.
    env: Vec<Vec<u8>>,
    fds: FdTable,
    /// Origin of `CLOCK_MONOTONIC`.
    started: Instant,
    file_io_pool: bool,
}

#[derive(Default)]
pub struct WasiCtxBuilder {
    args: Vec<String>,
    env: Vec<(String, String)>,
    preopens: Vec<(PathBuf, String)>,
    listeners: Vec<std::net::TcpListener>,
    file_io_pool: bool,
}

impl WasiCtxBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn args(&mut self, args: impl IntoIterator<Item = String>) -> &mut Self {
        self.args.extend(args);
        self
    }

    pub fn env(&mut self, key: impl Into<String>, value: impl Into<String>) -> &mut Self {
        self.env.push((key.into(), value.into()));
        self
    }

    /// Gives the guest `host` under the name `guest`. Preopens take fds 3, 4, ...
    /// in the order they are added.
    pub fn preopen_dir(&mut self, host: impl Into<PathBuf>, guest: impl Into<String>) -> &mut Self {
        self.preopens.push((host.into(), guest.into()));
        self
    }

    /// Runs reads, writes and syncs of regular files on a pool of OS threads, so
    /// a slow disk or network file system stalls only the calling green thread.
    /// Off, they run on the calling worker, which is faster on a local disk.
    pub fn file_io_pool(&mut self, on: bool) -> &mut Self {
        self.file_io_pool = on;
        self
    }

    /// Gives the guest a listening socket. Sockets take the fds after the preopened directories.
    pub fn preopen_tcp_listener(&mut self, listener: std::net::TcpListener) -> &mut Self {
        self.listeners.push(listener);
        self
    }

    pub fn build(&self, memory: GuestMemory) -> io::Result<WasiCtx> {
        let fds = FdTable::default();
        let stdio = p1::RIGHTS_FD_READ | p1::RIGHTS_FD_WRITE | p1::RIGHTS_POLL_FD_READWRITE;
        for kind in [Kind::Stdin, Kind::Stdout, Kind::Stderr] {
            fds.insert(Desc::new(kind, 0, stdio, 0)).map_err(|_| io::Error::other("fd table full"))?;
        }
        for (host, guest) in &self.preopens {
            let dir = cap_std::fs::Dir::open_ambient_dir(host, ambient_authority())
                .map_err(|e| io::Error::new(e.kind(), format!("preopen {}: {e}", host.display())))?;
            let kind = Kind::Dir(fd::Dir { dir, preopen: Some(guest.clone().into_bytes()), listing: Default::default() });
            fds.insert(Desc::new(kind, 0, p1::DIR_RIGHTS, p1::DIR_RIGHTS | p1::FILE_RIGHTS))
                .map_err(|_| io::Error::other("fd table full"))?;
        }
        for l in &self.listeners {
            let l = l.try_clone()?;
            l.set_nonblocking(true)?;
            fds.insert(Desc::new(Kind::TcpListener(fd::Socket(l)), 0, p1::LISTENER_RIGHTS, 0))
                .map_err(|_| io::Error::other("fd table full"))?;
        }
        Ok(WasiCtx {
            memory,
            args: self.args.iter().map(|a| nul_terminated(a.as_bytes())).collect(),
            env: self.env.iter().map(|(k, v)| nul_terminated(format!("{k}={v}").as_bytes())).collect(),
            fds,
            started: Instant::now(),
            file_io_pool: self.file_io_pool,
        })
    }
}

fn nul_terminated(s: &[u8]) -> Vec<u8> {
    [s, &[0]].concat()
}

impl WasiCtx {
    pub fn memory(&self) -> &GuestMemory {
        &self.memory
    }

    /// Nanoseconds of `CLOCK_MONOTONIC`.
    pub fn monotonic_ns(&self) -> u64 {
        self.started.elapsed().as_nanos() as u64
    }
}

pub type BoxFuture = Pin<Box<dyn Future<Output = ()> + Send>>;

/// What the embedder provides: the shared context and how to suspend a green thread.
pub trait WasiView: Sized + Send + 'static {
    /// Lives as long as the guest: every thread's Store points at the same context.
    fn wasi(&self) -> &'static WasiCtx;

    /// Suspends the calling green thread, not its worker, until `fut` completes.
    fn block_on<F: Future + Send>(caller: &mut Caller<'_, Self>, fut: F) -> wasmtime::Result<F::Output> {
        let mut fut = std::pin::pin!(fut);
        caller.block_on_poll(|cx| fut.as_mut().poll(cx))
    }

    /// A timer that works on the embedder's executor.
    fn sleep_until(&self, deadline: Instant) -> BoxFuture;

    /// Runs a WASI call. `f` runs no wasm, touches no GC objects and suspends
    /// only through `block_on`, so an embedder may count the thread as
    /// stopped meanwhile (greent lets shared GC heap collections go on).
    fn host_call<R>(caller: &mut Caller<'_, Self>, f: impl FnOnce(&mut Caller<'_, Self>) -> R) -> R {
        f(caller)
    }
}

/// Defines every `wasi_snapshot_preview1` function except `proc_exit` and
/// `sched_yield`, which belong to the scheduler.
pub fn add_to_linker<T: WasiView>(linker: &mut Linker<T>) -> wasmtime::Result<()> {
    p1::add_to_linker(linker)
}
