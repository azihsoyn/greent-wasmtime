//! Fiber stacks reused across green threads.
//!
//! Every green thread is its own Store, so wasmtime's per-store stack reuse never
//! kicks in and each spawn paid an mmap + mprotect + munmap round trip (about half
//! of spawn time). Stacks returned here stay mapped and go to the next thread.
//! Without `async_stack_zeroing` wasmtime itself reuses dirty stacks within a
//! store, so handing out a used stack is no weaker than its own behaviour.

use std::collections::BTreeMap;
use std::ops::Range;
use std::ptr::NonNull;
use std::sync::Arc;

use crossbeam_deque::{Injector, Steal};
use parking_lot::Mutex;
use wasmtime::{StackCreator, StackMemory};

use crate::stack_delta::{Template, Templates};

struct RawStack {
    /// Start of the mapping; the guard region comes first (stacks grow down).
    base: NonNull<u8>,
    total: usize,
    guard: usize,
}

// SAFETY: a RawStack is plain memory owned by whoever holds it.
unsafe impl Send for RawStack {}
unsafe impl Sync for RawStack {}

impl RawStack {
    fn map(usable: usize, guard: usize) -> wasmtime::Result<Self> {
        let total = usable + guard;
        // SAFETY: anonymous private mapping; the result is checked below.
        let p = unsafe {
            libc::mmap(std::ptr::null_mut(), total, libc::PROT_NONE, libc::MAP_PRIVATE | libc::MAP_ANON, -1, 0)
        };
        if p == libc::MAP_FAILED {
            return Err(std::io::Error::last_os_error().into());
        }
        // SAFETY: [p + guard, p + total) lies inside the mapping just created.
        if unsafe { libc::mprotect(p.cast::<u8>().add(guard).cast(), usable, libc::PROT_READ | libc::PROT_WRITE) } != 0 {
            let err = std::io::Error::last_os_error();
            // SAFETY: unmapping the mapping created above.
            unsafe { libc::munmap(p, total) };
            return Err(err.into());
        }
        Ok(Self { base: NonNull::new(p.cast()).expect("mmap returned null"), total, guard })
    }

    fn usable(&self) -> (*mut u8, usize) {
        // SAFETY: guard < total, both inside the mapping.
        (unsafe { self.base.as_ptr().add(self.guard) }, self.total - self.guard)
    }
}

/// Free stacks, in a queue without a lock: threads are spawned and end on
/// every worker at once, and a lock here serialized them.
#[derive(Default)]
pub struct StackCache {
    free: Injector<RawStack>,
}

/// Free stacks of another size looked at before mapping a new one.
const MAX_MISMATCHED: usize = 4;

impl StackCache {
    fn take(&self, usable: usize) -> Option<RawStack> {
        let mut other = Vec::new();
        let found = loop {
            match self.free.steal() {
                Steal::Success(s) if s.total - s.guard == usable => break Some(s),
                Steal::Success(s) => {
                    other.push(s);
                    if other.len() == MAX_MISMATCHED {
                        break None;
                    }
                }
                Steal::Empty => break None,
                Steal::Retry => {}
            }
        };
        for s in other {
            self.free.push(s);
        }
        found
    }
}

pub struct CachedStackCreator(pub Arc<StackCache>);

pub(crate) fn page_size() -> usize {
    // SAFETY: sysconf has no preconditions.
    unsafe { libc::sysconf(libc::_SC_PAGESIZE) as usize }
}

// SAFETY: stacks are page aligned with a PROT_NONE guard below the usable range,
// and stay mapped until the process exits.
unsafe impl StackCreator for CachedStackCreator {
    fn new_stack(&self, size: usize, zeroed: bool) -> wasmtime::Result<Box<dyn StackMemory>> {
        let page = page_size();
        let usable = size.div_ceil(page) * page;
        let raw = match self.0.take(usable) {
            Some(raw) => {
                if zeroed {
                    let (p, len) = raw.usable();
                    // SAFETY: the usable range is mapped read-write and owned by us.
                    unsafe { p.write_bytes(0, len) };
                }
                raw
            }
            None => {
                let raw = RawStack::map(usable, page)?;
                let (p, len) = raw.usable();
                LIVE.lock().insert(p as usize + len, p as usize);
                raw
            }
        };
        Ok(Box::new(CachedStack { raw: Some(raw), cache: self.0.clone() }))
    }
}

struct CachedStack {
    raw: Option<RawStack>,
    cache: Arc<StackCache>,
}

impl CachedStack {
    fn raw(&self) -> &RawStack {
        self.raw.as_ref().expect("present until drop")
    }
}

// SAFETY: the ranges describe the mapping owned by this value.
unsafe impl StackMemory for CachedStack {
    fn top(&self) -> *mut u8 {
        let r = self.raw();
        // SAFETY: one past the end of the mapping.
        unsafe { r.base.as_ptr().add(r.total) }
    }
    fn range(&self) -> Range<usize> {
        let (p, len) = self.raw().usable();
        p as usize..p as usize + len
    }
    fn guard_range(&self) -> Range<*mut u8> {
        let r = self.raw();
        // SAFETY: the guard is the start of the mapping.
        r.base.as_ptr()..unsafe { r.base.as_ptr().add(r.guard) }
    }
}

impl Drop for CachedStack {
    fn drop(&mut self) {
        if let Some(raw) = self.raw.take() {
            self.cache.free.push(raw);
        }
    }
}

/// Usable range of every stack ever mapped, keyed by its top. Stacks stay
/// mapped, and a free one holds no parked fiber, so none is ever removed.
static LIVE: Mutex<BTreeMap<usize, usize>> = Mutex::new(BTreeMap::new());

/// wasmtime-fiber keeps a suspended fiber's stack pointer in the word 16 bytes
/// below the top of its stack (`wasmtime_fiber_switch` on aarch64 and x86_64;
/// other architectures are not compacted).
const SAVED_SP_OFFSET: usize = 16;
/// A parked stack deeper than this is left alone: copying it costs more than
/// the pages it would free.
const MAX_SAVED_BYTES: usize = 64 * 1024;

/// The live part of a parked fiber's stack, copied out by [`compact`] while its
/// pages went back to the OS: whole, or as differences from a template
/// (`stack_delta`).
pub struct Saved {
    sp: usize,
    /// The stack's top; `[sp, top)` was saved.
    top: usize,
    template: Option<Arc<Template>>,
    /// The bytes themselves without a template, the encoded differences with one.
    data: Box<[u8]>,
}

/// Parked stacks are compacted by one thread at a time (the compactor), so
/// this lock is not contended.
static TEMPLATES: Mutex<Templates> = Mutex::new(Templates::new());

/// Copies the live part of the parked fiber stack that contains `hint` (an
/// address inside one of its frames) to the heap and returns all of the
/// stack's pages to the OS. `None` if `hint` is in no known stack or the
/// stack does not look parked there.
///
/// # Safety
///
/// The fiber that owns the stack must stay suspended until [`Saved::restore`]
/// has run, and `hint` must come from that fiber's current call.
pub unsafe fn compact(hint: usize) -> Option<Saved> {
    if !cfg!(any(target_arch = "aarch64", target_arch = "x86_64")) {
        return None;
    }
    let (start, top) = LIVE.lock().range(hint + 1..).next().map(|(&top, &start)| (start, top))?;
    if hint < start {
        return None;
    }
    // SAFETY: the word lies inside the stack's usable range.
    let sp = unsafe { ((top - SAVED_SP_OFFSET) as *const usize).read() };
    if !(start..hint).contains(&sp) || top - sp > MAX_SAVED_BYTES {
        return None;
    }
    // SAFETY: [sp, top) is mapped and, the fiber being suspended, not changing;
    // sp is 16-aligned and the top page-aligned.
    let words = unsafe { std::slice::from_raw_parts(sp as *const u64, (top - sp) / 8) };
    let saved = match TEMPLATES.lock().encode(start, top, words) {
        Some((template, data)) => Saved { sp, top, template: Some(template), data },
        // SAFETY: as above.
        None => Saved { sp, top, template: None, data: unsafe { std::slice::from_raw_parts(sp as *const u8, top - sp) }.into() },
    };
    release(start, top - start);
    Some(saved)
}

impl Saved {
    /// Writes the stack back where it was; the fiber can then be resumed.
    ///
    /// # Safety
    ///
    /// The stack must not have been dropped since [`compact`].
    pub unsafe fn restore(self) {
        // SAFETY: the destination is the same range of the same, still mapped,
        // 16-aligned stack.
        match &self.template {
            Some(t) => crate::stack_delta::decode(t, self.top, &self.data, |i, w| unsafe {
                (self.sp as *mut u64).add(i).write(w);
            }),
            None => unsafe { std::ptr::copy_nonoverlapping(self.data.as_ptr(), self.sp as *mut u8, self.data.len()) },
        }
    }
}

/// Drops the contents of `[start, start + len)`; the range stays mapped and
/// reads as zeros.
/// Returns the pages of a private anonymous mapping to the OS; they read back
/// as zeros. Aborts on failure, which could leave the range unmapped.
pub(crate) fn release(start: usize, len: usize) {
    #[cfg(target_os = "linux")]
    // SAFETY: page-aligned range inside a private anonymous mapping we own.
    let ok = unsafe { libc::madvise(start as *mut _, len, libc::MADV_DONTNEED) } == 0;
    // macOS keeps MADV_DONTNEED pages resident; a fresh mapping on top frees them.
    #[cfg(not(target_os = "linux"))]
    // SAFETY: replaces part of a private anonymous mapping we own with an identical one.
    let ok = unsafe {
        libc::mmap(
            start as *mut _,
            len,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_FIXED,
            -1,
            0,
        )
    } != libc::MAP_FAILED;
    if !ok {
        // A failed MAP_FIXED may leave the range unmapped under a parked fiber.
        eprintln!("greent: releasing pages failed: {}", std::io::Error::last_os_error());
        std::process::abort();
    }
}
