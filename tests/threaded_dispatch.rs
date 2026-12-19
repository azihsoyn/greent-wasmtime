//! Threaded dispatch (`patches/wasmtime-threaded-dispatch.patch`): an
//! interpreter loop's jump-table dispatch, copied into every handler, must
//! still reach the right handler, the default included.

use greent_wasmtime::wasmtime::{Engine, Instance, Module, Store};

/// Opcodes below this each mix their number into the accumulator.
const MIX: u32 = 60;
/// Starts again from the first byte while the counter lasts.
const LOOP: u32 = MIX;
const HALT: u32 = MIX + 1;

/// `run(rounds)` interprets the bytes at 0: a handler per opcode up to `HALT`,
/// and the `br_table`'s default for the rest.
fn interpreter() -> String {
    let labels: String = (0..=HALT).map(|op| format!("$op{op} ")).collect();
    let blocks: String = (0..=HALT).rev().map(|op| format!("(block $op{op}\n")).collect();
    let mix: String = (0..MIX)
        .map(|op| {
            format!(
                ") (local.set $acc (i32.add (i32.rotl (local.get $acc) (i32.const {})) (i32.const {op}))) (br $next)\n",
                op % 31 + 1
            )
        })
        .collect();
    format!(
        "(module (memory (export \"memory\") 1)
          (func (export \"run\") (param $rounds i32) (result i32) (local $pc i32) (local $acc i32) (local $op i32)
            (loop $next
              (block $default
                {blocks}
                  (local.set $op (i32.load8_u (local.get $pc)))
                  (local.set $pc (i32.add (local.get $pc) (i32.const 1)))
                  (br_table {labels} $default (local.get $op))
                {mix}
                ) (local.set $rounds (i32.sub (local.get $rounds) (i32.const 1)))
                  (local.set $pc (select (i32.const 0) (local.get $pc) (local.get $rounds))) (br $next)
                ) (return (local.get $acc)))
              (local.set $acc (i32.xor (local.get $acc) (i32.mul (local.get $op) (local.get $pc))))
              (br $next))
            (unreachable)))"
    )
}

fn expected(code: &[u8], mut rounds: u32) -> u32 {
    let (mut pc, mut acc) = (0, 0u32);
    loop {
        let op = u32::from(code[pc]);
        pc += 1;
        match op {
            LOOP => {
                rounds -= 1;
                if rounds != 0 {
                    pc = 0;
                }
            }
            HALT => return acc,
            op if op < MIX => acc = acc.rotate_left(op % 31 + 1).wrapping_add(op),
            op => acc ^= op.wrapping_mul(pc as u32),
        }
    }
}

#[test]
fn every_opcode_reaches_its_handler() {
    let engine = Engine::default();
    let module = Module::new(&engine, interpreter()).unwrap();
    let mut store = Store::new(&engine, ());
    let instance = Instance::new(&mut store, &module, &[]).unwrap();
    let memory = instance.get_memory(&mut store, "memory").unwrap();
    let run = instance.get_typed_func::<u32, u32>(&mut store, "run").unwrap();
    // xorshift, so a failure repeats.
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 32) as u8
    };
    for _ in 0..50 {
        let mut code: Vec<u8> = (0..1000).map(|_| random()).filter(|&op| u32::from(op) != LOOP && u32::from(op) != HALT).collect();
        code.extend((0..=u8::MAX).filter(|&op| u32::from(op) != LOOP && u32::from(op) != HALT));
        code.extend([LOOP as u8, HALT as u8]);
        memory.write(&mut store, 0, &code).unwrap();
        assert_eq!(run.call(&mut store, 20).unwrap(), expected(&code, 20));
    }
}
