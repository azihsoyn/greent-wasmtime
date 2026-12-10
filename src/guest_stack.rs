//! A waiting thread's guest stack below its stack pointer holds nothing live
//! (C and Rust never read below the stack pointer), yet its pages stay
//! resident: wasi-libc's `malloc` writes a marker at the end of every 64 KiB
//! it grows memory by, and those spots end up deep inside thread stacks. The
//! compactor returns such pages to the OS (they read back as zeros).
//!
//! The stack's bounds come from wasi-libc: `pthread_create` passes the
//! address of its `start_args` (stack top, TLS base) to `thread-spawn`, and
//! the thread's `struct pthread` in the TLS block records the stack size.
//! The struct is located by its contents, not by a fixed offset, and any
//! thread whose structures do not check out is left alone.

use greent_wasi::GuestMemory;

/// How far into the TLS block to look for `struct pthread`.
const TLS_SEARCH_BYTES: u32 = 4096;
/// `struct pthread`: `self` is the first field; `stack` follows within this many bytes.
const STACK_FIELD_MAX_OFFSET: u32 = 64;
/// Smaller stacks are not worth tracking.
const MIN_STACK_BYTES: u32 = 4096;
/// `start_args` sit right above the stack top (rounded down to 16).
const START_ARGS_MAX_ABOVE_TOP: u32 = 64;

/// A thread's guest stack: [lo, top).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub lo: u32,
    pub top: u32,
}

/// Reads the stack range of a thread that wasi-libc's `pthread_create` set
/// up, from the `start_arg` it passed to `thread-spawn`, with the offset of
/// `struct pthread` in the TLS block. `hint` is an offset to try first (every
/// thread has the same one). `None` unless every check passes.
pub fn find(mem: &GuestMemory, start_arg: u32, hint: u32) -> Option<(Range, u32)> {
    // struct start_args { void *stack; void *tls_base; ... }
    let top = mem.read_u32(start_arg).ok()?;
    let tls = mem.read_u32(start_arg.checked_add(4)?).ok()?;
    if top > start_arg || start_arg - top > START_ARGS_MAX_ABOVE_TOP {
        return None;
    }
    let at = |p: u32| -> Option<u32> {
        // `self` points to the struct itself.
        if mem.read_u32(p).ok()? != p {
            return None;
        }
        stack_fields(mem, p, top, start_arg)
    };
    if hint % 4 == 0 && hint < TLS_SEARCH_BYTES
        && let Some(lo) = at(tls.checked_add(hint)?)
    {
        return Some((Range { lo, top }, hint));
    }
    (0..TLS_SEARCH_BYTES).step_by(4).find_map(|off| Some((Range { lo: at(tls.checked_add(off)?)?, top }, off)))
}

/// Finds `map_base, map_size, stack, stack_size` in the struct at `p` (the
/// `stack` field equals the thread's stack top) and returns the stack's low end.
fn stack_fields(mem: &GuestMemory, p: u32, top: u32, start_arg: u32) -> Option<u32> {
    let mut off = 8;
    while off <= STACK_FIELD_MAX_OFFSET {
        // `p` comes from guest memory: past 4 GiB is no struct.
        let at = p.checked_add(off)?;
        if mem.read_u32(at).ok()? == top {
            let size = mem.read_u32(at.checked_add(4)?).ok()?;
            let map_base = mem.read_u32(at - 8).ok()?;
            let map_size = mem.read_u32(at - 4).ok()?;
            // wasi-libc computes the size from the unaligned top (where
            // `start_args` sit); starting from there never goes below the
            // real limit, whichever top a version uses.
            let lo = start_arg.checked_sub(size)?;
            let map_end = map_base.checked_add(map_size)?;
            if size >= MIN_STACK_BYTES && map_base <= lo && start_arg <= map_end {
                return Some(lo);
            }
        }
        off += 4;
    }
    None
}

/// The whole host pages inside [lo, sp) of the guest memory, as a host range.
pub fn dead_pages(mem: &GuestMemory, lo: u32, sp: u32, page: usize) -> Option<(usize, usize)> {
    if sp <= lo {
        return None;
    }
    let base = mem.base() as usize;
    let start = (base + lo as usize).next_multiple_of(page);
    let end = (base + sp as usize) / page * page;
    (end > start && sp as usize <= mem.size()).then(|| (start, end - start))
}
