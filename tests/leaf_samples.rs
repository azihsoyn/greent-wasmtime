//! `ModuleFunction::leaf_without_frame`: a sampling profiler that walks frame
//! pointers finds the caller of a function that keeps no frame record.
#![cfg(all(unix, any(target_arch = "aarch64", target_arch = "x86_64")))]

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::time::Duration;

use greent_wasmtime::wasmtime::{Config, Engine, Inlining, Instance, Module, Store};

const SAMPLES: usize = 100;

/// The compiled code, and what each sample in it found: the address and the
/// return address if the function is a leaf without a frame.
static CODE: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
static TAKEN: AtomicUsize = AtomicUsize::new(0);
static FOUND: [[AtomicUsize; 2]; SAMPLES] = [const { [const { AtomicUsize::new(0) }; 2] }; SAMPLES];

/// The interrupted instruction, and the link register or what the stack pointer
/// points at.
unsafe fn registers(context: *mut libc::c_void) -> (usize, impl Fn() -> usize) {
    let context = context.cast::<libc::ucontext_t>();
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    let (pc, back) = unsafe {
        let s = &(*(*context).uc_mcontext).__ss;
        (s.__pc as usize, s.__lr as usize)
    };
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    let (pc, back) = unsafe {
        let m = &(*context).uc_mcontext;
        (m.pc as usize, m.regs[30] as usize)
    };
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    let (pc, back) = unsafe {
        let s = &(*(*context).uc_mcontext).__ss;
        (s.__rip as usize, s.__rsp as usize)
    };
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let (pc, back) = unsafe {
        let r = &(*context).uc_mcontext.gregs;
        (r[libc::REG_RIP as usize] as usize, r[libc::REG_RSP as usize] as usize)
    };
    let on_stack = cfg!(target_arch = "x86_64");
    (pc, move || if on_stack { unsafe { *(back as *const usize) } } else { back })
}

extern "C" fn on_signal(_: libc::c_int, _: *mut libc::siginfo_t, context: *mut libc::c_void) {
    let (pc, back) = unsafe { registers(context) };
    if !(CODE[0].load(SeqCst)..CODE[1].load(SeqCst)).contains(&pc) {
        return;
    }
    if let Some(found) = FOUND.get(TAKEN.fetch_add(1, SeqCst)) {
        found[1].store(back(), SeqCst);
        found[0].store(pc, SeqCst);
    }
}

#[test]
fn a_sample_in_a_leaf_finds_its_caller() {
    let mut config = Config::new();
    config.compiler_inlining(Inlining::No);
    let engine = Engine::new(&config).unwrap();
    let module = Module::new(
        &engine,
        r#"(module
            (func $long (param $n i32) (result i32) (local $x i32)
                (loop $again
                    (local.set $x (i32.mul (i32.add (local.get $x) (local.get $n)) (i32.const 31)))
                    (br_if $again (local.tee $n (i32.sub (local.get $n) (i32.const 1)))))
                (local.get $x))
            (func (export "main") (param i32) (result i32)
                (i32.xor (call $long (local.get 0)) (i32.const 1))))"#,
    )
    .unwrap();

    let functions: Vec<_> = module.functions().collect();
    let on = std::env::var("GREENT_CRANELIFT_LEAF_FRAME").map_or(true, |v| v != "0");
    assert_eq!(functions[0].leaf_without_frame, on);
    assert!(!functions[1].leaf_without_frame);

    let text = module.text().as_ptr_range();
    CODE[0].store(text.start as usize, SeqCst);
    CODE[1].store(text.end as usize, SeqCst);
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = on_signal as *const () as usize;
        action.sa_flags = libc::SA_SIGINFO | libc::SA_RESTART | libc::SA_ONSTACK;
        libc::sigemptyset(&mut action.sa_mask);
        assert_eq!(libc::sigaction(libc::SIGPROF, &action, std::ptr::null_mut()), 0);
    }

    let mut store = Store::new(&engine, ());
    let instance = Instance::new(&mut store, &module, &[]).unwrap();
    let main = instance.get_typed_func::<i32, i32>(&mut store, "main").unwrap();
    let done = AtomicBool::new(false);
    let this = unsafe { libc::pthread_self() } as usize;
    std::thread::scope(|s| {
        s.spawn(|| {
            while !done.load(SeqCst) {
                unsafe { libc::pthread_kill(this as libc::pthread_t, libc::SIGPROF) };
                std::thread::sleep(Duration::from_micros(200));
            }
        });
        while TAKEN.load(SeqCst) < SAMPLES {
            main.call(&mut store, 1_000_000).unwrap();
        }
        done.store(true, SeqCst);
    });

    let at = |address: usize| {
        let offset = address.wrapping_sub(text.start as usize);
        functions.iter().position(|f| (f.offset..f.offset + f.len).contains(&offset))
    };
    let mut leaves = 0;
    for [pc, back] in &FOUND {
        if at(pc.load(SeqCst)).is_some_and(|f| functions[f].leaf_without_frame) {
            leaves += 1;
            assert_eq!(at(back.load(SeqCst) - 1), Some(1));
        }
    }
    assert!(!on || leaves > SAMPLES / 2, "{leaves} samples in the leaf");
}
