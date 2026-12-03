//! Asynchronous preemption (docs/10): wasm compiled with
//! `Config::async_preemption` has no epoch checks. The ticker sends `SIGURG` to
//! workers running a green thread; if the signal lands in a wasm function body,
//! the handler saves every register below the stack pointer and makes the
//! thread "call" `preempted`, which yields like an epoch tick would. When the
//! thread is resumed, `preempted` signals itself again and the handler puts
//! every register back, so the wasm continues where it stopped.

use std::cell::Cell;
use std::ops::Range;
use std::sync::OnceLock;

/// The signal Go uses for the same purpose: rarely used by anything else, and
/// it does not terminate a process that ignores it.
pub const SIGNAL: libc::c_int = libc::SIGURG;

/// Sorted address ranges of wasm function bodies (not trampolines).
static WASM_CODE: OnceLock<Vec<Range<usize>>> = OnceLock::new();

thread_local! {
    /// Registers `preempted` asks the next signal on this thread to restore.
    static RESTORE: Cell<*const Saved> = const { Cell::new(std::ptr::null()) };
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
/// The general registers and the legacy FXSAVE area (x87, MXCSR, xmm0-15);
/// wasm uses no wider vector registers. Linux honours this area on return.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[repr(C, align(16))]
struct Saved {
    gregs: [libc::greg_t; 23],
    fp: libc::_libc_fpstate,
}

/// Whether this build can preempt asynchronously.
pub const SUPPORTED: bool = cfg!(any(
    all(target_vendor = "apple", any(target_arch = "aarch64", target_arch = "x86_64")),
    all(target_os = "linux", any(target_arch = "aarch64", target_arch = "x86_64")),
));

/// Installs the signal handler; `wasm_code` comes from
/// `Module::function_body_ranges`.
pub fn install(wasm_code: Vec<Range<usize>>) -> std::io::Result<()> {
    WASM_CODE.set(wasm_code).map_err(|_| std::io::Error::other("preemption already installed"))?;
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

fn in_wasm(pc: usize) -> bool {
    let Some(code) = WASM_CODE.get() else { return false };
    let i = code.partition_point(|r| r.start <= pc);
    i > 0 && pc < code[i - 1].end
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
        let area = (sp - std::mem::size_of::<Saved>()) & !15;
        save(cx, area as *mut Saved);
        redirect(cx, area);
    }
}

/// Runs on the interrupted green thread's stack, as if wasm had called it.
extern "C" fn preempted(saved: *const Saved) -> ! {
    // SAFETY: the handler interrupted wasm compiled with `async_preemption`
    // on this fiber and saved every register at `saved`.
    unsafe { wasmtime::preempt_running_wasm() };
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
    // The handler returned into the wasm instead of here.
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

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
unsafe fn save(cx: *mut libc::c_void, area: *mut Saved) {
    unsafe {
        let uc = &*(cx as *mut libc::ucontext_t);
        (&raw mut (*area).gregs).write(uc.uc_mcontext.gregs);
        (&raw mut (*area).fp).write(std::ptr::read(uc.uc_mcontext.fpregs));
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
unsafe fn put_back(cx: *mut libc::c_void, saved: &Saved) {
    unsafe {
        let uc = &mut *(cx as *mut libc::ucontext_t);
        uc.uc_mcontext.gregs = saved.gregs;
        std::ptr::write(uc.uc_mcontext.fpregs, std::ptr::read(&saved.fp));
    }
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
