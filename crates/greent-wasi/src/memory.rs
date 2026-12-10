//! Bounds- and alignment-checked host access to the guest's shared linear memory.
//! Guests may race with these accesses, as with any shared-memory host call.

use std::sync::atomic::{AtomicU32, AtomicU64};

use wasmtime::{SharedMemory, Trap};

#[derive(Clone)]
pub struct GuestMemory(pub SharedMemory);

impl GuestMemory {
    fn ptr(&self, addr: u64, len: u64, align: u64) -> wasmtime::Result<*mut u8> {
        // `data()` reads the length lock-free; `data_size()` takes an RwLock whose
        // reader count every core writes, which showed up in profiles of wait/notify.
        let data = self.0.data();
        let end = addr.checked_add(len).ok_or(Trap::MemoryOutOfBounds)?;
        if end > data.len() as u64 {
            return Err(Trap::MemoryOutOfBounds.into());
        }
        if addr % align != 0 {
            return Err(Trap::HeapMisaligned.into());
        }
        // Not `data[addr]`: an empty range may start at the very end.
        // SAFETY: `addr <= data.len()`, so the pointer is in or one past `data`.
        Ok(std::cell::UnsafeCell::raw_get(unsafe { data.as_ptr().add(addr as usize) }))
    }

    /// Host address of guest address 0. Shared memories never move.
    pub fn base(&self) -> *mut u8 {
        self.0.data().as_ptr().cast_mut().cast()
    }

    /// Current size in bytes.
    pub fn size(&self) -> usize {
        self.0.data().len()
    }

    /// Checks an atomic access in Wasmtime's order, so that a guest traps the
    /// same way as on Wasmtime: an address past 4 GiB is out of bounds, then
    /// misalignment, then the memory's size.
    fn atomic_ptr(&self, addr: u64, size: u64) -> wasmtime::Result<*mut u8> {
        if addr > u64::from(u32::MAX) {
            return Err(Trap::MemoryOutOfBounds.into());
        }
        if addr % size != 0 {
            return Err(Trap::HeapMisaligned.into());
        }
        self.ptr(addr, size, size)
    }

    pub fn atomic_u32(&self, addr: u64) -> wasmtime::Result<&AtomicU32> {
        // SAFETY: in bounds and 4-byte aligned; shared memory is never unmapped while we hold it.
        Ok(unsafe { &*self.atomic_ptr(addr, 4)?.cast::<AtomicU32>() })
    }

    pub fn atomic_u64(&self, addr: u64) -> wasmtime::Result<&AtomicU64> {
        // SAFETY: in bounds and 8-byte aligned; shared memory is never unmapped while we hold it.
        Ok(unsafe { &*self.atomic_ptr(addr, 8)?.cast::<AtomicU64>() })
    }

    pub fn read(&self, addr: u32, len: u32) -> wasmtime::Result<Vec<u8>> {
        let src = self.ptr(u64::from(addr), u64::from(len), 1)?;
        let mut out = vec![0; len as usize];
        // SAFETY: src..src+len is in bounds (checked above).
        unsafe { std::ptr::copy_nonoverlapping(src, out.as_mut_ptr(), out.len()) };
        Ok(out)
    }

    /// Host addresses of guest buffers, at most `max` bytes in total, so that
    /// socket I/O goes straight to shared memory and no host buffer is held
    /// while a green thread waits. Shared memory never moves, so the pointers
    /// stay valid across a park.
    pub fn host_iovecs(&self, iovs: &[(u32, u32)], max: usize) -> wasmtime::Result<Vec<libc::iovec>> {
        let mut left = max;
        let mut out = Vec::with_capacity(iovs.len());
        for &(buf, len) in iovs {
            let len = (len as usize).min(left);
            if len == 0 {
                continue;
            }
            let p = self.ptr(u64::from(buf), len as u64, 1)?;
            out.push(libc::iovec { iov_base: p.cast(), iov_len: len });
            left -= len;
        }
        Ok(out)
    }

    pub fn read_u32(&self, addr: u32) -> wasmtime::Result<u32> {
        let p = self.ptr(u64::from(addr), 4, 1)?;
        // SAFETY: in bounds (checked above); wasm pointers need not be aligned.
        Ok(u32::from_le(unsafe { p.cast::<u32>().read_unaligned() }))
    }

    pub fn read_u64(&self, addr: u32) -> wasmtime::Result<u64> {
        let p = self.ptr(u64::from(addr), 8, 1)?;
        // SAFETY: in bounds (checked above); wasm pointers need not be aligned.
        Ok(u64::from_le(unsafe { p.cast::<u64>().read_unaligned() }))
    }

    pub fn write_u32(&self, addr: u32, v: u32) -> wasmtime::Result<()> {
        let p = self.ptr(u64::from(addr), 4, 1)?;
        // SAFETY: in bounds (checked above).
        unsafe { p.cast::<u32>().write_unaligned(v.to_le()) };
        Ok(())
    }

    pub fn write(&self, addr: u32, bytes: &[u8]) -> wasmtime::Result<()> {
        let dst = self.ptr(u64::from(addr), bytes.len() as u64, 1)?;
        // SAFETY: dst..dst+len is in bounds (checked above).
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len()) };
        Ok(())
    }

    pub fn write_u64(&self, addr: u32, v: u64) -> wasmtime::Result<()> {
        let p = self.ptr(u64::from(addr), 8, 1)?;
        // SAFETY: in bounds (checked above).
        unsafe { p.cast::<u64>().write_unaligned(v.to_le()) };
        Ok(())
    }
}
