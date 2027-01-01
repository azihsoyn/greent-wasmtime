//! Finds the functions in which a program that started on quickly compiled
//! code (`Options::quick_start`, docs/12) spends its time, compiles those as
//! usual, and lets the program go on in them. A program runs few of its
//! functions for long, so this takes a small part of compiling them all.

use crate::executor::Executor;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, Weak};
use std::time::Duration;
use wasmtime::Module;

/// Interrupts a thread to see where it is. Nothing else in a wasm runtime
/// uses it, and `SIGPROF` is left to profilers.
const SIGNAL: libc::c_int = libc::SIGVTALRM;

/// The pc and the return addresses of its callers that a sample has.
const FRAMES: usize = 4;
/// Samples of one round: more threads than that are not all seen.
const SAMPLES: usize = 256;

static SEEN: [AtomicUsize; FRAMES * SAMPLES] = [const { AtomicUsize::new(0) }; FRAMES * SAMPLES];
static NEXT: AtomicUsize = AtomicUsize::new(0);
/// One program at a time uses the two.
static ROUND: Mutex<()> = Mutex::new(());

/// How many samples with a function make it worth compiling as usual.
const HOT: u32 = 2;
/// Times the program continues in new code at most (Wasmtime has room for 64
/// texts that change).
const MAX_PARTS: usize = 40;

/// Async-signal-safe: reads the interrupted wasm frames, which keep frame
/// pointers, and writes to `SEEN`.
extern "C" fn handler(_sig: libc::c_int, _info: *mut libc::siginfo_t, cx: *mut libc::c_void) {
    // SAFETY: the kernel passes the interrupted context.
    let (mut pc, mut fp) = unsafe { crate::preempt::pc_and_fp(cx) };
    if !crate::preempt::in_wasm(pc) {
        return;
    }
    let at = NEXT.fetch_add(1, Ordering::Relaxed);
    if at >= SAMPLES {
        return;
    }
    for frame in 0..FRAMES {
        SEEN[at * FRAMES + frame].store(pc, Ordering::Relaxed);
        // SAFETY: wasm code keeps its caller's frame pointer and the return
        // address at the frame pointer, also before its own frame is there.
        (fp, pc) = unsafe { (*(fp as *const usize), *((fp + 8) as *const usize)) };
        // The return address is after the call, which can be the last instruction.
        pc -= 1;
        if !crate::preempt::in_wasm(pc) {
            break;
        }
    }
}

fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // SAFETY: a plain sigaction with an extern "C" handler.
        unsafe {
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = handler as *const () as libc::sighandler_t;
            sa.sa_flags = libc::SA_SIGINFO | libc::SA_RESTART | libc::SA_ONSTACK;
            libc::sigemptyset(&mut sa.sa_mask);
            libc::sigaction(SIGNAL, &sa, std::ptr::null_mut());
        }
    });
}

/// Asks the threads of `ex` where they are, and gives the samples to `f`.
fn sample(ex: &Executor, mut f: impl FnMut(&[usize])) {
    let _round = ROUND.lock().unwrap_or_else(|e| e.into_inner());
    SEEN.iter().for_each(|s| s.store(0, Ordering::Relaxed));
    NEXT.store(0, Ordering::SeqCst);
    // SAFETY: the threads live while `each_running` has them.
    ex.each_running(|thread| unsafe {
        libc::pthread_kill(thread, SIGNAL);
    });
    // One that answers later is in the next round, or missed.
    std::thread::sleep(Duration::from_micros(100));
    for i in 0..NEXT.load(Ordering::SeqCst).min(SAMPLES) {
        let pcs: [usize; FRAMES] =
            std::array::from_fn(|k| SEEN[i * FRAMES + k].load(Ordering::Relaxed));
        let n = pcs.iter().position(|pc| *pc == 0).unwrap_or(FRAMES);
        f(&pcs[..n]);
    }
}

/// Runs with the program, whose quickly compiled code is `quick`, until
/// `running` is false or `ex` is gone.
pub fn follow(quick: &Module, wasm: &[u8], ex: &Weak<Executor>, running: &AtomicBool) -> wasmtime::Result<()> {
    install();
    let text = quick.text().as_ptr() as usize;
    // Where each function starts and ends, and its index among the defined ones.
    let places = quick.functions().zip(0u32..);
    let mut functions: Vec<_> = places.map(|(f, i)| (text + f.offset, text + f.offset + f.len, i)).collect();
    functions.sort_unstable();
    let find = |pc: usize| {
        let i = functions.partition_point(|f| f.0 <= pc).checked_sub(1)?;
        (pc < functions[i].1).then_some(functions[i].2)
    };
    // The samples of each function, until it has other code (`None`).
    let mut seen: HashMap<u32, Option<u32>> = HashMap::new();
    let (mut parts, mut quiet) = (0, 0u32);
    while parts < MAX_PARTS && running.load(Ordering::Relaxed) {
        // Less often once nothing new turns up.
        let pause = match quiet {
            0..200 => 1,
            200..1000 => 5,
            _ => 50,
        };
        std::thread::sleep(Duration::from_millis(pause));
        let Some(ex) = ex.upgrade() else { break };
        let mut hot = Vec::new();
        sample(&ex, |pcs| {
            for f in pcs.iter().filter_map(|pc| find(*pc)) {
                if let Some(n) = seen.entry(f).or_insert(Some(0)) {
                    *n += 1;
                    if *n == HOT {
                        hot.push(f);
                    }
                }
            }
        });
        drop(ex);
        quiet += 1;
        if hot.is_empty() {
            continue;
        }
        hot.iter().for_each(|f| _ = seen.insert(*f, None));
        let part = quick.new_part(wasm, hot.clone())?;
        // Before any thread runs this code.
        crate::preempt::install(part.function_body_ranges())?;
        quick.continue_in(&part, &hot)?;
        // The signal handler knows its addresses for good.
        std::mem::forget(part);
        (parts, quiet) = (parts + 1, 0);
    }
    Ok(())
}
