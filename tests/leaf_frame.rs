//! Backtraces of traps in functions that call nothing and use no stack, which
//! run without a frame record (the `cranelift-leaf-frame.patch` of
//! `scripts/vendor-wasmtime.sh`).

use wasmtime::{Config, Engine, Instance, Module, Store, Trap, WasmBacktrace};

const WAT: &str = r#"(module
  (memory 1)
  (func $load (export "load") (param i32 i32) (result i32)
    (i32.load (local.get 0)))
  (func $div (export "div") (param i32 i32) (result i32)
    (i32.div_u (local.get 0) (local.get 1)))
  (func $unreachable (export "unreachable") (param i32 i32) (result i32)
    (if (i32.eqz (local.get 1)) (then unreachable))
    (local.get 0))
  (table funcref (elem $load $div $unreachable))
  (type $f (func (param i32 i32) (result i32)))
  (func $mid (param i32 i32 i32) (result i32)
    (i32.add (local.get 0)
      (call_indirect (type $f) (local.get 0) (local.get 1) (local.get 2))))
  (func $outer (export "outer") (param i32 i32 i32) (result i32)
    (i32.xor (local.get 0) (call $mid (local.get 0) (local.get 1) (local.get 2))))
  (func $jump (param i32 i32 i32) (result i32)
    (return_call_indirect (type $f) (local.get 0) (local.get 1) (local.get 2)))
  (func $outer_jump (export "outer_jump") (param i32 i32 i32) (result i32)
    (i32.xor (local.get 0) (call $jump (local.get 0) (local.get 1) (local.get 2))))
)"#;

const LEAVES: [(&str, Trap); 3] = [
    ("load", Trap::MemoryOutOfBounds),
    ("div", Trap::IntegerDivisionByZero),
    ("unreachable", Trap::UnreachableCodeReached),
];

fn names(error: &wasmtime::Error) -> Vec<String> {
    let frames = error.downcast_ref::<WasmBacktrace>().expect("a backtrace").frames();
    frames.iter().map(|f| f.func_name().unwrap().to_string()).collect()
}

fn check(config: &Config) {
    let engine = Engine::new(config).unwrap();
    let module = Module::new(&engine, WAT).unwrap();
    let mut store = Store::new(&engine, ());
    let instance = Instance::new(&mut store, &module, &[]).unwrap();
    // Twice, as the first trap must leave the thread fit for another.
    for _ in 0..2 {
        for (i, (leaf, trap)) in LEAVES.into_iter().enumerate() {
            let f = instance.get_typed_func::<(i32, i32), i32>(&mut store, leaf).unwrap();
            let e = f.call(&mut store, (-1, 0)).unwrap_err();
            assert_eq!(e.downcast_ref::<Trap>(), Some(&trap));
            assert_eq!(names(&e), [leaf]);
            for (outer, stack) in
                [("outer", vec![leaf, "mid", "outer"]), ("outer_jump", vec![leaf, "outer_jump"])]
            {
                let f = instance
                    .get_typed_func::<(i32, i32, i32), i32>(&mut store, outer)
                    .unwrap();
                let e = f.call(&mut store, (-1, 0, i as i32)).unwrap_err();
                assert_eq!(e.downcast_ref::<Trap>(), Some(&trap));
                assert_eq!(names(&e), stack);
            }
        }
    }
}

#[test]
fn backtrace_has_every_function() {
    check(&Config::new());
}

#[test]
fn backtrace_has_every_function_without_signals() {
    let mut config = Config::new();
    config.signals_based_traps(false);
    check(&config);
}
