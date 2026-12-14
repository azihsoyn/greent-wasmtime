//! Heap allocations, bytes and time per spawn+join of a green thread.
//!
//! `probe_spawn_allocs [shared]`: `shared` runs threads in the shared
//! instance. `N` sets the number of spawns (default 21000), `W` the workers
//! (default 1), `GREENT_PARK_THREADS` whether finished threads' fibers
//! wait for the next spawn (default true). Allocations are listed by size in 8-byte steps.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use greent_wasmtime::greent_wasi::WasiCtxBuilder;
use greent_wasmtime::wasmtime::{Linker, Val};
use greent_wasmtime::{Embedder, Host, Options, Program, run};

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);
/// Allocations by size in 8-byte steps (the last slot takes the rest).
static SIZES: [AtomicUsize; 512] = [const { AtomicUsize::new(0) }; 512];

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        SIZES[(layout.size() / 8).min(511)].fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(new_size, Ordering::Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

struct Probe;

impl Embedder for Probe {
    type Thread = ();
    fn link(&self, _linker: &mut Linker<Host>) -> greent_wasmtime::wasmtime::Result<()> {
        Ok(())
    }
    fn spawn(&self, _parent: &mut (), _tid: i32, _start_arg: i32) -> Option<()> {
        Some(())
    }
}

const WAT: &str = r#"(module
  (import "env" "memory" (memory 1 1 shared))
  (import "wasi" "thread-spawn" (func $spawn (param i32) (result i32)))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (drop (i32.atomic.rmw.add (i32.const 0) (i32.const 1)))
    (drop (memory.atomic.notify (i32.const 0) (i32.const -1))))
  (func (export "main") (param $n i32) (local $i i32) (local $v i32)
    (i32.atomic.store (i32.const 0) (i32.const 0))
    (loop $spawn
      (drop (call $spawn (i32.const 0)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (loop $wait
        (local.set $v (i32.atomic.load (i32.const 0)))
        (if (i32.lt_u (local.get $v) (local.get $i))
          (then (drop (memory.atomic.wait32 (i32.const 0) (local.get $v) (i64.const -1))) (br $wait))))
      (br_if $spawn (i32.lt_u (local.get $i) (local.get $n))))))"#;

fn main() {
    let shared = std::env::args().nth(1).as_deref() == Some("shared");
    let workers = std::env::var("W").map_or(1, |v| v.parse().unwrap());
    let mut options = Options {
        workers,
        cache: false,
        ..Options::default()
    };
    options.tuning.shared_instance = shared;
    if let Ok(v) = std::env::var("GREENT_PARK_THREADS") {
        options.tuning.park_threads = v == "true";
    }
    let program = Program::new(&options, WAT.as_bytes()).unwrap();
    let embedder = Arc::new(Probe);
    // Two runs that differ only in the number of spawns: the difference is per spawn.
    let at = |n: i32| {
        let (a, b) = (
            ALLOCS.load(Ordering::Relaxed),
            BYTES.load(Ordering::Relaxed),
        );
        let t = Instant::now();
        run(
            &program,
            embedder.clone(),
            (),
            WasiCtxBuilder::new(),
            "main",
            &[Val::I32(n)],
        )
        .unwrap();
        (
            ALLOCS.load(Ordering::Relaxed) - a,
            BYTES.load(Ordering::Relaxed) - b,
            t.elapsed(),
        )
    };
    at(1000);
    let (a1, b1, _) = at(1000);
    let total: i32 = std::env::var("N").map_or(21_000, |v| v.parse().unwrap());
    let sizes: Vec<usize> = SIZES.iter().map(|c| c.load(Ordering::Relaxed)).collect();
    let (a2, b2, t2) = at(total);
    let n = (total - 1000) as f64;
    println!(
        "{}: {:.1} allocations, {:.0} bytes per spawn+join ({:.0} ns)",
        if shared {
            "shared instance"
        } else {
            "own instance"
        },
        // Signed: the smaller run may allocate more (the first fibers).
        (a2 as f64 - a1 as f64) / n,
        (b2 as f64 - b1 as f64) / n,
        t2.as_nanos() as f64 / total as f64
    );
    for (i, c) in SIZES.iter().enumerate() {
        let per = (c.load(Ordering::Relaxed) - sizes[i]) as f64 / n;
        if per >= 0.1 {
            println!("  {:>5} bytes: {per:.2} per spawn+join", i * 8);
        }
    }
}
