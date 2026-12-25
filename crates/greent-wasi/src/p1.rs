//! The `wasi_snapshot_preview1` functions. Struct layouts follow
//! WebAssembly/WASI `legacy/preview1/witx/typenames.witx`.

use std::ffi::OsStr;
use std::future::Future;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::task::{Context, Poll};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{FileType, FileTypeExt, Metadata, MetadataExt, OpenOptions, OpenOptionsExt};
use fs_set_times::SetTimes;
use rustix::fs::DirEntryExt;
use wasmtime::{Caller, Linker};

use crate::errno::*;
use crate::fd::{self, Desc, Kind};
use crate::memory::GuestMemory;
use crate::{blocking, reactor};
use crate::{WasiCtx, WasiView};

const WASI: &str = "wasi_snapshot_preview1";

const CLOCK_REALTIME: u32 = 0;
const CLOCK_MONOTONIC: u32 = 1;

const FILETYPE_UNKNOWN: u8 = 0;
const FILETYPE_BLOCK_DEVICE: u8 = 1;
const FILETYPE_CHARACTER_DEVICE: u8 = 2;
const FILETYPE_DIRECTORY: u8 = 3;
const FILETYPE_REGULAR_FILE: u8 = 4;
const FILETYPE_SOCKET_STREAM: u8 = 6;
const FILETYPE_SYMBOLIC_LINK: u8 = 7;

const FDFLAGS_APPEND: u16 = 1 << 0;
const FDFLAGS_DSYNC: u16 = 1 << 1;
const FDFLAGS_NONBLOCK: u16 = 1 << 2;
const FDFLAGS_RSYNC: u16 = 1 << 3;
const FDFLAGS_SYNC: u16 = 1 << 4;

const OFLAGS_CREAT: u16 = 1 << 0;
const OFLAGS_DIRECTORY: u16 = 1 << 1;
const OFLAGS_EXCL: u16 = 1 << 2;
const OFLAGS_TRUNC: u16 = 1 << 3;

const LOOKUP_SYMLINK_FOLLOW: u32 = 1 << 0;

const FSTFLAGS_ATIM: u16 = 1 << 0;
const FSTFLAGS_ATIM_NOW: u16 = 1 << 1;
const FSTFLAGS_MTIM: u16 = 1 << 2;
const FSTFLAGS_MTIM_NOW: u16 = 1 << 3;

const WHENCE_SET: u8 = 0;
const WHENCE_CUR: u8 = 1;
const WHENCE_END: u8 = 2;

const EVENTTYPE_CLOCK: u8 = 0;
const EVENTTYPE_FD_READ: u8 = 1;
const EVENTTYPE_FD_WRITE: u8 = 2;
const SUBCLOCKFLAGS_ABSTIME: u16 = 1 << 0;

const RIGHTS_FD_DATASYNC: u64 = 1 << 0;
pub(crate) const RIGHTS_FD_READ: u64 = 1 << 1;
const RIGHTS_FD_SEEK: u64 = 1 << 2;
const RIGHTS_FD_FDSTAT_SET_FLAGS: u64 = 1 << 3;
const RIGHTS_FD_SYNC: u64 = 1 << 4;
const RIGHTS_FD_TELL: u64 = 1 << 5;
pub(crate) const RIGHTS_FD_WRITE: u64 = 1 << 6;
const RIGHTS_FD_ADVISE: u64 = 1 << 7;
const RIGHTS_FD_ALLOCATE: u64 = 1 << 8;
const RIGHTS_FD_READDIR: u64 = 1 << 14;
const RIGHTS_FD_FILESTAT_GET: u64 = 1 << 21;
const RIGHTS_FD_FILESTAT_SET_SIZE: u64 = 1 << 22;
const RIGHTS_FD_FILESTAT_SET_TIMES: u64 = 1 << 23;
const RIGHTS_PATH_FILESTAT_SET_SIZE: u64 = 1 << 19;
pub(crate) const RIGHTS_POLL_FD_READWRITE: u64 = 1 << 27;
/// `path_create_directory` (bit 9) to `path_filestat_set_times` (bit 20), except
/// `fd_readdir` (bit 14), plus `path_symlink`, `path_remove_directory` and
/// `path_unlink_file` (bits 24-26).
const RIGHTS_PATH_ALL: u64 = (0x1F_FE00 & !RIGHTS_FD_READDIR) | (0b111 << 24);

pub(crate) const FILE_RIGHTS: u64 = RIGHTS_FD_DATASYNC
    | RIGHTS_FD_READ
    | RIGHTS_FD_SEEK
    | RIGHTS_FD_FDSTAT_SET_FLAGS
    | RIGHTS_FD_SYNC
    | RIGHTS_FD_TELL
    | RIGHTS_FD_WRITE
    | RIGHTS_FD_ADVISE
    | RIGHTS_FD_ALLOCATE
    | RIGHTS_FD_FILESTAT_GET
    | RIGHTS_FD_FILESTAT_SET_SIZE
    | RIGHTS_FD_FILESTAT_SET_TIMES
    | RIGHTS_POLL_FD_READWRITE;
pub(crate) const DIR_RIGHTS: u64 = RIGHTS_FD_FDSTAT_SET_FLAGS
    | RIGHTS_FD_SYNC
    | RIGHTS_FD_ADVISE
    | RIGHTS_FD_READDIR
    | RIGHTS_FD_FILESTAT_GET
    | RIGHTS_FD_FILESTAT_SET_TIMES
    | RIGHTS_PATH_ALL;

const IOVEC_SIZE: u32 = 8;
const FDSTAT_SIZE: usize = 24;
const FILESTAT_SIZE: usize = 64;
const PRESTAT_SIZE: usize = 8;
const DIRENT_SIZE: usize = 24;
const SUBSCRIPTION_SIZE: u32 = 48;
const EVENT_SIZE: usize = 32;
/// Upper bound on one read or write: the guest picks the iovec lengths, and a
/// short read or write is always allowed.
const MAX_IO_BYTES: usize = 64 << 20;
const RANDOM_CHUNK: usize = 64 << 10;

/// Why a call did not succeed: an errno for the guest, or a trap (a bad guest pointer).
enum Fail {
    Errno(Errno),
    Trap(wasmtime::Error),
}

impl From<wasmtime::Error> for Fail {
    fn from(e: wasmtime::Error) -> Self {
        Fail::Trap(e)
    }
}

impl From<io::Error> for Fail {
    fn from(e: io::Error) -> Self {
        Fail::Errno(from_io(&e))
    }
}

impl From<rustix::io::Errno> for Fail {
    fn from(e: rustix::io::Errno) -> Self {
        Fail::Errno(from_io(&e.into()))
    }
}

impl From<Errno> for Fail {
    fn from(e: Errno) -> Self {
        Fail::Errno(e)
    }
}

type R<T = ()> = Result<T, Fail>;

fn finish(r: R) -> wasmtime::Result<i32> {
    match r {
        Ok(()) => Ok(SUCCESS),
        Err(Fail::Errno(e)) => Ok(e),
        Err(Fail::Trap(t)) => Err(t),
    }
}

/// Registers `$f(caller, args...)` under its own name.
macro_rules! wrap {
    ($linker:ident, $f:ident ( $($a:ident : $t:ty),* )) => {
        $linker.func_wrap(WASI, stringify!($f), |mut c: Caller<'_, T>, $($a: $t),*| {
            finish(T::host_call(&mut c, |c| $f(c, $($a),*)))
        })?;
    };
}

pub(crate) fn add_to_linker<T: WasiView>(linker: &mut Linker<T>) -> wasmtime::Result<()> {
    wrap!(linker, args_get(argv: i32, buf: i32));
    wrap!(linker, args_sizes_get(argc: i32, size: i32));
    wrap!(linker, environ_get(environ: i32, buf: i32));
    wrap!(linker, environ_sizes_get(count: i32, size: i32));
    wrap!(linker, clock_res_get(id: i32, out: i32));
    wrap!(linker, clock_time_get(id: i32, precision: i64, out: i32));
    wrap!(linker, fd_advise(fd: i32, offset: i64, len: i64, advice: i32));
    wrap!(linker, fd_allocate(fd: i32, offset: i64, len: i64));
    wrap!(linker, fd_close(fd: i32));
    wrap!(linker, fd_datasync(fd: i32));
    wrap!(linker, fd_fdstat_get(fd: i32, out: i32));
    wrap!(linker, fd_fdstat_set_flags(fd: i32, flags: i32));
    wrap!(linker, fd_fdstat_set_rights(fd: i32, base: i64, inheriting: i64));
    wrap!(linker, fd_filestat_get(fd: i32, out: i32));
    wrap!(linker, fd_filestat_set_size(fd: i32, size: i64));
    wrap!(linker, fd_filestat_set_times(fd: i32, atim: i64, mtim: i64, fstflags: i32));
    wrap!(linker, fd_pread(fd: i32, iovs: i32, iovs_len: i32, offset: i64, out: i32));
    wrap!(linker, fd_prestat_get(fd: i32, out: i32));
    wrap!(linker, fd_prestat_dir_name(fd: i32, buf: i32, len: i32));
    wrap!(linker, fd_pwrite(fd: i32, iovs: i32, iovs_len: i32, offset: i64, out: i32));
    wrap!(linker, fd_read(fd: i32, iovs: i32, iovs_len: i32, out: i32));
    wrap!(linker, fd_readdir(fd: i32, buf: i32, len: i32, cookie: i64, out: i32));
    wrap!(linker, fd_renumber(from: i32, to: i32));
    wrap!(linker, fd_seek(fd: i32, offset: i64, whence: i32, out: i32));
    wrap!(linker, fd_sync(fd: i32));
    wrap!(linker, fd_tell(fd: i32, out: i32));
    wrap!(linker, fd_write(fd: i32, iovs: i32, iovs_len: i32, out: i32));
    wrap!(linker, path_create_directory(fd: i32, path: i32, path_len: i32));
    wrap!(linker, path_filestat_get(fd: i32, flags: i32, path: i32, path_len: i32, out: i32));
    wrap!(linker, path_filestat_set_times(fd: i32, flags: i32, path: i32, path_len: i32, atim: i64, mtim: i64, fstflags: i32));
    wrap!(linker, path_link(old_fd: i32, old_flags: i32, old_path: i32, old_len: i32, new_fd: i32, new_path: i32, new_len: i32));
    wrap!(linker, path_open(fd: i32, dirflags: i32, path: i32, path_len: i32, oflags: i32, base: i64, inheriting: i64, fdflags: i32, out: i32));
    wrap!(linker, path_readlink(fd: i32, path: i32, path_len: i32, buf: i32, buf_len: i32, out: i32));
    wrap!(linker, path_remove_directory(fd: i32, path: i32, path_len: i32));
    wrap!(linker, path_rename(fd: i32, old_path: i32, old_len: i32, new_fd: i32, new_path: i32, new_len: i32));
    wrap!(linker, path_symlink(old_path: i32, old_len: i32, fd: i32, new_path: i32, new_len: i32));
    wrap!(linker, path_unlink_file(fd: i32, path: i32, path_len: i32));
    wrap!(linker, poll_oneoff(subs: i32, events: i32, nsubs: i32, out: i32));
    wrap!(linker, random_get(buf: i32, len: i32));
    linker.func_wrap(WASI, "proc_raise", |_: Caller<'_, T>, _sig: i32| NOSYS)?;
    wrap!(linker, sock_accept(fd: i32, flags: i32, out: i32));
    wrap!(linker, sock_recv(fd: i32, iovs: i32, iovs_len: i32, flags: i32, out_len: i32, out_flags: i32));
    wrap!(linker, sock_send(fd: i32, iovs: i32, iovs_len: i32, flags: i32, out_len: i32));
    wrap!(linker, sock_shutdown(fd: i32, how: i32));
    Ok(())
}

fn ctx<T: WasiView>(c: &Caller<'_, T>) -> &'static WasiCtx {
    c.data().wasi()
}

// ---- args, environ, clocks, random ----

fn write_strings(ctx: &WasiCtx, strings: &[Vec<u8>], ptrs: i32, buf: i32) -> R {
    let mut at = buf as u32;
    for (i, s) in strings.iter().enumerate() {
        ctx.memory.write_u32(guest_offset(ptrs, i as u32, 4)?, at)?;
        ctx.memory.write(at, s)?;
        // Only the next string's write uses it, which checks its bounds.
        at = at.wrapping_add(s.len() as u32);
    }
    Ok(())
}

fn write_sizes(ctx: &WasiCtx, strings: &[Vec<u8>], count: i32, size: i32) -> R {
    ctx.memory.write_u32(count as u32, strings.len() as u32)?;
    ctx.memory.write_u32(size as u32, strings.iter().map(Vec::len).sum::<usize>() as u32)?;
    Ok(())
}

fn args_get<T: WasiView>(c: &mut Caller<'_, T>, argv: i32, buf: i32) -> R {
    let ctx = ctx(c);
    write_strings(ctx, &ctx.args, argv, buf)
}

fn args_sizes_get<T: WasiView>(c: &mut Caller<'_, T>, argc: i32, size: i32) -> R {
    let ctx = ctx(c);
    write_sizes(ctx, &ctx.args, argc, size)
}

fn environ_get<T: WasiView>(c: &mut Caller<'_, T>, environ: i32, buf: i32) -> R {
    let ctx = ctx(c);
    write_strings(ctx, &ctx.env, environ, buf)
}

fn environ_sizes_get<T: WasiView>(c: &mut Caller<'_, T>, count: i32, size: i32) -> R {
    let ctx = ctx(c);
    write_sizes(ctx, &ctx.env, count, size)
}

fn clock_res_get<T: WasiView>(c: &mut Caller<'_, T>, id: i32, out: i32) -> R {
    if !matches!(id as u32, CLOCK_REALTIME | CLOCK_MONOTONIC) {
        return Err(INVAL.into());
    }
    ctx(c).memory.write_u64(out as u32, 1)?;
    Ok(())
}

fn realtime_ns() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64)
}

fn clock_time_get<T: WasiView>(c: &mut Caller<'_, T>, id: i32, _precision: i64, out: i32) -> R {
    let ctx = ctx(c);
    let ns = match id as u32 {
        CLOCK_REALTIME => realtime_ns(),
        CLOCK_MONOTONIC => ctx.monotonic_ns(),
        _ => return Err(INVAL.into()),
    };
    ctx.memory.write_u64(out as u32, ns)?;
    Ok(())
}

fn random_get<T: WasiView>(c: &mut Caller<'_, T>, buf: i32, len: i32) -> R {
    let mem = &ctx(c).memory;
    let (buf, len) = (buf as u32, len as u32 as usize);
    let mut chunk = vec![0u8; len.min(RANDOM_CHUNK)];
    let mut done = 0;
    while done < len {
        let n = (len - done).min(RANDOM_CHUNK);
        getrandom::fill(&mut chunk[..n]).map_err(|_| Fail::Errno(IO))?;
        mem.write(buf + done as u32, &chunk[..n])?;
        done += n;
    }
    Ok(())
}

// ---- descriptors ----

/// Rights that `fd_fdstat_set_rights` dropped stay dropped.
fn need(desc: &Desc, right: u64) -> Result<(), Errno> {
    if desc.rights_base.load(Ordering::Relaxed) & right == 0 { Err(NOTCAPABLE) } else { Ok(()) }
}

fn file(desc: &Desc) -> Result<&cap_std::fs::File, Errno> {
    match &desc.kind {
        Kind::File(f) => Ok(f),
        Kind::Dir(_) => Err(ISDIR),
        _ => Err(BADF),
    }
}

fn dir(desc: &Desc) -> Result<&fd::Dir, Errno> {
    match &desc.kind {
        Kind::Dir(d) => Ok(d),
        _ => Err(NOTDIR),
    }
}

fn filetype(ft: FileType) -> u8 {
    if ft.is_dir() {
        FILETYPE_DIRECTORY
    } else if ft.is_symlink() {
        FILETYPE_SYMBOLIC_LINK
    } else if ft.is_file() {
        FILETYPE_REGULAR_FILE
    } else if ft.is_block_device() {
        FILETYPE_BLOCK_DEVICE
    } else if ft.is_char_device() {
        FILETYPE_CHARACTER_DEVICE
    } else if ft.is_socket() {
        FILETYPE_SOCKET_STREAM
    } else {
        FILETYPE_UNKNOWN
    }
}

fn desc_filetype(desc: &Desc) -> R<u8> {
    Ok(match &desc.kind {
        Kind::Stdin | Kind::Stdout | Kind::Stderr => FILETYPE_CHARACTER_DEVICE,
        Kind::TcpListener(_) | Kind::TcpStream(_) => FILETYPE_SOCKET_STREAM,
        Kind::File(f) => filetype(f.metadata()?.file_type()),
        Kind::Dir(_) => FILETYPE_DIRECTORY,
    })
}

fn fd_close<T: WasiView>(c: &mut Caller<'_, T>, fd: i32) -> R {
    ctx(c).fds.remove(fd)?;
    Ok(())
}

fn fd_renumber<T: WasiView>(c: &mut Caller<'_, T>, from: i32, to: i32) -> R {
    Ok(ctx(c).fds.renumber(from, to)?)
}

fn fd_fdstat_get<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, out: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    let mut buf = [0u8; FDSTAT_SIZE];
    buf[0] = desc_filetype(&desc)?;
    buf[2..4].copy_from_slice(&desc.fdflags().to_le_bytes());
    buf[8..16].copy_from_slice(&desc.rights_base.load(Ordering::Relaxed).to_le_bytes());
    buf[16..24].copy_from_slice(&desc.rights_inheriting.load(Ordering::Relaxed).to_le_bytes());
    ctx.memory.write(out as u32, &buf)?;
    Ok(())
}

fn fd_fdstat_set_flags<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, flags: i32) -> R {
    let desc = ctx(c).fds.get(fd)?;
    let flags = flags as u16;
    let sync = FDFLAGS_DSYNC | FDFLAGS_RSYNC | FDFLAGS_SYNC;
    if flags & sync != desc.fdflags() & sync {
        return Err(NOTSUP.into());
    }
    if matches!(desc.kind, Kind::TcpListener(_) | Kind::TcpStream(_)) {
        // Host sockets stay non-blocking; the flag only decides whether a call
        // that would block returns EAGAIN or parks the green thread.
        if flags & FDFLAGS_APPEND != 0 {
            return Err(NOTSUP.into());
        }
        desc.fdflags.store(flags, Ordering::Relaxed);
        return Ok(());
    }
    let f = file(&desc)?;
    let mut oflags = rustix::fs::fcntl_getfl(f)?;
    oflags.set(rustix::fs::OFlags::APPEND, flags & FDFLAGS_APPEND != 0);
    oflags.set(rustix::fs::OFlags::NONBLOCK, flags & FDFLAGS_NONBLOCK != 0);
    rustix::fs::fcntl_setfl(f, oflags)?;
    desc.fdflags.store(flags, Ordering::Relaxed);
    Ok(())
}

fn fd_fdstat_set_rights<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, base: i64, inheriting: i64) -> R {
    let desc = ctx(c).fds.get(fd)?;
    let (base, inheriting) = (base as u64, inheriting as u64);
    // Rights can only shrink.
    if base & !desc.rights_base.load(Ordering::Relaxed) != 0
        || inheriting & !desc.rights_inheriting.load(Ordering::Relaxed) != 0
    {
        return Err(NOTCAPABLE.into());
    }
    desc.rights_base.store(base, Ordering::Relaxed);
    desc.rights_inheriting.store(inheriting, Ordering::Relaxed);
    Ok(())
}

fn fd_prestat_get<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, out: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    let name = preopen_name(&desc)?;
    let mut buf = [0u8; PRESTAT_SIZE];
    // tag 0 = directory
    buf[4..8].copy_from_slice(&(name.len() as u32).to_le_bytes());
    ctx.memory.write(out as u32, &buf)?;
    Ok(())
}

fn preopen_name(desc: &Desc) -> Result<&[u8], Errno> {
    match &desc.kind {
        Kind::Dir(fd::Dir { preopen: Some(name), .. }) => Ok(name),
        _ => Err(BADF),
    }
}

fn fd_prestat_dir_name<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, buf: i32, len: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    let name = preopen_name(&desc)?;
    if (len as u32 as usize) < name.len() {
        return Err(NAMETOOLONG.into());
    }
    ctx.memory.write(buf as u32, name)?;
    Ok(())
}

fn fd_advise<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, _offset: i64, _len: i64, _advice: i32) -> R {
    file(&*ctx(c).fds.get(fd)?)?;
    Ok(())
}

fn fd_allocate<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, _offset: i64, _len: i64) -> R {
    file(&*ctx(c).fds.get(fd)?)?;
    Err(NOTSUP.into())
}

fn fd_sync<T: WasiView>(c: &mut Caller<'_, T>, fd: i32) -> R {
    let desc = ctx(c).fds.get(fd)?;
    match &desc.kind {
        Kind::File(_) => file_call(c, &desc, |f| f.sync_all())?,
        Kind::Dir(d) => rustix::fs::fsync(&d.dir)?,
        _ => return Err(INVAL.into()),
    }
    Ok(())
}

fn fd_datasync<T: WasiView>(c: &mut Caller<'_, T>, fd: i32) -> R {
    let desc = ctx(c).fds.get(fd)?;
    match &desc.kind {
        Kind::File(_) => file_call(c, &desc, |f| f.sync_data())?,
        Kind::Dir(d) => rustix::fs::fsync(&d.dir)?,
        _ => return Err(INVAL.into()),
    }
    Ok(())
}

/// Runs a call on an open regular file: on the blocking pool when the context
/// asks for it (`WasiCtxBuilder::file_io_pool`), so a slow disk stalls only
/// the calling green thread, otherwise inline on the worker.
fn file_call<T: WasiView, V: Send + 'static>(
    c: &mut Caller<'_, T>,
    desc: &Arc<Desc>,
    f: impl FnOnce(&cap_std::fs::File) -> io::Result<V> + Send + 'static,
) -> R<V> {
    let file_ref = file(desc)?;
    if !ctx(c).file_io_pool {
        return Ok(f(file_ref)?);
    }
    let desc = desc.clone();
    let r = T::block_on(c, blocking::run(move || match &desc.kind {
        Kind::File(file) => f(file),
        _ => unreachable!("checked above"),
    }))?;
    Ok(r?)
}

// ---- filestat ----

fn timestamp(secs: i64, nsec: i64) -> u64 {
    (secs as u64).wrapping_mul(1_000_000_000).wrapping_add(nsec as u64)
}

fn write_filestat(ctx: &WasiCtx, out: i32, m: &Metadata) -> R {
    let mut buf = [0u8; FILESTAT_SIZE];
    buf[0..8].copy_from_slice(&m.dev().to_le_bytes());
    buf[8..16].copy_from_slice(&m.ino().to_le_bytes());
    buf[16] = filetype(m.file_type());
    buf[24..32].copy_from_slice(&m.nlink().to_le_bytes());
    buf[32..40].copy_from_slice(&m.size().to_le_bytes());
    buf[40..48].copy_from_slice(&timestamp(m.atime(), m.atime_nsec()).to_le_bytes());
    buf[48..56].copy_from_slice(&timestamp(m.mtime(), m.mtime_nsec()).to_le_bytes());
    buf[56..64].copy_from_slice(&timestamp(m.ctime(), m.ctime_nsec()).to_le_bytes());
    ctx.memory.write(out as u32, &buf)?;
    Ok(())
}

fn fd_filestat_get<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, out: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    let m = match &desc.kind {
        Kind::File(f) => f.metadata()?,
        Kind::Dir(d) => d.dir.dir_metadata()?,
        _ => {
            let mut buf = [0u8; FILESTAT_SIZE];
            buf[16] = desc_filetype(&desc)?;
            ctx.memory.write(out as u32, &buf)?;
            return Ok(());
        }
    };
    write_filestat(ctx, out, &m)
}

fn fd_filestat_set_size<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, size: i64) -> R {
    let desc = ctx(c).fds.get(fd)?;
    need(&desc, RIGHTS_FD_FILESTAT_SET_SIZE)?;
    file(&desc)?.set_len(size as u64)?;
    Ok(())
}

/// (atime, mtime) for `set_times`; `None` leaves a time unchanged.
fn time_specs(atim: i64, mtim: i64, fstflags: i32) -> R<(Option<fs_set_times::SystemTimeSpec>, Option<fs_set_times::SystemTimeSpec>)> {
    let f = fstflags as u16;
    let spec = |set: u16, now: u16, ns: i64| -> R<Option<fs_set_times::SystemTimeSpec>> {
        match (f & set != 0, f & now != 0) {
            (true, true) => Err(INVAL.into()),
            (true, false) => Ok(Some(fs_set_times::SystemTimeSpec::Absolute(UNIX_EPOCH + Duration::from_nanos(ns as u64)))),
            (false, true) => Ok(Some(fs_set_times::SystemTimeSpec::SymbolicNow)),
            (false, false) => Ok(None),
        }
    };
    Ok((spec(FSTFLAGS_ATIM, FSTFLAGS_ATIM_NOW, atim)?, spec(FSTFLAGS_MTIM, FSTFLAGS_MTIM_NOW, mtim)?))
}

fn to_cap(spec: Option<fs_set_times::SystemTimeSpec>) -> Option<cap_fs_ext::SystemTimeSpec> {
    spec.map(|s| match s {
        fs_set_times::SystemTimeSpec::SymbolicNow => cap_fs_ext::SystemTimeSpec::SymbolicNow,
        fs_set_times::SystemTimeSpec::Absolute(t) => {
            cap_fs_ext::SystemTimeSpec::Absolute(cap_std::time::SystemTime::from_std(t))
        }
    })
}

fn fd_filestat_set_times<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, atim: i64, mtim: i64, fstflags: i32) -> R {
    let desc = ctx(c).fds.get(fd)?;
    let (a, m) = time_specs(atim, mtim, fstflags)?;
    match &desc.kind {
        Kind::File(f) => f.set_times(a, m)?,
        Kind::Dir(d) => SetTimes::set_times(&d.dir, a, m)?,
        _ => return Err(BADF.into()),
    }
    Ok(())
}

// ---- read / write ----

/// The first `MAX_IOVS` iovecs, as the OS takes them: a read or write may do
/// less than asked, and the guest calls again for the rest.
fn iovecs(ctx: &WasiCtx, iovs: i32, len: i32) -> R<Vec<(u32, u32)>> {
    (0..(len as u32).min(MAX_IOVS as u32))
        .map(|i| {
            let at = guest_offset(iovs, i, IOVEC_SIZE)?;
            Ok((ctx.memory.read_u32(at)?, ctx.memory.read_u32(guest_offset(at as i32, 1, 4)?)?))
        })
        .collect()
}

/// `base + i * size` in guest memory; past 4 GiB is out of bounds.
fn guest_offset(base: i32, i: u32, size: u32) -> R<u32> {
    i.checked_mul(size)
        .and_then(|off| (base as u32).checked_add(off))
        .ok_or_else(|| wasmtime::Error::from(wasmtime::Trap::MemoryOutOfBounds).into())
}

fn total_len(iovs: &[(u32, u32)]) -> usize {
    iovs.iter().map(|&(_, len)| len as usize).sum::<usize>().min(MAX_IO_BYTES)
}

/// Copies `data` into the iovecs in order.
fn scatter(ctx: &WasiCtx, iovs: &[(u32, u32)], mut data: &[u8]) -> R {
    for &(buf, len) in iovs {
        if data.is_empty() {
            break;
        }
        let n = data.len().min(len as usize);
        ctx.memory.write(buf, &data[..n])?;
        data = &data[n..];
    }
    Ok(())
}

fn gather(ctx: &WasiCtx, iovs: &[(u32, u32)]) -> R<Vec<u8>> {
    let mut out = Vec::<u8>::with_capacity(total_len(iovs));
    for v in ctx.memory.host_iovecs(iovs, MAX_IO_BYTES)? {
        // SAFETY: host_iovecs checked the bounds, and their sum is at most the capacity.
        unsafe {
            std::ptr::copy_nonoverlapping(v.iov_base.cast::<u8>(), out.as_mut_ptr().add(out.len()), v.iov_len);
            out.set_len(out.len() + v.iov_len);
        }
    }
    Ok(out)
}

/// Guest buffers that the OS reads or writes directly, for file I/O.
struct GuestBuffers {
    iov: Vec<libc::iovec>,
    /// Keeps the memory mapped if the call goes on after its thread is gone.
    _memory: GuestMemory,
}

// SAFETY: the pointers go to shared memory, which any thread may use.
unsafe impl Send for GuestBuffers {}

impl GuestBuffers {
    fn new(ctx: &WasiCtx, iovs: i32, len: i32) -> R<Self> {
        let mut iov = ctx.memory.host_iovecs(&iovecs(ctx, iovs, len)?, MAX_IO_BYTES)?;
        if iov.is_empty() {
            // Still a call, for its errors; macOS refuses one without any iovec.
            iov.push(libc::iovec { iov_base: ctx.memory.base().cast(), iov_len: 0 });
        }
        Ok(Self { iov, _memory: ctx.memory.clone() })
    }

    /// Reads into or writes from the buffers, at `offset` or at the file's own position.
    fn transfer(&self, f: &cap_std::fs::File, write: bool, offset: Option<i64>) -> io::Result<usize> {
        let (fd, iov, n) = (f.as_raw_fd(), self.iov.as_ptr(), self.iov.len() as libc::c_int);
        // SAFETY: `new` checked every iovec, at most MAX_IOVS of them, and the memory stays mapped.
        let n = unsafe {
            match (write, offset) {
                (false, None) => libc::readv(fd, iov, n),
                (true, None) => libc::writev(fd, iov, n),
                (false, Some(at)) => libc::preadv(fd, iov, n, at),
                (true, Some(at)) => libc::pwritev(fd, iov, n, at),
            }
        };
        if n < 0 { Err(io::Error::last_os_error()) } else { Ok(n as usize) }
    }
}

fn fd_read<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, iovs: i32, iovs_len: i32, out: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    need(&desc, RIGHTS_FD_READ)?;
    if let Kind::TcpStream(s) = &desc.kind {
        let n = sock_read(c, &desc, &s.0, iovs, iovs_len, 0)?;
        ctx.memory.write_u32(out as u32, n as u32)?;
        return Ok(());
    }
    let n = match &desc.kind {
        Kind::File(_) => {
            let buf = GuestBuffers::new(ctx, iovs, iovs_len)?;
            file_call(c, &desc, move |f| buf.transfer(f, false, None))?
        }
        Kind::Stdin => {
            let iovs = iovecs(ctx, iovs, iovs_len)?;
            let mut buf = vec![0u8; total_len(&iovs)];
            // stdin can block for ever: read it off the workers.
            let (n, buf) = T::block_on(c, blocking::run(move || {
                let r = io::stdin().lock().read(&mut buf);
                (r, buf)
            }))?;
            let n = n?;
            scatter(ctx, &iovs, &buf[..n])?;
            n
        }
        Kind::Dir(_) => return Err(ISDIR.into()),
        Kind::Stdout | Kind::Stderr | Kind::TcpListener(_) | Kind::TcpStream(_) => return Err(BADF.into()),
    };
    ctx.memory.write_u32(out as u32, n as u32)?;
    Ok(())
}

fn fd_pread<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, iovs: i32, iovs_len: i32, offset: i64, out: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    file(&desc).map_err(|e| if e == BADF { SPIPE } else { e })?;
    need(&desc, RIGHTS_FD_READ)?;
    let buf = GuestBuffers::new(ctx, iovs, iovs_len)?;
    let n = file_call(c, &desc, move |f| buf.transfer(f, false, Some(offset)))?;
    ctx.memory.write_u32(out as u32, n as u32)?;
    Ok(())
}

fn fd_write<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, iovs: i32, iovs_len: i32, out: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    need(&desc, RIGHTS_FD_WRITE)?;
    if let Kind::TcpStream(s) = &desc.kind {
        let n = sock_write(c, &desc, &s.0, iovs, iovs_len)?;
        ctx.memory.write_u32(out as u32, n as u32)?;
        return Ok(());
    }
    let n = match &desc.kind {
        Kind::File(_) => {
            let buf = GuestBuffers::new(ctx, iovs, iovs_len)?;
            file_call(c, &desc, move |f| buf.transfer(f, true, None))?
        }
        Kind::Stdout => {
            let data = gather(ctx, &iovecs(ctx, iovs, iovs_len)?)?;
            io::stdout().lock().write_all(&data)?;
            data.len()
        }
        Kind::Stderr => {
            let data = gather(ctx, &iovecs(ctx, iovs, iovs_len)?)?;
            io::stderr().lock().write_all(&data)?;
            data.len()
        }
        Kind::Dir(_) => return Err(ISDIR.into()),
        Kind::Stdin | Kind::TcpListener(_) | Kind::TcpStream(_) => return Err(BADF.into()),
    };
    ctx.memory.write_u32(out as u32, n as u32)?;
    Ok(())
}

fn fd_pwrite<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, iovs: i32, iovs_len: i32, offset: i64, out: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    file(&desc).map_err(|e| if e == BADF { SPIPE } else { e })?;
    need(&desc, RIGHTS_FD_WRITE)?;
    let buf = GuestBuffers::new(ctx, iovs, iovs_len)?;
    let n = file_call(c, &desc, move |f| buf.transfer(f, true, Some(offset)))?;
    ctx.memory.write_u32(out as u32, n as u32)?;
    Ok(())
}

fn fd_seek<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, offset: i64, whence: i32, out: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    let f = file(&desc).map_err(|e| if e == BADF { SPIPE } else { e })?;
    let pos = match whence as u8 {
        WHENCE_SET => SeekFrom::Start(u64::try_from(offset).map_err(|_| Fail::Errno(INVAL))?),
        WHENCE_CUR => SeekFrom::Current(offset),
        WHENCE_END => SeekFrom::End(offset),
        _ => return Err(INVAL.into()),
    };
    let at = (&*f).seek(pos)?;
    ctx.memory.write_u64(out as u32, at)?;
    Ok(())
}

fn fd_tell<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, out: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    let f = file(&desc).map_err(|e| if e == BADF { SPIPE } else { e })?;
    let at = (&*f).stream_position()?;
    ctx.memory.write_u64(out as u32, at)?;
    Ok(())
}

// ---- directories and paths ----

fn read_path(ctx: &WasiCtx, ptr: i32, len: i32) -> R<std::path::PathBuf> {
    let bytes = ctx.memory.read(ptr as u32, len as u32)?;
    if bytes.contains(&0) {
        return Err(INVAL.into());
    }
    Ok(Path::new(OsStr::from_bytes(&bytes)).to_path_buf())
}

fn list(d: &fd::Dir) -> R<Vec<fd::DirEntry>> {
    let ino = d.dir.dir_metadata()?.ino();
    let mut entries = vec![
        fd::DirEntry { name: b".".to_vec(), ino, filetype: FILETYPE_DIRECTORY },
        fd::DirEntry { name: b"..".to_vec(), ino, filetype: FILETYPE_DIRECTORY },
    ];
    for e in d.dir.entries()? {
        let e = e?;
        entries.push(fd::DirEntry {
            name: e.file_name().as_bytes().to_vec(),
            ino: e.ino(),
            filetype: filetype(e.file_type()?),
        });
    }
    Ok(entries)
}

fn fd_readdir<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, buf: i32, len: i32, cookie: i64, out: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    let d = dir(&desc).map_err(|_| Fail::Errno(NOTDIR))?;
    let mut listing = d.listing.lock();
    if cookie == 0 || listing.is_empty() {
        *listing = list(d)?;
    }
    let cap = len as u32 as usize;
    let mut bytes = Vec::with_capacity(cap);
    for (i, e) in listing.iter().enumerate().skip(cookie as u64 as usize) {
        if bytes.len() >= cap {
            break;
        }
        let mut head = [0u8; DIRENT_SIZE];
        head[0..8].copy_from_slice(&(i as u64 + 1).to_le_bytes());
        head[8..16].copy_from_slice(&e.ino.to_le_bytes());
        head[16..20].copy_from_slice(&(e.name.len() as u32).to_le_bytes());
        head[20] = e.filetype;
        bytes.extend_from_slice(&head);
        bytes.extend_from_slice(&e.name);
    }
    // A full buffer tells wasi-libc to call again with a larger one.
    bytes.truncate(cap);
    ctx.memory.write(buf as u32, &bytes)?;
    ctx.memory.write_u32(out as u32, bytes.len() as u32)?;
    Ok(())
}

fn path_create_directory<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, path: i32, path_len: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    dir(&desc)?.dir.create_dir(read_path(ctx, path, path_len)?)?;
    Ok(())
}

fn path_remove_directory<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, path: i32, path_len: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    dir(&desc)?.dir.remove_dir(read_path(ctx, path, path_len)?)?;
    Ok(())
}

fn path_unlink_file<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, path: i32, path_len: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    dir(&desc)?.dir.remove_file_or_symlink(read_path(ctx, path, path_len)?)?;
    Ok(())
}

fn path_filestat_get<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, flags: i32, path: i32, path_len: i32, out: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    let d = &dir(&desc)?.dir;
    let path = read_path(ctx, path, path_len)?;
    let m = if flags as u32 & LOOKUP_SYMLINK_FOLLOW != 0 { d.metadata(path)? } else { d.symlink_metadata(path)? };
    write_filestat(ctx, out, &m)
}

#[allow(clippy::too_many_arguments)]
fn path_filestat_set_times<T: WasiView>(
    c: &mut Caller<'_, T>,
    fd: i32,
    flags: i32,
    path: i32,
    path_len: i32,
    atim: i64,
    mtim: i64,
    fstflags: i32,
) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    let d = &dir(&desc)?.dir;
    let path = read_path(ctx, path, path_len)?;
    let (a, m) = time_specs(atim, mtim, fstflags)?;
    if flags as u32 & LOOKUP_SYMLINK_FOLLOW != 0 {
        DirExt::set_times(d, path, to_cap(a), to_cap(m))?;
    } else {
        d.set_symlink_times(path, to_cap(a), to_cap(m))?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn path_link<T: WasiView>(
    c: &mut Caller<'_, T>,
    old_fd: i32,
    old_flags: i32,
    old_path: i32,
    old_len: i32,
    new_fd: i32,
    new_path: i32,
    new_len: i32,
) -> R {
    // Hard links to the target of a symlink are not portable (Wasmtime refuses them too).
    if old_flags as u32 & LOOKUP_SYMLINK_FOLLOW != 0 {
        return Err(INVAL.into());
    }
    let ctx = ctx(c);
    let (old, new) = (ctx.fds.get(old_fd)?, ctx.fds.get(new_fd)?);
    dir(&old)?.dir.hard_link(read_path(ctx, old_path, old_len)?, &dir(&new)?.dir, read_path(ctx, new_path, new_len)?)?;
    Ok(())
}

fn path_rename<T: WasiView>(
    c: &mut Caller<'_, T>,
    fd: i32,
    old_path: i32,
    old_len: i32,
    new_fd: i32,
    new_path: i32,
    new_len: i32,
) -> R {
    let ctx = ctx(c);
    let (old, new) = (ctx.fds.get(fd)?, ctx.fds.get(new_fd)?);
    dir(&old)?.dir.rename(read_path(ctx, old_path, old_len)?, &dir(&new)?.dir, read_path(ctx, new_path, new_len)?)?;
    Ok(())
}

fn path_symlink<T: WasiView>(c: &mut Caller<'_, T>, old_path: i32, old_len: i32, fd: i32, new_path: i32, new_len: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    // cap-std refuses targets that are absolute or climb out of the directory.
    dir(&desc)?.dir.symlink(read_path(ctx, old_path, old_len)?, read_path(ctx, new_path, new_len)?)?;
    Ok(())
}

fn path_readlink<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, path: i32, path_len: i32, buf: i32, buf_len: i32, out: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    let target = dir(&desc)?.dir.read_link_contents(read_path(ctx, path, path_len)?)?;
    let bytes = target.as_os_str().as_bytes();
    let n = bytes.len().min(buf_len as u32 as usize);
    ctx.memory.write(buf as u32, &bytes[..n])?;
    ctx.memory.write_u32(out as u32, n as u32)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn path_open<T: WasiView>(
    c: &mut Caller<'_, T>,
    fd: i32,
    dirflags: i32,
    path: i32,
    path_len: i32,
    oflags: i32,
    base: i64,
    inheriting: i64,
    fdflags: i32,
    out: i32,
) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    let parent = &dir(&desc)?.dir;
    let path = read_path(ctx, path, path_len)?;
    let (oflags, fdflags, base, inheriting) = (oflags as u16, fdflags as u16, base as u64, inheriting as u64);
    let follow = if dirflags as u32 & LOOKUP_SYMLINK_FOLLOW != 0 { FollowSymlinks::Yes } else { FollowSymlinks::No };

    if oflags & OFLAGS_TRUNC != 0 {
        need(&desc, RIGHTS_PATH_FILESTAT_SET_SIZE)?;
    }
    let kind = if oflags & OFLAGS_DIRECTORY != 0 {
        if oflags & (OFLAGS_CREAT | OFLAGS_TRUNC) != 0 {
            return Err(INVAL.into());
        }
        if base & RIGHTS_FD_WRITE != 0 {
            return Err(ISDIR.into());
        }
        let d = match follow {
            FollowSymlinks::Yes => parent.open_dir(&path)?,
            FollowSymlinks::No => parent.open_dir_nofollow(&path)?,
        };
        new_dir(d)
    } else {
        let write = base & (RIGHTS_FD_WRITE | RIGHTS_FD_ALLOCATE | RIGHTS_FD_FILESTAT_SET_SIZE) != 0
            || oflags & OFLAGS_TRUNC != 0;
        let read = base & (RIGHTS_FD_READ | RIGHTS_FD_READDIR) != 0 || !write;
        let mut opts = OpenOptions::new();
        opts.read(read).write(write).follow(follow);
        // std and cap-std reject append together with truncate; set O_APPEND after opening then.
        let append_later = fdflags & FDFLAGS_APPEND != 0 && oflags & OFLAGS_TRUNC != 0;
        if fdflags & FDFLAGS_APPEND != 0 && !append_later {
            opts.append(true);
        }
        if oflags & OFLAGS_CREAT != 0 {
            if oflags & OFLAGS_EXCL != 0 {
                opts.create_new(true);
            } else {
                opts.create(true);
            }
        }
        if oflags & OFLAGS_TRUNC != 0 {
            opts.truncate(true);
        }
        let mut custom = 0;
        if fdflags & FDFLAGS_NONBLOCK != 0 {
            custom |= libc::O_NONBLOCK;
        }
        if fdflags & (FDFLAGS_SYNC | FDFLAGS_RSYNC) != 0 {
            custom |= libc::O_SYNC;
        }
        if fdflags & FDFLAGS_DSYNC != 0 {
            custom |= libc::O_DSYNC;
        }
        opts.custom_flags(custom);
        if !write && oflags & OFLAGS_CREAT != 0 {
            // std and cap-std reject create without write (POSIX allows O_CREAT|O_RDONLY):
            // create the file first, then open it read-only below.
            let mut create = OpenOptions::new();
            create.write(true).follow(follow);
            if oflags & OFLAGS_EXCL != 0 {
                create.create_new(true);
            } else {
                create.create(true);
            }
            parent.open_with(&path, &create)?;
            opts.create(false).create_new(false);
        }
        let f = parent.open_with(&path, &opts)?;
        if append_later {
            let flags = rustix::fs::fcntl_getfl(&f)?;
            rustix::fs::fcntl_setfl(&f, flags | rustix::fs::OFlags::APPEND)?;
        }
        // Opening a directory read-only succeeds; hand it out as a directory.
        if f.metadata()?.is_dir() {
            new_dir(cap_std::fs::Dir::from_std_file(f.into_std()))
        } else {
            Kind::File(f)
        }
    };
    let rights = if matches!(kind, Kind::Dir(_)) { DIR_RIGHTS } else { FILE_RIGHTS };
    let new = ctx.fds.insert(Desc::new(kind, fdflags, base & rights, inheriting))?;
    ctx.memory.write_u32(out as u32, new)?;
    Ok(())
}

fn new_dir(dir: cap_std::fs::Dir) -> Kind {
    Kind::Dir(fd::Dir { dir, preopen: None, listing: Default::default() })
}

// ---- sockets ----

const RIGHTS_SOCK_SHUTDOWN: u64 = 1 << 28;
const RIGHTS_SOCK_ACCEPT: u64 = 1 << 29;
pub(crate) const LISTENER_RIGHTS: u64 = RIGHTS_SOCK_ACCEPT | RIGHTS_POLL_FD_READWRITE | RIGHTS_FD_FDSTAT_SET_FLAGS;
const STREAM_RIGHTS: u64 =
    RIGHTS_FD_READ | RIGHTS_FD_WRITE | RIGHTS_POLL_FD_READWRITE | RIGHTS_SOCK_SHUTDOWN | RIGHTS_FD_FDSTAT_SET_FLAGS;
const RIFLAGS_RECV_PEEK: u16 = 1 << 0;
const RIFLAGS_RECV_WAITALL: u16 = 1 << 1;
const SDFLAGS_RD: u8 = 1 << 0;
const SDFLAGS_WR: u8 = 1 << 1;

/// Runs `op` until it no longer returns `WouldBlock`, parking the green
/// thread on the reactor in between, unless the guest asked for non-blocking.
fn sock_io<T: WasiView, V>(
    c: &mut Caller<'_, T>,
    desc: &Desc,
    fd: RawFd,
    write: bool,
    mut op: impl FnMut() -> io::Result<V>,
) -> R<V> {
    loop {
        match op() {
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                if desc.fdflags() & FDFLAGS_NONBLOCK != 0 {
                    return Err(AGAIN.into());
                }
                T::block_on(c, reactor::ready(fd, write))?;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            r => return Ok(r?),
        }
    }
}

fn stream(desc: &Desc) -> Result<&std::net::TcpStream, Errno> {
    match &desc.kind {
        Kind::TcpStream(s) => Ok(&s.0),
        Kind::TcpListener(_) => Err(NOTCONN),
        _ => Err(NOTSOCK),
    }
}

fn sock_accept<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, flags: i32, out: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    let Kind::TcpListener(l) = &desc.kind else { return Err(NOTSOCK.into()) };
    need(&desc, RIGHTS_SOCK_ACCEPT)?;
    let (conn, _) = sock_io(c, &desc, l.0.as_raw_fd(), false, || l.0.accept())?;
    conn.set_nonblocking(true)?;
    let fdflags = flags as u16 & FDFLAGS_NONBLOCK;
    let new = ctx.fds.insert(Desc::new(Kind::TcpStream(fd::Socket(conn)), fdflags, STREAM_RIGHTS, 0))?;
    ctx.memory.write_u32(out as u32, new)?;
    Ok(())
}

/// IOV_MAX on Linux and macOS; the iovecs past it are left for the next call.
const MAX_IOVS: usize = 1024;
#[cfg(target_os = "linux")]
const SEND_FLAGS: i32 = libc::MSG_NOSIGNAL;
#[cfg(not(target_os = "linux"))]
const SEND_FLAGS: i32 = 0;

fn sock_msg(fd: RawFd, iov: &[libc::iovec], flags: i32, send: bool) -> io::Result<usize> {
    // SAFETY: an all-zero msghdr is valid (no name, no control data).
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = iov.as_ptr().cast_mut();
    msg.msg_iovlen = iov.len().min(MAX_IOVS) as _;
    // SAFETY: every iovec points into guest memory checked by host_iovecs, which stays mapped.
    let n = unsafe { if send { libc::sendmsg(fd, &msg, flags | SEND_FLAGS) } else { libc::recvmsg(fd, &mut msg, flags) } };
    if n < 0 { Err(io::Error::last_os_error()) } else { Ok(n as usize) }
}

/// Drops the first `n` bytes from `iov`.
fn advance(iov: &mut Vec<libc::iovec>, mut n: usize) {
    let mut done = 0;
    for v in iov.iter_mut() {
        if n < v.iov_len {
            // SAFETY: n < iov_len, so the result stays inside the same buffer.
            v.iov_base = unsafe { v.iov_base.cast::<u8>().add(n).cast() };
            v.iov_len -= n;
            break;
        }
        n -= v.iov_len;
        done += 1;
    }
    iov.drain(..done);
}

fn sock_read<T: WasiView>(c: &mut Caller<'_, T>, desc: &Desc, s: &std::net::TcpStream, iovs: i32, iovs_len: i32, flags: u16) -> R<usize> {
    let ctx = ctx(c);
    let mut iov = ctx.memory.host_iovecs(&iovecs(ctx, iovs, iovs_len)?, MAX_IO_BYTES)?;
    let fd = s.as_raw_fd();
    if flags & RIFLAGS_RECV_WAITALL != 0 && flags & RIFLAGS_RECV_PEEK == 0 {
        let mut n = 0;
        while !iov.is_empty() {
            let got = sock_io(c, desc, fd, false, || sock_msg(fd, &iov, 0, false))?;
            if got == 0 {
                break;
            }
            n += got;
            advance(&mut iov, got);
        }
        return Ok(n);
    }
    let f = if flags & RIFLAGS_RECV_PEEK != 0 { libc::MSG_PEEK } else { 0 };
    sock_io(c, desc, fd, false, || sock_msg(fd, &iov, f, false))
}

fn sock_write<T: WasiView>(c: &mut Caller<'_, T>, desc: &Desc, s: &std::net::TcpStream, iovs: i32, iovs_len: i32) -> R<usize> {
    let ctx = ctx(c);
    let iov = ctx.memory.host_iovecs(&iovecs(ctx, iovs, iovs_len)?, MAX_IO_BYTES)?;
    let fd = s.as_raw_fd();
    sock_io(c, desc, fd, true, || sock_msg(fd, &iov, 0, true))
}

fn sock_recv<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, iovs: i32, iovs_len: i32, flags: i32, out_len: i32, out_flags: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    let s = stream(&desc)?;
    need(&desc, RIGHTS_FD_READ)?;
    let n = sock_read(c, &desc, s, iovs, iovs_len, flags as u16)?;
    ctx.memory.write_u32(out_len as u32, n as u32)?;
    // roflags: RECV_DATA_TRUNCATED only applies to datagrams.
    ctx.memory.write(out_flags as u32, &0u16.to_le_bytes())?;
    Ok(())
}

fn sock_send<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, iovs: i32, iovs_len: i32, _flags: i32, out_len: i32) -> R {
    let ctx = ctx(c);
    let desc = ctx.fds.get(fd)?;
    let s = stream(&desc)?;
    need(&desc, RIGHTS_FD_WRITE)?;
    let n = sock_write(c, &desc, s, iovs, iovs_len)?;
    ctx.memory.write_u32(out_len as u32, n as u32)?;
    Ok(())
}

fn sock_shutdown<T: WasiView>(c: &mut Caller<'_, T>, fd: i32, how: i32) -> R {
    let desc = ctx(c).fds.get(fd)?;
    let s = stream(&desc)?;
    need(&desc, RIGHTS_SOCK_SHUTDOWN)?;
    let how = match how as u8 {
        SDFLAGS_RD => std::net::Shutdown::Read,
        SDFLAGS_WR => std::net::Shutdown::Write,
        h if h == SDFLAGS_RD | SDFLAGS_WR => std::net::Shutdown::Both,
        _ => return Err(INVAL.into()),
    };
    s.shutdown(how)?;
    Ok(())
}

// ---- poll_oneoff ----

const FDREADWRITE_HANGUP: u16 = 1 << 0;
/// While stdin is waited on together with sockets, its helper thread gives up
/// after this long so that threads do not pile up behind a quiet stdin.
const STDIN_POLL_CAP_MS: i32 = 1000;

enum Sub {
    Clock { deadline: Instant },
    Fd { desc: Result<Arc<Desc>, Errno>, eventtype: u8 },
}

/// A subscription that can actually wait: stdin or a socket.
struct Pollable {
    userdata: u64,
    fd: RawFd,
    eventtype: u8,
}

fn poll_oneoff<T: WasiView>(c: &mut Caller<'_, T>, subs: i32, events: i32, nsubs: i32, out: i32) -> R {
    let ctx = ctx(c);
    if nsubs <= 0 {
        return Err(INVAL.into());
    }
    let now = Instant::now();
    // Each one is read before it is kept: a bad count faults on the guest's
    // memory, not on the host's.
    let mut parsed = Vec::new();
    for i in 0..nsubs as u32 {
        let at = guest_offset(subs, i, SUBSCRIPTION_SIZE)?;
        let raw = ctx.memory.read(at, SUBSCRIPTION_SIZE)?;
        let userdata = u64::from_le_bytes(raw[0..8].try_into().unwrap());
        let sub = match raw[8] {
            EVENTTYPE_CLOCK => {
                let id = u32::from_le_bytes(raw[16..20].try_into().unwrap());
                let timeout = u64::from_le_bytes(raw[24..32].try_into().unwrap());
                let flags = u16::from_le_bytes(raw[40..42].try_into().unwrap());
                let wait = if flags & SUBCLOCKFLAGS_ABSTIME == 0 {
                    timeout
                } else {
                    match id {
                        CLOCK_REALTIME => timeout.saturating_sub(realtime_ns()),
                        CLOCK_MONOTONIC => timeout.saturating_sub(ctx.monotonic_ns()),
                        _ => return Err(INVAL.into()),
                    }
                };
                if !matches!(id, CLOCK_REALTIME | CLOCK_MONOTONIC) {
                    return Err(INVAL.into());
                }
                Sub::Clock { deadline: now + Duration::from_nanos(wait) }
            }
            t @ (EVENTTYPE_FD_READ | EVENTTYPE_FD_WRITE) => {
                let fd = i32::from_le_bytes(raw[16..20].try_into().unwrap());
                Sub::Fd { desc: ctx.fds.get(fd), eventtype: t }
            }
            _ => return Err(INVAL.into()),
        };
        parsed.push((userdata, sub));
    }

    // Files, directories and stdout/stderr are always ready; stdin and sockets can wait.
    let mut immediate = Vec::new();
    let mut pollables = Vec::new();
    for (userdata, sub) in &parsed {
        let Sub::Fd { desc, eventtype } = sub else { continue };
        let (userdata, eventtype) = (*userdata, *eventtype);
        match desc {
            Err(e) => immediate.push(event(userdata, *e, eventtype, 0, 0)),
            Ok(d) => match &d.kind {
                Kind::Stdin if eventtype == EVENTTYPE_FD_READ => {
                    pollables.push(Pollable { userdata, fd: libc::STDIN_FILENO, eventtype })
                }
                Kind::TcpListener(s) => pollables.push(Pollable { userdata, fd: s.0.as_raw_fd(), eventtype }),
                Kind::TcpStream(s) => pollables.push(Pollable { userdata, fd: s.0.as_raw_fd(), eventtype }),
                _ => immediate.push(event(userdata, SUCCESS, eventtype, readable_bytes(d), 0)),
            },
        }
    }
    let deadline = parsed.iter().filter_map(|(_, s)| if let Sub::Clock { deadline } = s { Some(*deadline) } else { None }).min();

    let ready = loop {
        let mut ready = immediate.clone();
        ready.extend(poll_now(&pollables));
        let now = Instant::now();
        for (userdata, sub) in &parsed {
            if matches!(sub, Sub::Clock { deadline } if *deadline <= now) {
                ready.push(event(*userdata, SUCCESS, EVENTTYPE_CLOCK, 0, 0));
            }
        }
        if !ready.is_empty() {
            break ready;
        }
        let mut waits: Vec<crate::BoxFuture> = Vec::new();
        if let Some(d) = deadline {
            waits.push(c.data().sleep_until(d));
        }
        let sockets = pollables.iter().filter(|p| p.fd != libc::STDIN_FILENO).count();
        for p in &pollables {
            if p.fd == libc::STDIN_FILENO {
                let until_deadline = deadline.map(|d| d.saturating_duration_since(now).as_millis().min(i32::MAX as u128) as i32);
                let timeout = match (until_deadline, sockets > 0) {
                    (Some(t), true) => t.min(STDIN_POLL_CAP_MS),
                    (None, true) => STDIN_POLL_CAP_MS,
                    (t, false) => t.unwrap_or(-1),
                };
                waits.push(Box::pin(async move {
                    blocking::run(move || wait_stdin(timeout)).await;
                }));
            } else {
                waits.push(Box::pin(reactor::ready(p.fd, p.eventtype == EVENTTYPE_FD_WRITE)));
            }
        }
        T::block_on(c, AnyOf(waits))?;
    };
    for (i, e) in ready.iter().enumerate() {
        ctx.memory.write(guest_offset(events, i as u32, EVENT_SIZE as u32)?, e)?;
    }
    ctx.memory.write_u32(out as u32, ready.len() as u32)?;
    Ok(())
}

/// Events for the pollables that are ready right now (`poll` with no timeout).
fn poll_now(pollables: &[Pollable]) -> Vec<[u8; EVENT_SIZE]> {
    if pollables.is_empty() {
        return Vec::new();
    }
    let mut pfds: Vec<libc::pollfd> = pollables
        .iter()
        .map(|p| libc::pollfd {
            fd: p.fd,
            events: if p.eventtype == EVENTTYPE_FD_WRITE { libc::POLLOUT } else { libc::POLLIN },
            revents: 0,
        })
        .collect();
    // SAFETY: `pfds` is a valid array of `pfds.len()` pollfds.
    if unsafe { libc::poll(pfds.as_mut_ptr(), pfds.len() as libc::nfds_t, 0) } <= 0 {
        return Vec::new();
    }
    pollables
        .iter()
        .zip(&pfds)
        .filter(|(_, pfd)| pfd.revents != 0)
        .map(|(p, pfd)| {
            let hangup = if pfd.revents & libc::POLLHUP != 0 { FDREADWRITE_HANGUP } else { 0 };
            event(p.userdata, SUCCESS, p.eventtype, 0, hangup)
        })
        .collect()
}

/// Completes when any of the futures completes.
struct AnyOf(Vec<crate::BoxFuture>);

impl Future for AnyOf {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0.iter_mut().any(|f| f.as_mut().poll(cx).is_ready()) { Poll::Ready(()) } else { Poll::Pending }
    }
}

fn event(userdata: u64, error: Errno, eventtype: u8, nbytes: u64, flags: u16) -> [u8; EVENT_SIZE] {
    let mut e = [0u8; EVENT_SIZE];
    e[0..8].copy_from_slice(&userdata.to_le_bytes());
    e[8..10].copy_from_slice(&(error as u16).to_le_bytes());
    e[10] = eventtype;
    e[16..24].copy_from_slice(&nbytes.to_le_bytes());
    e[24..26].copy_from_slice(&flags.to_le_bytes());
    e
}

/// Bytes left before end of file, for `fd_read` events on regular files.
fn readable_bytes(desc: &Desc) -> u64 {
    match &desc.kind {
        Kind::File(f) => {
            let len = f.metadata().map_or(0, |m| m.len());
            let pos = (&*f).stream_position().unwrap_or(len);
            len.saturating_sub(pos)
        }
        _ => 0,
    }
}

/// `true` if stdin became readable within `timeout_ms` (-1 waits for ever).
fn wait_stdin(timeout_ms: i32) -> bool {
    let mut pfd = libc::pollfd { fd: libc::STDIN_FILENO, events: libc::POLLIN, revents: 0 };
    // SAFETY: one valid pollfd.
    unsafe { libc::poll(&mut pfd, 1, timeout_ms) > 0 }
}
