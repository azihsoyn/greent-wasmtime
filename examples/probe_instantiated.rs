//! Cost of `Embedder::instantiated` on each spawn: none, two globals set by
//! name (`get` to check, then `set`, as Ayu does), and the same by
//! `GlobalIndex`. Prints ns per spawn+join, one worker, median of rounds.

use std::sync::{Arc, OnceLock};
use std::time::Instant;

use greent_wasmtime::greent_wasi::WasiCtxBuilder;
use greent_wasmtime::wasmtime::{Linker, Val};
use greent_wasmtime::{Embedder, GlobalIndex, Host, InstanceGlobals, Options, Program, run};

const SPAWNS: i32 = 20_000;
const ROUNDS: usize = 9;
const SWITCHES: [&str; 2] = ["mode", "seed"];

#[derive(Clone, Copy, PartialEq)]
enum Way {
    None,
    Name,
    Index,
}

struct Probe {
    way: Way,
    index: OnceLock<Vec<Option<GlobalIndex>>>,
}

impl Embedder for Probe {
    type Thread = ();

    fn link(&self, _linker: &mut Linker<Host>) -> greent_wasmtime::wasmtime::Result<()> {
        Ok(())
    }

    fn spawn(&self, _parent: &mut (), _tid: i32, _start_arg: i32) -> Option<()> {
        Some(())
    }

    fn instantiated(&self, _thread: &mut (), globals: &mut InstanceGlobals<'_>) -> greent_wasmtime::wasmtime::Result<()> {
        match self.way {
            Way::None => {}
            Way::Name => {
                for name in SWITCHES {
                    if globals.get(name).is_some() {
                        globals.set(name, Val::I32(1))?;
                    }
                }
            }
            Way::Index => {
                let index = self.index.get_or_init(|| SWITCHES.iter().map(|n| globals.index(n)).collect());
                for i in index.iter().flatten() {
                    globals.set_at(*i, Val::I32(1))?;
                }
            }
        }
        Ok(())
    }
}

fn main() {
    // Ten more exported globals, as a compiled program has.
    let others: String = (0..10).map(|i| format!("(global (export \"g{i}\") (mut i32) (i32.const 0))\n")).collect();
    let wat = format!(
        r#"(module
  (import "env" "memory" (memory 1 1 shared))
  (import "wasi" "thread-spawn" (func $spawn (param i32) (result i32)))
  (global (export "mode") (mut i32) (i32.const 0))
  (global (export "seed") (mut i32) (i32.const 0))
  {others}
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (drop (i32.atomic.rmw.add (i32.const 0) (i32.const 1)))
    (drop (memory.atomic.notify (i32.const 0) (i32.const -1))))
  (func (export "main") (param $n i32) (local $i i32) (local $v i32)
    (loop $spawn
      (drop (call $spawn (i32.const 0)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (loop $wait
        (local.set $v (i32.atomic.load (i32.const 0)))
        (if (i32.lt_u (local.get $v) (local.get $i))
          (then (drop (memory.atomic.wait32 (i32.const 0) (local.get $v) (i64.const -1))) (br $wait))))
      (br_if $spawn (i32.lt_u (local.get $i) (local.get $n))))))"#
    );
    let mut options = Options { workers: 1, cache: false, ..Options::default() };
    options.tuning.shared_instance = false;
    let program = Program::new(&options, wat.as_bytes()).unwrap();
    let ways = [("none", Way::None), ("name", Way::Name), ("index", Way::Index)];
    let mut times: Vec<Vec<f64>> = vec![Vec::new(); ways.len()];
    for round in 0..=ROUNDS {
        for (k, (_, way)) in ways.iter().enumerate() {
            let probe = Arc::new(Probe { way: *way, index: OnceLock::new() });
            let started = Instant::now();
            run(&program, probe, (), WasiCtxBuilder::new(), "main", &[Val::I32(SPAWNS)]).unwrap();
            // The first round warms up.
            if round > 0 {
                times[k].push(started.elapsed().as_nanos() as f64 / SPAWNS as f64);
            }
        }
    }
    for ((name, _), t) in ways.iter().zip(&mut times) {
        t.sort_by(f64::total_cmp);
        println!("{name:>5}: {:.0} ns per spawn+join (min {:.0}, max {:.0})", t[t.len() / 2], t[0], t[t.len() - 1]);
    }
}
