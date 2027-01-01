//! `Module::new_quick`, `new_part` and `continue_in` (docs/12): a program goes
//! on in other code for some of its functions while it runs.
#![cfg(all(unix, any(target_arch = "aarch64", target_arch = "x86_64")))]

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use wasmtime::{Config, Engine, Inlining, Instance, Module, Store, Trap, WasmBacktrace};

/// `run` allocates, throws, catches and calls through a table in a loop.
const WAT: &str = r#"(module
  (type $box (struct (field i64)))
  (type $f (func (param i64) (result i64)))
  (tag $odd (param i64))
  (table funcref (elem $half))
  (func $half (type $f) (i64.shr_u (local.get 0) (i64.const 1)))
  (func $check (param (ref $box)) (result i64)
    (if (i32.wrap_i64 (i64.and (struct.get $box 0 (local.get 0)) (i64.const 1)))
      (then (throw $odd (struct.get $box 0 (local.get 0)))))
    (struct.get $box 0 (local.get 0)))
  (func $step (param i64) (result i64)
    (local $b (ref null $box))
    (local.set $b (struct.new $box (local.get 0)))
    (block $caught (result i64)
      (return (call_indirect (type $f)
        (try_table (result i64) (catch $odd $caught)
          (call $check (ref.as_non_null (local.get $b))))
        (i32.const 0))))
    (i64.add (struct.get $box 0 (local.get $b))))
  (func (export "run") (param $n i64) (result i64)
    (local $sum i64)
    (loop $l
      (local.set $sum (i64.add (local.get $sum) (call $step (local.get $n))))
      (local.set $n (i64.sub (local.get $n) (i64.const 1)))
      (br_if $l (i64.ne (local.get $n) (i64.const 0))))
    (local.get $sum))
  (func $trap (param i64) (result i64)
    (if (i64.eqz (local.get 0)) (then (unreachable)))
    (i64.add (i64.const 1) (call $trap (i64.sub (local.get 0) (i64.const 1)))))
  (func (export "trap") (param i64) (result i64) (call $trap (local.get 0))))"#;

fn engine() -> Engine {
    let mut config = Config::new();
    config.wasm_gc(true).wasm_exceptions(true).wasm_function_references(true).compiler_inlining(Inlining::Yes);
    Engine::new(&config).unwrap()
}

/// What `run(n)` gives: n / 2 for an even number, 2n for an odd one.
fn expected(n: i64) -> i64 {
    (1..=n).map(|i| if i % 2 == 0 { i / 2 } else { 2 * i }).sum()
}

/// `WAT`'s functions in order: half, check, step, run, trap and its export.
const FUNCTIONS: u32 = 6;

/// Every way to divide the functions among two parts and the quick code, so
/// that calls go between all three, one part after the other while two
/// threads run the program.
#[test]
fn continues_in_parts() {
    let engine = engine();
    for split in 0..3u32.pow(4) {
        let quick = Module::new_quick(&engine, WAT).unwrap();
        let mut sets = vec![Vec::new(); 3];
        (0..4).for_each(|f| sets[(split / 3u32.pow(f) % 3) as usize].push(f));
        let (started, done) = (AtomicBool::new(false), AtomicBool::new(false));
        std::thread::scope(|s| {
            for _ in 0..2 {
                s.spawn(|| {
                    let mut store = Store::new(&engine, ());
                    let instance = Instance::new(&mut store, &quick, &[]).unwrap();
                    let run = instance.get_typed_func::<i64, i64>(&mut store, "run").unwrap();
                    loop {
                        // Once more after the last change.
                        let last = done.load(Ordering::SeqCst);
                        started.store(true, Ordering::SeqCst);
                        assert_eq!(run.call(&mut store, 2001).unwrap(), expected(2001));
                        if last {
                            break;
                        }
                    }
                });
            }
            while !started.load(Ordering::SeqCst) {
                std::hint::spin_loop();
            }
            for functions in sets[1..].iter().filter(|f| !f.is_empty()) {
                std::thread::sleep(Duration::from_micros(u64::from(split) * 5));
                let part = quick.new_part(WAT, functions.clone()).unwrap();
                quick.continue_in(&part, functions).unwrap();
            }
            done.store(true, Ordering::SeqCst);
        });
    }
}

/// Traps in a part are known, with their frames, in a store that only has the
/// quick module: the same as in the usual code, which has no frames for the
/// calls it inlined.
#[test]
fn traps_in_a_part() {
    let engine = engine();
    let quick = Module::new_quick(&engine, WAT).unwrap();
    let start = |module: &Module| {
        let mut store = Store::new(&engine, ());
        let instance = Instance::new(&mut store, module, &[]).unwrap();
        let trap = instance.get_typed_func::<i64, i64>(&mut store, "trap").unwrap();
        move || {
            let e = trap.call(&mut store, 5).unwrap_err();
            assert_eq!(e.downcast_ref::<Trap>(), Some(&Trap::UnreachableCodeReached));
            let frames = e.downcast_ref::<WasmBacktrace>().unwrap().frames();
            frames.iter().map(|f| (f.func_index(), f.module_offset())).collect::<Vec<_>>()
        }
    };
    let (mut frames, mut usual) = (start(&quick), start(&Module::new(&engine, WAT).unwrap()));
    let before = frames();
    assert_eq!(before.len(), 7);
    // The quick code of the last function calls the part's code.
    for (functions, expected) in [(vec![4], None), (vec![5], Some(usual()))] {
        let part = quick.new_part(WAT, functions.clone()).unwrap();
        quick.continue_in(&part, &functions).unwrap();
        drop(part);
        let now = frames();
        assert_ne!(now, before);
        assert_eq!(now.last(), expected.as_ref().unwrap_or(&before).last());
        assert!(expected.is_none_or(|e| now == e));
    }
}

#[test]
fn refuses_other_code() {
    let engine = engine();
    let quick = Module::new_quick(&engine, WAT).unwrap();
    let part = quick.new_part(WAT, vec![0, 1]).unwrap();
    assert!(Module::new_quick(&engine, "(module)").unwrap().continue_in(&part, &[0]).is_err());
    // Made without room for a jump, which only x86_64 needs.
    #[cfg(target_arch = "x86_64")]
    assert!(Module::new(&engine, WAT).unwrap().continue_in(&part, &[0]).is_err());
    // Not in the part.
    assert!(quick.continue_in(&part, &[2]).is_err());
    assert!(quick.continue_in(&part, &[FUNCTIONS]).is_err());
    quick.continue_in(&part, &[0, 1]).unwrap();
    // There is a jump already.
    #[cfg(target_arch = "x86_64")]
    assert!(quick.continue_in(&quick.new_part(WAT, vec![0]).unwrap(), &[0]).is_err());
}
