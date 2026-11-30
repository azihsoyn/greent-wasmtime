//! Fiber stacks reused across green threads.
//!
//! Every green thread is its own Store, so wasmtime's per-store stack reuse never
//! kicks in and each spawn paid an mmap + mprotect + munmap round trip (about half
//! of spawn time). Stacks returned here stay mapped and go to the next thread.
//! Without `async_stack_zeroing` wasmtime itself reuses dirty stacks within a
//! store, so handing out a used stack is no weaker than its own behaviour.

use std::ops::Range;
use std::ptr::NonNull;
use std::sync::Arc;

use parking_lot::Mutex;
use wasmtime::{StackCreator, StackMemory};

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

#[derive(Default)]
pub struct StackCache {
    free: Mutex<Vec<RawStack>>,
}

pub struct CachedStackCreator(pub Arc<StackCache>);

fn page_size() -> usize {
    // SAFETY: sysconf has no preconditions.
    unsafe { libc::sysconf(libc::_SC_PAGESIZE) as usize }
}

// SAFETY: stacks are page aligned with a PROT_NONE guard below the usable range,
// and stay mapped until the process exits.
unsafe impl StackCreator for CachedStackCreator {
    fn new_stack(&self, size: usize, zeroed: bool) -> wasmtime::Result<Box<dyn StackMemory>> {
        let page = page_size();
        let usable = size.div_ceil(page) * page;
        let reused = {
            let mut free = self.0.free.lock();
            free.iter().rposition(|s| s.total - s.guard == usable).map(|i| free.swap_remove(i))
        };
        let raw = match reused {
            Some(raw) => {
                if zeroed {
                    let (p, len) = raw.usable();
                    // SAFETY: the usable range is mapped read-write and owned by us.
                    unsafe { p.write_bytes(0, len) };
                }
                raw
            }
            None => RawStack::map(usable, page)?,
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
            self.cache.free.lock().push(raw);
        }
    }
}
