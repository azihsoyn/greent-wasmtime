//! `Engine::set_dense_memories` (patches/wasmtime-dense-growth.patch,
//! patches/wasmtime-dense-end.patch): the
//! pages past the end of a memory that the kernel has already provided must
//! trap until the memory grows over them, and be zero then.

use greent_wasmtime::wasmtime::{Config, Engine, Instance, MemoryType, Module, SharedMemory, Store};

const PAGE: usize = 64 * 1024;

/// Grows by `steps` in turn; after each, the last word of the memory can be
/// used and the one across its end traps.
fn grow(config: &Config, memory: &str, steps: &[usize]) {
    let engine = Engine::new(config).unwrap();
    engine.set_dense_memories(true);
    let module = Module::new(
        &engine,
        format!(
            r#"(module (memory {memory})
              (func (export "grow") (param i32) (result i32) (memory.grow (local.get 0)))
              (func (export "load") (param i32) (result i32) (i32.load (local.get 0)))
              (func (export "store") (param i32 i32) (i32.store (local.get 0) (local.get 1))))"#
        ),
    )
    .unwrap();
    let mut store = Store::new(&engine, ());
    let instance = Instance::new(&mut store, &module, &[]).unwrap();
    let grow = instance.get_typed_func::<i32, i32>(&mut store, "grow").unwrap();
    let load = instance.get_typed_func::<i32, i32>(&mut store, "load").unwrap();
    let write = instance.get_typed_func::<(i32, i32), ()>(&mut store, "store").unwrap();
    let mut pages = 1;
    let mut written = Vec::new();
    for &step in steps {
        let old = pages * PAGE;
        assert_eq!(grow.call(&mut store, step as i32).unwrap(), pages as i32);
        pages += step;
        let end = pages * PAGE;
        for at in [old, end - 4] {
            assert_eq!(load.call(&mut store, at as i32).unwrap(), 0, "new memory at {at:#x}");
            write.call(&mut store, (at as i32, at as i32 | 1)).unwrap();
            written.push(at as i32);
        }
        for at in [end - 3, end, end + 4096, end + PAGE] {
            assert!(load.call(&mut store, at as i32).is_err(), "load past the end at {at:#x} of {end:#x}");
            assert!(write.call(&mut store, (at as i32, 1)).is_err(), "store past the end at {at:#x} of {end:#x}");
        }
    }
    for at in written {
        assert_eq!(load.call(&mut store, at).unwrap(), at | 1, "kept at {at:#x}");
    }
}

/// Single pages through three huge pages, then steps around their size.
fn steps() -> Vec<usize> {
    let mut steps = vec![1; 100];
    steps.extend([3, 16, 31, 32, 33, 1, 64, 1, 7]);
    steps
}

#[test]
fn a_memory_that_stays_in_place() {
    grow(&Config::new(), "1", &steps());
}

#[test]
fn a_memory_that_ends_at_its_maximum() {
    let steps = steps();
    let max = 1 + steps.iter().sum::<usize>();
    grow(&Config::new(), &format!("1 {max}"), &steps);
}

#[test]
fn a_memory_that_moves_as_it_grows() {
    let mut config = Config::new();
    config.memory_reservation(5 << 19).memory_reservation_for_growth(3 << 19);
    grow(&config, "1", &steps());
}

#[test]
fn a_shared_memory() {
    let mut config = Config::new();
    config.wasm_threads(true).shared_memory(true);
    grow(&config, "1 1000 shared", &steps());
}

/// As the CLI does at the first `thread-spawn`: what the kernel provided ahead
/// still traps, and is zero once the memory grows over it.
#[test]
fn a_shared_memory_whose_dense_use_ends() {
    let mut config = Config::new();
    config.wasm_threads(true).shared_memory(true);
    let engine = Engine::new(&config).unwrap();
    engine.set_dense_memories(true);
    let memory = SharedMemory::new(&engine, MemoryType::shared(1, 1000).unwrap()).unwrap();
    let module = Module::new(
        &engine,
        r#"(module (import "" "" (memory 1 1000 shared))
          (func (export "load") (param i32) (result i32) (i32.load (local.get 0)))
          (func (export "store") (param i32 i32) (i32.store (local.get 0) (local.get 1))))"#,
    )
    .unwrap();
    let mut store = Store::new(&engine, ());
    let instance = Instance::new(&mut store, &module, &[memory.clone().into()]).unwrap();
    let load = instance.get_typed_func::<i32, i32>(&mut store, "load").unwrap();
    let write = instance.get_typed_func::<(i32, i32), ()>(&mut store, "store").unwrap();
    for i in 0..100 {
        if i == 40 {
            memory.end_dense_use();
        }
        let old = memory.grow(1).unwrap() as usize * PAGE;
        let end = old + PAGE;
        assert_eq!(load.call(&mut store, old as i32).unwrap(), 0);
        write.call(&mut store, (end as i32 - 4, end as i32)).unwrap();
        assert!(load.call(&mut store, end as i32).is_err(), "load past the end at {end:#x}");
    }
    for i in 0..100 {
        let end = (i + 2) * PAGE as i32;
        assert_eq!(load.call(&mut store, end - 4).unwrap(), end);
    }
}
