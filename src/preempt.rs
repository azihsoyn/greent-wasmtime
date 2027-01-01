//! Asynchronous preemption (docs/10): wasm compiled with
//! `Config::async_preemption` has no epoch checks. The ticker sends `SIGURG` to
//! workers running a green thread; if the signal lands in a wasm function body,
//! the handler saves every register below the stack pointer and makes the
//! thread "call" `preempted`, which yields like an epoch tick would. When the
//! thread is resumed, `preempted` signals itself again and the handler puts
//! every register back, so the wasm continues where it stopped. If the run was
//! stopped meanwhile, that signal instead resumes the thread at Wasmtime's
//! trap handler, as a fault in the wasm would: the call into wasm returns the
//! error.

use std::cell::Cell;
use std::ops::Range;
use std::sync::Mutex;
use std::sync::atomic::{AtomicPtr, Ordering};

/// The signal Go uses for the same purpose: rarely used by anything else, and
/// it does not terminate a process that ignores it.
pub const SIGNAL: libc::c_int = libc::SIGURG;

/// Sorted address ranges of wasm function bodies (not trampolines) of every
/// installed module. Replaced, never freed, when another module is installed,
/// so the handler can read it without a lock.
static WASM_CODE: AtomicPtr<Vec<Range<usize>>> = AtomicPtr::new(std::ptr::null_mut());
/// Serializes `install`s.
static INSTALL: Mutex<()> = Mutex::new(());

thread_local! {
    /// Registers `preempted` asks the next signal on this thread to restore.
    static RESTORE: Cell<*const Saved> = const { Cell::new(std::ptr::null()) };
    /// `preempted` is running the epoch callback.
    static FROM_SIGNAL: Cell<bool> = const { Cell::new(false) };
}

/// From the epoch callback: whether a signal stopped the wasm, inside a
/// function whose frames have no stack maps there (else it is an epoch check
/// or a GC safepoint site).
pub fn from_signal() -> bool {
    FROM_SIGNAL.replace(false)
}

/// Every register the kernel saves for a signal, as this platform lays it out.
#[cfg(target_vendor = "apple")]
type Saved = libc::__darwin_mcontext64;
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
#[repr(C, align(16))]
struct Saved {
    regs: [u64; 31],
    sp: u64,
    pc: u64,
    pstate: u64,
    fpsr: u32,
    fpcr: u32,
    vregs: [u128; 32],
}
/// The general registers, then the kernel's FP area (`fp_len` bytes): the
/// whole XSAVE area, since code from LLVM (docs/12) uses ymm and zmm. Linux
/// honours this area on return.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[repr(C, align(16))]
struct Saved {
    gregs: [libc::greg_t; 23],
    fp_len: usize,
}

/// Bytes `save` writes below the stack pointer.
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
unsafe fn saved_size(_cx: *mut libc::c_void) -> usize {
    std::mem::size_of::<Saved>()
}

/// Whether this build can preempt asynchronously.
pub const SUPPORTED: bool = cfg!(any(
    all(target_vendor = "apple", any(target_arch = "aarch64", target_arch = "x86_64")),
    all(target_os = "linux", any(target_arch = "aarch64", target_arch = "x86_64")),
));

/// Installs the signal handler, or with it installed adds a module's code;
/// `wasm_code` comes from `Module::function_body_ranges`.
pub fn install(wasm_code: Vec<Range<usize>>) -> std::io::Result<()> {
    let _lock = INSTALL.lock().unwrap_or_else(|e| e.into_inner());
    let old = WASM_CODE.load(Ordering::Acquire);
    if !old.is_null() {
        // SAFETY: published vectors are leaked, never freed.
        let mut all = unsafe { (*old).clone() };
        all.extend(wasm_code);
        all.sort_by_key(|r| r.start);
        WASM_CODE.store(Box::into_raw(Box::new(all)), Ordering::Release);
        return Ok(());
    }
    let mut wasm_code = wasm_code;
    wasm_code.sort_by_key(|r| r.start);
    WASM_CODE.store(Box::into_raw(Box::new(wasm_code)), Ordering::Release);
    // SAFETY: a plain sigaction with an extern "C" handler.
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = handler as *const () as libc::sighandler_t;
        sa.sa_flags = libc::SA_SIGINFO | libc::SA_RESTART | libc::SA_ONSTACK;
        libc::sigemptyset(&mut sa.sa_mask);
        if libc::sigaction(SIGNAL, &sa, std::ptr::null_mut()) != 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(())
}

/// Asks `thread` to give up its worker if it is running wasm.
pub fn signal(thread: libc::pthread_t) {
    // SAFETY: `thread` is a live worker thread; a failure only skips one tick.
    unsafe { libc::pthread_kill(thread, SIGNAL) };
}

pub(crate) fn in_wasm(pc: usize) -> bool {
    let code = WASM_CODE.load(Ordering::Acquire);
    if code.is_null() {
        return false;
    }
    // SAFETY: published vectors are leaked, never freed.
    let code = unsafe { &*code };
    let i = code.partition_point(|r| r.start <= pc);
    i > 0 && pc < code[i - 1].end
}

/// From a signal handler: the pc and the frame pointer that it interrupted.
///
/// # Safety
///
/// `cx` must be the handler's third argument.
pub(crate) unsafe fn pc_and_fp(cx: *mut libc::c_void) -> (usize, usize) {
    #[cfg(target_vendor = "apple")]
    return saved_pc_and_fp(unsafe { &*mcontext(cx) });
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    return unsafe {
        let m = &(*(cx as *mut libc::ucontext_t)).uc_mcontext;
        (m.pc as usize, m.regs[29] as usize)
    };
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    return unsafe {
        let g = &(*(cx as *mut libc::ucontext_t)).uc_mcontext.gregs;
        (g[libc::REG_RIP as usize] as usize, g[libc::REG_RBP as usize] as usize)
    };
}

/// Async-signal-safe: no allocation, no lock, only the ucontext and the
/// interrupted stack are touched.
extern "C" fn handler(_sig: libc::c_int, _info: *mut libc::siginfo_t, cx: *mut libc::c_void) {
    let restore = RESTORE.with(|r| r.replace(std::ptr::null()));
    // SAFETY: the kernel passes the interrupted context; `restore`, when set,
    // is the copy `redirect` made on this green thread's stack.
    unsafe {
        if !restore.is_null() {
            put_back(cx, &*restore);
            return;
        }
        let (pc, sp) = pc_and_sp(cx);
        if !in_wasm(pc) {
            return;
        }
        // Room for the copy below the interrupted stack pointer, aligned for
        // the call `redirect` sets up.
        let area = (sp - saved_size(cx)) & !15;
        save(cx, area as *mut Saved);
        redirect(cx, area);
    }
}

/// Runs on the interrupted green thread's stack, as if wasm had called it.
extern "C" fn preempted(saved: *mut Saved) -> ! {
    // SAFETY: the handler interrupted wasm compiled with `async_preemption`
    // on this fiber and saved every register at `saved`.
    unsafe {
        let (pc, fp) = saved_pc_and_fp(&*saved);
        // Read by the callback before it yields, on this OS thread.
        FROM_SIGNAL.set(true);
        // A trap (the run was stopped): resume at Wasmtime's entry handler
        // instead, as a fault at `pc` would.
        if let Some(trap) = wasmtime::preempt_running_wasm(pc, fp) {
            trap_to(&mut *saved, &trap);
        }
    }
    resume(saved)
}

/// Not inlined: the green thread may be on another OS thread now, and the
/// thread-local must be looked up afresh.
#[inline(never)]
fn resume(saved: *const Saved) -> ! {
    // Ask this thread's next signal to put the saved registers back, and send
    // it; it is delivered before `pthread_kill` returns. A tick arriving first
    // does the same.
    RESTORE.with(|r| r.set(saved));
    // SAFETY: signalling the calling thread.
    unsafe { libc::pthread_kill(libc::pthread_self(), SIGNAL) };
    // The handler returned into the wasm (or its entry's trap handler)
    // instead of here.
    std::process::abort()
}

#[cfg(target_vendor = "apple")]
unsafe fn mcontext(cx: *mut libc::c_void) -> *mut Saved {
    unsafe { (*(cx as *mut libc::ucontext_t)).uc_mcontext }
}

#[cfg(all(target_vendor = "apple", target_arch = "aarch64"))]
unsafe fn pc_and_sp(cx: *mut libc::c_void) -> (usize, usize) {
    let m = unsafe { &*mcontext(cx) };
    (m.__ss.__pc as usize, m.__ss.__sp as usize)
}

#[cfg(all(target_vendor = "apple", target_arch = "x86_64"))]
unsafe fn pc_and_sp(cx: *mut libc::c_void) -> (usize, usize) {
    let m = unsafe { &*mcontext(cx) };
    (m.__ss.__rip as usize, m.__ss.__rsp as usize)
}

#[cfg(target_vendor = "apple")]
unsafe fn save(cx: *mut libc::c_void, area: *mut Saved) {
    unsafe { area.write(mcontext(cx).read()) };
}

#[cfg(target_vendor = "apple")]
unsafe fn put_back(cx: *mut libc::c_void, saved: &Saved) {
    unsafe { mcontext(cx).write(std::ptr::read(saved)) };
}

#[cfg(all(target_vendor = "apple", target_arch = "aarch64"))]
unsafe fn redirect(cx: *mut libc::c_void, area: usize) {
    let ss = unsafe { &mut (*mcontext(cx)).__ss };
    ss.__x[0] = area as u64;
    ss.__lr = 0;
    ss.__sp = area as u64;
    ss.__pc = preempted as *const () as usize as u64;
}

#[cfg(all(target_vendor = "apple", target_arch = "aarch64"))]
fn saved_pc_and_fp(saved: &Saved) -> (usize, usize) {
    (saved.__ss.__pc as usize, saved.__ss.__fp as usize)
}

/// What Wasmtime's fault handler sets (`store_handler_in_ucontext`); every
/// other register keeps its interrupted value, the pinned x21 too.
#[cfg(all(target_vendor = "apple", target_arch = "aarch64"))]
fn trap_to(saved: &mut Saved, trap: &wasmtime::PreemptTrap) {
    saved.__ss.__pc = trap.pc as u64;
    saved.__ss.__sp = trap.sp as u64;
    saved.__ss.__fp = trap.fp as u64;
    saved.__ss.__x[0] = 0;
    saved.__ss.__x[1] = 0;
}

#[cfg(all(target_vendor = "apple", target_arch = "x86_64"))]
fn saved_pc_and_fp(saved: &Saved) -> (usize, usize) {
    (saved.__ss.__rip as usize, saved.__ss.__rbp as usize)
}

#[cfg(all(target_vendor = "apple", target_arch = "x86_64"))]
fn trap_to(saved: &mut Saved, trap: &wasmtime::PreemptTrap) {
    saved.__ss.__rip = trap.pc as u64;
    saved.__ss.__rsp = trap.sp as u64;
    saved.__ss.__rbp = trap.fp as u64;
    saved.__ss.__rax = 0;
    saved.__ss.__rdx = 0;
}

#[cfg(all(target_vendor = "apple", target_arch = "x86_64"))]
unsafe fn redirect(cx: *mut libc::c_void, area: usize) {
    let ss = unsafe { &mut (*mcontext(cx)).__ss };
    // A call pushes a return address: rsp + 8 is 16-aligned at entry.
    let rsp = area - 8;
    unsafe { (rsp as *mut u64).write(0) };
    ss.__rdi = area as u64;
    ss.__rsp = rsp as u64;
    ss.__rip = preempted as *const () as usize as u64;
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
unsafe fn pc_and_sp(cx: *mut libc::c_void) -> (usize, usize) {
    let m = unsafe { &(*(cx as *mut libc::ucontext_t)).uc_mcontext };
    (m.pc as usize, m.sp as usize)
}

/// The FP/SIMD record among the records in `__reserved`. Only it is copied:
/// a whole `mcontext_t` may hold an SVE record or an `extra_context` pointing
/// into the first signal's frame. SVE state is never live at the restoring
/// signal: it comes right after a syscall, which discards it.
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
unsafe fn fpsimd(m: *mut libc::mcontext_t) -> *mut u8 {
    const FPSIMD_MAGIC: u32 = 0x4650_8001;
    // `__reserved` (private in libc): 4096 bytes, 16-aligned, after `pstate`.
    const RESERVED: usize = (std::mem::offset_of!(libc::mcontext_t, pstate) + 8).next_multiple_of(16);
    const _: () = assert!(std::mem::size_of::<libc::mcontext_t>() == RESERVED + 4096);
    unsafe {
        let mut at = m.cast::<u8>().add(RESERVED);
        loop {
            let (magic, size) = (at.cast::<u32>().read(), at.cast::<u32>().add(1).read());
            if magic == FPSIMD_MAGIC {
                return at;
            }
            if magic == 0 || size == 0 {
                // The kernel always writes this record.
                std::process::abort();
            }
            at = at.add(size as usize);
        }
    }
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
unsafe fn save(cx: *mut libc::c_void, area: *mut Saved) {
    unsafe {
        let m = &raw mut (*(cx as *mut libc::ucontext_t)).uc_mcontext;
        let f = fpsimd(m);
        area.write(Saved {
            regs: (*m).regs,
            sp: (*m).sp,
            pc: (*m).pc,
            pstate: (*m).pstate,
            fpsr: f.add(8).cast::<u32>().read(),
            fpcr: f.add(12).cast::<u32>().read(),
            vregs: f.add(16).cast::<[u128; 32]>().read(),
        });
    }
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
unsafe fn put_back(cx: *mut libc::c_void, saved: &Saved) {
    unsafe {
        let m = &raw mut (*(cx as *mut libc::ucontext_t)).uc_mcontext;
        (*m).regs = saved.regs;
        (*m).sp = saved.sp;
        (*m).pc = saved.pc;
        (*m).pstate = saved.pstate;
        let f = fpsimd(m);
        f.add(8).cast::<u32>().write(saved.fpsr);
        f.add(12).cast::<u32>().write(saved.fpcr);
        f.add(16).cast::<[u128; 32]>().write(saved.vregs);
    }
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
fn saved_pc_and_fp(saved: &Saved) -> (usize, usize) {
    (saved.pc as usize, saved.regs[29] as usize)
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
fn trap_to(saved: &mut Saved, trap: &wasmtime::PreemptTrap) {
    saved.pc = trap.pc as u64;
    saved.sp = trap.sp as u64;
    saved.regs[29] = trap.fp as u64;
    saved.regs[0] = 0;
    saved.regs[1] = 0;
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
unsafe fn redirect(cx: *mut libc::c_void, area: usize) {
    let m = unsafe { &mut (*(cx as *mut libc::ucontext_t)).uc_mcontext };
    m.regs[0] = area as u64;
    m.regs[30] = 0;
    m.sp = area as u64;
    m.pc = preempted as *const () as usize as u64;
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
unsafe fn pc_and_sp(cx: *mut libc::c_void) -> (usize, usize) {
    let g = unsafe { &(*(cx as *mut libc::ucontext_t)).uc_mcontext.gregs };
    (g[libc::REG_RIP as usize] as usize, g[libc::REG_RSP as usize] as usize)
}

/// The size of the kernel's FP area for this signal: the XSAVE area with
/// every enabled component when `sw_reserved` says so, else the 512-byte
/// FXSAVE area.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
unsafe fn fp_len(fp: *const u8) -> usize {
    // `struct _fpx_sw_bytes` at the end of the FXSAVE area (asm/sigcontext.h).
    const SW_RESERVED: usize = 464;
    const FP_XSTATE_MAGIC1: u32 = 0x4650_5853;
    unsafe {
        let magic1 = fp.add(SW_RESERVED).cast::<u32>().read_unaligned();
        if magic1 == FP_XSTATE_MAGIC1 {
            // `extended_size`, including the trailing `FP_XSTATE_MAGIC2`.
            fp.add(SW_RESERVED + 4).cast::<u32>().read_unaligned() as usize
        } else {
            512
        }
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
unsafe fn saved_size(cx: *mut libc::c_void) -> usize {
    unsafe {
        let fp = (*(cx as *mut libc::ucontext_t)).uc_mcontext.fpregs.cast::<u8>();
        std::mem::size_of::<Saved>() + fp_len(fp)
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
unsafe fn save(cx: *mut libc::c_void, area: *mut Saved) {
    unsafe {
        let uc = &*(cx as *mut libc::ucontext_t);
        let fp = uc.uc_mcontext.fpregs.cast::<u8>();
        let len = fp_len(fp);
        area.write(Saved { gregs: uc.uc_mcontext.gregs, fp_len: len });
        std::ptr::copy_nonoverlapping(fp, area.add(1).cast::<u8>(), len);
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
unsafe fn put_back(cx: *mut libc::c_void, saved: &Saved) {
    unsafe {
        let uc = &mut *(cx as *mut libc::ucontext_t);
        let fp = uc.uc_mcontext.fpregs.cast::<u8>();
        // Both signals come to the same process, with the same components.
        if fp_len(fp) != saved.fp_len {
            std::process::abort();
        }
        uc.uc_mcontext.gregs = saved.gregs;
        let from = (saved as *const Saved).add(1).cast::<u8>();
        std::ptr::copy_nonoverlapping(from, fp, saved.fp_len);
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn saved_pc_and_fp(saved: &Saved) -> (usize, usize) {
    (saved.gregs[libc::REG_RIP as usize] as usize, saved.gregs[libc::REG_RBP as usize] as usize)
}

/// What Wasmtime's fault handler sets (`store_handler_in_ucontext`); every
/// other register keeps its interrupted value, the pinned r15 too.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn trap_to(saved: &mut Saved, trap: &wasmtime::PreemptTrap) {
    saved.gregs[libc::REG_RIP as usize] = trap.pc as libc::greg_t;
    saved.gregs[libc::REG_RSP as usize] = trap.sp as libc::greg_t;
    saved.gregs[libc::REG_RBP as usize] = trap.fp as libc::greg_t;
    saved.gregs[libc::REG_RAX as usize] = 0;
    saved.gregs[libc::REG_RDX as usize] = 0;
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
unsafe fn redirect(cx: *mut libc::c_void, area: usize) {
    let g = unsafe { &mut (*(cx as *mut libc::ucontext_t)).uc_mcontext.gregs };
    let rsp = area - 8;
    unsafe { (rsp as *mut u64).write(0) };
    g[libc::REG_RDI as usize] = area as libc::greg_t;
    g[libc::REG_RSP as usize] = rsp as libc::greg_t;
    g[libc::REG_RIP as usize] = preempted as *const () as usize as libc::greg_t;
}
