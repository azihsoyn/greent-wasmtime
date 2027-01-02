//! The embedding API (`greent_wasmtime::embed`, docs/16): host functions
//! reading a thread's state, the spawn hook, traps in spawned threads,
//! stopping a run, calls aside, `blocking`, and entries with arguments.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use greent_wasmtime::greent_wasi::WasiCtxBuilder;
use greent_wasmtime::wasmtime::{Caller, Linker, Val};
use greent_wasmtime::{ConfigHook, Embedder, End, GlobalIndex, Host, InstanceGlobals, OnTrap, Options, Program, RunHandle, Trapped, block_on, blocking, blocking_briefly, run};

/// Generous bound for "returns promptly" (the machine may be loaded).
const PROMPT: Duration = Duration::from_secs(3);
const SLEEP: Duration = Duration::from_millis(300);

struct Thread {
    name: String,
    children: u32,
}

impl Thread {
    fn main() -> Thread {
        Thread { name: "0".into(), children: 0 }
    }
}

#[derive(Default)]
struct Log {
    records: Mutex<Vec<String>>,
    trapped: Mutex<Vec<String>>,
    done: Mutex<Vec<String>>,
    started: Mutex<Option<RunHandle>>,
    start_args: Mutex<Vec<i32>>,
    /// (start_arg, the trapped instance's exported global `site`).
    trap_sites: Mutex<Vec<(i32, Option<i32>)>>,
}

struct Test {
    log: Arc<Log>,
    on_trap: OnTrap,
}

impl Test {
    fn new(on_trap: OnTrap) -> (Arc<Test>, Arc<Log>) {
        let log = Arc::new(Log::default());
        (Arc::new(Test { log: log.clone(), on_trap }), log)
    }
}

impl Embedder for Test {
    type Thread = Thread;

    fn link(&self, linker: &mut Linker<Host>) -> greent_wasmtime::wasmtime::Result<()> {
        let log = self.log.clone();
        linker.func_wrap("test", "record", move |mut caller: Caller<'_, Host>| {
            let name = caller.data_mut().thread::<Thread>().name.clone();
            log.records.lock().unwrap().push(name);
        })?;
        linker.func_wrap("test", "stop", |caller: Caller<'_, Host>| caller.data().run_handle().stop())?;
        linker.func_wrap("test", "worker", || greent_wasmtime::executor::current_worker().map_or(-2, |w| w as i32))?;
        linker.func_wrap("test", "aside", |mut caller: Caller<'_, Host>| -> greent_wasmtime::wasmtime::Result<i32> {
            let run = caller.data().run_handle();
            let aside = block_on(&mut caller, run.call_aside_async(Thread::main(), "read", &[]))?;
            assert_eq!(aside.thread.name, "0");
            Ok(aside.result?[0].unwrap_i32())
        })?;
        // Waits in `block_on` long enough for the parked thread's stack to be
        // compacted (with a short `compact` interval).
        linker.func_wrap("test", "nap", |mut caller: Caller<'_, Host>| -> greent_wasmtime::wasmtime::Result<()> {
            block_on(&mut caller, greent_wasmtime::timer::sleep(Duration::from_millis(150)))
        })?;
        // Reads a byte another OS thread writes to a non-blocking socket after
        // SLEEP, waiting with `wait_ready`; returns the byte.
        linker.func_wrap("test", "read_ready", |mut caller: Caller<'_, Host>| -> greent_wasmtime::wasmtime::Result<i32> {
            use std::io::{Read, Write};
            use std::os::fd::AsRawFd;
            let (mut a, mut b) = std::os::unix::net::UnixStream::pair()?;
            a.set_nonblocking(true)?;
            std::thread::spawn(move || {
                std::thread::sleep(SLEEP);
                b.write_all(&[7]).unwrap();
            });
            let mut buf = [0u8];
            let byte = loop {
                match a.read(&mut buf) {
                    Ok(_) => break buf[0],
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(greent_wasmtime::embed::wait_ready(&mut caller, a.as_raw_fd(), false, None)?);
                    }
                    Err(e) => return Err(e.into()),
                }
            };
            greent_wasmtime::embed::forget(a.as_raw_fd());
            Ok(byte.into())
        })?;
        // Waits 50 ms for a socket nothing writes to; returns `wait_ready`'s
        // result, which must be false.
        linker.func_wrap("test", "ready_times_out", |mut caller: Caller<'_, Host>| -> greent_wasmtime::wasmtime::Result<i32> {
            use std::os::fd::AsRawFd;
            let (a, _b) = std::os::unix::net::UnixStream::pair()?;
            a.set_nonblocking(true)?;
            let started = Instant::now();
            let ready = greent_wasmtime::embed::wait_ready(&mut caller, a.as_raw_fd(), false, Some(Duration::from_millis(50)))?;
            assert!(started.elapsed() >= Duration::from_millis(50));
            greent_wasmtime::embed::forget(a.as_raw_fd());
            Ok(ready.into())
        })?;
        linker.func_wrap("test", "sleep", |mut caller: Caller<'_, Host>| -> greent_wasmtime::wasmtime::Result<()> {
            blocking(&mut caller, || std::thread::sleep(SLEEP))
        })?;
        linker.func_wrap("test", "sleep_briefly", |mut caller: Caller<'_, Host>| -> greent_wasmtime::wasmtime::Result<()> {
            blocking_briefly(&mut caller, || std::thread::sleep(SLEEP))
        })?;
        // Wakes the thread waiting at address 8 from the host, retrying until
        // it has started waiting.
        linker.func_wrap("test", "poke", |mut caller: Caller<'_, Host>| -> greent_wasmtime::wasmtime::Result<()> {
            let run = caller.data().run_handle();
            let name = caller.data_mut().thread::<Thread>().name.clone();
            assert_eq!(caller.data().thread_ref::<Thread>().name, name);
            let deadline = Instant::now() + PROMPT;
            while run.notify(8, 1) == 0 {
                assert!(Instant::now() < deadline, "the waiter never parked");
                block_on(&mut caller, greent_wasmtime::timer::sleep(Duration::from_millis(1)))?;
            }
            Ok(())
        })?;
        // Gives the spawned thread time to park, sets the flag at 16, then
        // wakes every waiter once. Parked, the thread is woken; not yet
        // parked, its next wait returns at once (the permit). Either way it
        // sees the flag and ends.
        linker.func_wrap("test", "flag_and_wake", |mut caller: Caller<'_, Host>| -> greent_wasmtime::wasmtime::Result<()> {
            block_on(&mut caller, greent_wasmtime::timer::sleep(Duration::from_millis(50)))?;
            // SAFETY: an aligned atomic store to the guest's shared memory.
            unsafe { (*(caller.data().memory().data()[16..].as_ptr() as *const std::sync::atomic::AtomicU32)).store(1, std::sync::atomic::Ordering::SeqCst) };
            caller.data().run_handle().wake_all();
            Ok(())
        })?;
        linker.func_wrap("test", "extern", |mut caller: Caller<'_, Host>| {
            greent_wasmtime::wasmtime::ExternRef::new(&mut caller, 7i32).map(Some)
        })?;
        // Shadows greent's own `ayu:clock.monotonic`.
        linker.func_wrap("ayu:clock", "monotonic", |_: Caller<'_, Host>| -> i64 { 7 })?;
        Ok(())
    }

    fn started(&self, run: &RunHandle) {
        *self.log.started.lock().unwrap() = Some(*run);
    }

    fn spawn(&self, parent: &mut Thread, _tid: i32, start_arg: i32) -> Option<Thread> {
        self.log.start_args.lock().unwrap().push(start_arg);
        parent.children += 1;
        Some(Thread { name: format!("{}.{}", parent.name, parent.children), children: 0 })
    }

    fn thread_trapped(&self, thread: &mut Thread, trap: &Trapped<'_>) -> OnTrap {
        self.log.trapped.lock().unwrap().push(format!("{}: {:?}", thread.name, trap.error));
        let site = trap.globals.iter().find(|(n, _)| n == "site").map(|(_, v)| v.unwrap_i32());
        self.log.trap_sites.lock().unwrap().push((trap.start_arg, site));
        self.on_trap
    }

    /// Sets the exported global `mode`, where a module has one, to 5.
    fn instantiated(&self, _thread: &mut Thread, globals: &mut InstanceGlobals<'_>) -> greent_wasmtime::wasmtime::Result<()> {
        if globals.get("mode").is_some() {
            globals.set("mode", Val::I32(5))?;
        }
        Ok(())
    }

    fn thread_done(&self, thread: Thread) {
        self.log.done.lock().unwrap().push(thread.name);
    }
}

fn options(workers: usize) -> Options {
    Options { workers, cache: false, ..Options::default() }
}

fn sorted(v: &Mutex<Vec<String>>) -> Vec<String> {
    let mut v = v.lock().unwrap().clone();
    v.sort();
    v
}

/// Waits for spawned threads still reporting their end after `run` returned.
fn wait_for(v: &Mutex<Vec<String>>, n: usize) -> Vec<String> {
    let deadline = Instant::now() + PROMPT;
    while v.lock().unwrap().len() < n && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    sorted(v)
}

/// The counter at address 0 counts finished threads; `$wait_count` waits
/// until it reaches `n`.
const COMMON: &str = r#"
  (func $wait_count (param $n i32) (local $v i32)
    (loop $l
      (local.set $v (i32.atomic.load (i32.const 0)))
      (if (i32.lt_u (local.get $v) (local.get $n))
        (then
          (drop (memory.atomic.wait32 (i32.const 0) (local.get $v) (i64.const -1)))
          (br $l)))))
  (func $finished
    (drop (i32.atomic.rmw.add (i32.const 0) (i32.const 1)))
    (drop (memory.atomic.notify (i32.const 0) (i32.const -1))))
"#;

/// `body`'s imports go first, as WAT wants them before any function.
fn module(body: &str) -> String {
    let (imports, rest): (Vec<&str>, Vec<&str>) = body.lines().partition(|l| l.trim_start().starts_with("(import"));
    format!(
        r#"(module
  (import "env" "memory" (memory 1 1 shared))
  (import "wasi" "thread-spawn" (func $spawn (param i32) (result i32)))
  {}
  {COMMON}
  {})"#,
        imports.join("\n"),
        rest.join("\n")
    )
}

#[test]
fn host_functions_read_the_thread_state_and_spawns_name_children() {
    // Arg 1: the thread spawns a child of its own.
    let wat = module(
        r#"
  (import "test" "record" (func $record))
  (import "ayu:clock" "monotonic" (func $monotonic (result i64)))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (call $record)
    (if (local.get $arg) (then (drop (call $spawn (i32.const 0)))))
    (call $finished))
  (func (export "main") (result i64)
    (call $record)
    (drop (call $spawn (i32.const 1)))
    (drop (call $spawn (i32.const 0)))
    (call $wait_count (i32.const 3))
    (call $monotonic))
"#,
    );
    let program = Program::new(&options(2), wat.as_bytes()).unwrap();
    let (test, log) = Test::new(OnTrap::Exit);
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    // The embedder's `ayu:clock.monotonic` shadows greent's.
    assert_eq!(out.results[0].unwrap_i64(), 7);
    assert_eq!(out.main.name, "0");
    assert_eq!(out.main.children, 2);
    assert_eq!(sorted(&log.records), ["0", "0.1", "0.1.1", "0.2"]);
    assert_eq!(wait_for(&log.done, 3), ["0.1", "0.1.1", "0.2"]);
    assert!(log.started.lock().unwrap().is_some());
}

/// Waiter queues (shared-everything-threads): spawned threads wait on a queue
/// in a shared global while a shared flag is 0. Address 4 counts the threads
/// that are about to wait, address 8 sums what their waits returned.
const WAITQUEUE: &str = r#"
  (global $q (shared (ref (shared waitqueue))) (waitqueue.new))
  (global $flag (shared mut i32) (i32.const 0))
  (func $wait_arrived (param $n i32) (local $v i32)
    (loop $l
      (local.set $v (i32.atomic.load (i32.const 4)))
      (if (i32.lt_u (local.get $v) (local.get $n))
        (then
          (drop (memory.atomic.wait32 (i32.const 4) (local.get $v) (i64.const -1)))
          (br $l)))))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (drop (i32.atomic.rmw.add (i32.const 4) (i32.const 1)))
    (drop (memory.atomic.notify (i32.const 4) (i32.const -1)))
    (drop (i32.atomic.rmw.add (i32.const 8)
      (global.wait $flag (global.get $q) (i32.const 0) (i64.const -1))))
    (call $finished))
"#;

#[test]
fn waitqueue_notify_wakes_threads_waiting_on_a_global() {
    // The flag stays 0, so every wait ends by a notify and returns 0. A thread
    // can lose its worker between announcing itself and waiting, so main
    // notifies until it has woken all three.
    let wat = module(&format!(
        r#"{WAITQUEUE}
  (func (export "main") (result i32 i32) (local $woken i32)
    (drop (call $spawn (i32.const 0)))
    (drop (call $spawn (i32.const 0)))
    (drop (call $spawn (i32.const 0)))
    (call $wait_arrived (i32.const 3))
    (loop $again
      (local.set $woken (i32.add (local.get $woken)
        (waitqueue.notify (global.get $q) (i32.const -1))))
      (if (i32.lt_u (local.get $woken) (i32.const 3))
        (then
          (drop (memory.atomic.wait32 (i32.const 12) (i32.const 0) (i64.const 1000000)))
          (br $again))))
    (local.get $woken)
    (call $wait_count (i32.const 3))
    (i32.atomic.load (i32.const 8)))
"#
    ));
    let program = Program::new(&options(1), wat.as_bytes()).unwrap();
    let (test, _log) = Test::new(OnTrap::Exit);
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    assert_eq!(out.results[0].unwrap_i32(), 3, "threads woken");
    assert_eq!(out.results[1].unwrap_i32(), 0, "every wait was notified");
}

#[test]
fn waitqueue_waits_end_when_the_run_ends() {
    // Nothing notifies the threads; main returning ends the run, which must
    // wake them instead of leaving their workers or the run hanging.
    let wat = module(&format!(
        r#"{WAITQUEUE}
  (func (export "main") (result i32)
    (drop (call $spawn (i32.const 0)))
    (drop (call $spawn (i32.const 0)))
    (call $wait_arrived (i32.const 2))
    (i32.const 42))
"#
    ));
    for workers in [1, 2] {
        let program = Program::new(&options(workers), wat.as_bytes()).unwrap();
        let (test, _log) = Test::new(OnTrap::Exit);
        let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
        assert!(matches!(out.end, End::Returned), "{:?}", out.end);
        assert_eq!(out.results[0].unwrap_i32(), 42);
    }
}

#[test]
fn shared_gc_objects_pass_between_threads() {
    // Each spawned thread builds a linked list of shared structs, more than one
    // allocation chunk of the shared GC heap, and publishes its head in a shared
    // table; main walks every list (docs/17, stage 2).
    let wat = module(
        r#"
  (type $node (shared (struct (field i32) (field (ref null $node)))))
  (table $t shared 4 (ref null $node))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (local $head (ref null $node)) (local $i i32)
    (loop $l
      (local.set $head (struct.new $node (local.get $arg) (local.get $head)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $i) (i32.const 10000))))
    (table.atomic.set seqcst $t (local.get $arg) (local.get $head))
    (call $finished))
  (func (export "main") (result i32)
    (local $i i32) (local $n (ref null $node)) (local $sum i32)
    (drop (call $spawn (i32.const 0)))
    (drop (call $spawn (i32.const 1)))
    (drop (call $spawn (i32.const 2)))
    (drop (call $spawn (i32.const 3)))
    (call $wait_count (i32.const 4))
    (loop $tables
      (local.set $n (table.atomic.get seqcst $t (local.get $i)))
      (block $end
        (loop $walk
          (br_if $end (ref.is_null (local.get $n)))
          (local.set $sum (i32.add (local.get $sum) (i32.add (struct.get $node 0 (local.get $n)) (i32.const 1))))
          (local.set $n (struct.get $node 1 (local.get $n)))
          (br $walk)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $tables (i32.lt_u (local.get $i) (i32.const 4))))
    (local.get $sum))
"#,
    );
    for workers in [1, 4] {
        let program = Program::new(&options(workers), wat.as_bytes()).unwrap();
        let (test, _log) = Test::new(OnTrap::Exit);
        let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
        assert!(matches!(out.end, End::Returned), "{:?}", out.end);
        // Thread k's 10,000 nodes each add k + 1.
        assert_eq!(out.results[0].unwrap_i32(), 10_000 * (1 + 2 + 3 + 4));
    }
}

#[test]
fn the_shared_gc_heap_is_collected() {
    // Four threads allocate far more garbage than half the shared GC heap
    // (512 MiB) holds, while each keeps a list of 1,000 nodes in a local, a node
    // in a per-thread global and a node in the shared table; collections must
    // copy all of those from every thread's store and update them (docs/17,
    // stage 2b).
    let wat = module(
        r#"
  (type $node (shared (struct (field i32) (field (ref null $node)))))
  (table $t shared 4 (ref null $node))
  (global $mine (mut (ref null $node)) (ref.null $node))
  (func $sum (param $n (ref null $node)) (result i32) (local $sum i32)
    (block $end
      (loop $walk
        (br_if $end (ref.is_null (local.get $n)))
        (local.set $sum (i32.add (local.get $sum) (struct.get $node 0 (local.get $n))))
        (local.set $n (struct.get $node 1 (local.get $n)))
        (br $walk)))
    (local.get $sum))
  (func $work (param $k i32) (result i32)
    (local $head (ref null $node)) (local $i i32)
    (loop $build
      (local.set $head (struct.new $node (local.get $k) (local.get $head)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $build (i32.lt_u (local.get $i) (i32.const 1000))))
    (global.set $mine (struct.new $node (i32.const 7) (ref.null $node)))
    (table.atomic.set seqcst $t (local.get $k) (struct.new $node (local.get $k) (ref.null $node)))
    (local.set $i (i32.const 0))
    (loop $garbage
      (drop (struct.new $node (local.get $i) (local.get $head)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $garbage (i32.lt_u (local.get $i) (i32.const 20000000))))
    (i32.add
      (call $sum (local.get $head))
      (i32.add
        (struct.get $node 0 (ref.as_non_null (global.get $mine)))
        (struct.get $node 0 (ref.as_non_null (table.atomic.get seqcst $t (local.get $k)))))))
  (global $total (shared mut i32) (i32.const 0))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (drop (global.atomic.rmw.add seqcst $total (call $work (local.get $arg))))
    (call $finished))
  (func (export "main") (result i32)
    (drop (call $spawn (i32.const 1)))
    (drop (call $spawn (i32.const 2)))
    (drop (call $spawn (i32.const 3)))
    (drop (global.atomic.rmw.add seqcst $total (call $work (i32.const 0))))
    (call $wait_count (i32.const 3))
    (global.atomic.get seqcst $total))
"#,
    );
    // With async preemption, collections stop the threads at GC safepoint
    // sites they patch in; with 1 worker, signals also park the threads inside
    // wasm functions, which collections must wait out. Without it, they stop
    // the threads at epoch checks.
    for (workers, async_preemption) in [(1, true), (4, true), (1, false), (4, false)] {
        let options = Options { async_preemption: async_preemption && options(1).async_preemption, ..options(workers) };
        let program = Program::new(&options, wat.as_bytes()).unwrap();
        assert_eq!(program.module().has_gc_safepoints(), options.async_preemption);
        let (test, _log) = Test::new(OnTrap::Exit);
        let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
        assert!(matches!(out.end, End::Returned), "{:?}", out.end);
        // Thread k: a list of 1,000 k's, 7 and k.
        assert_eq!(out.results[0].unwrap_i32(), (0..4).map(|k| 1000 * k + 7 + k).sum::<i32>());
    }
}

#[test]
fn a_gc_reference_in_a_thread_global_survives_collections() {
    // An exception tag and no shared state: each thread has its own instance
    // and GC heap, and `$keep`, a mutable global, lives in the store context
    // under the pinned store context. Collections must copy its node once,
    // and the list built in a local must survive them too.
    let wat = module(
        r#"
  (tag $t)
  (type $node (struct (field i32) (field (ref null $node))))
  (global $keep (mut (ref null $node)) (ref.null $node))
  (func (export "wasi_thread_start") (param i32 i32))
  (func (export "main") (result i32)
    (local $head (ref null $node)) (local $i i32)
    (global.set $keep (struct.new $node (i32.const 7) (ref.null $node)))
    (loop $build
      (local.set $head (struct.new $node (i32.const 1) (local.get $head)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $build (i32.lt_u (local.get $i) (i32.const 200000))))
    (local.set $i (i32.const 0))
    (block $end
      (loop $walk
        (br_if $end (ref.is_null (local.get $head)))
        (local.set $i (i32.add (local.get $i) (struct.get $node 0 (local.get $head))))
        (local.set $head (struct.get $node 1 (local.get $head)))
        (br $walk)))
    (i32.add (local.get $i) (struct.get $node 0 (ref.as_non_null (global.get $keep)))))
"#,
    );
    let program = Program::new(&options(1), wat.as_bytes()).unwrap();
    let (test, _log) = Test::new(OnTrap::Exit);
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    assert_eq!(out.results[0].unwrap_i32(), 200_007);
}

#[test]
fn the_shared_gc_heap_is_collected_while_a_thread_waits_on_a_waitqueue() {
    // A thread parked on a waitqueue is stopped for the collections main's
    // garbage needs (more than half the shared GC heap); main notifies it
    // only after them, so a collection that waited for it would never end.
    let wat = module(&format!(
        r#"{WAITQUEUE}
  (type $node (shared (struct (field i32) (field (ref null $node)))))
  (func (export "main") (result i32)
    (local $keep (ref null $node)) (local $i i32)
    (drop (call $spawn (i32.const 0)))
    (call $wait_arrived (i32.const 1))
    (local.set $keep (struct.new $node (i32.const 5) (ref.null $node)))
    (loop $garbage
      (drop (struct.new $node (local.get $i) (local.get $keep)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $garbage (i32.lt_u (local.get $i) (i32.const 40000000))))
    (global.atomic.set seqcst $flag (i32.const 1))
    (drop (waitqueue.notify (global.get $q) (i32.const -1)))
    (call $wait_count (i32.const 1))
    (struct.get $node 0 (ref.as_non_null (local.get $keep))))
"#
    ));
    for workers in [1, 4] {
        let program = Program::new(&options(workers), wat.as_bytes()).unwrap();
        let (test, _log) = Test::new(OnTrap::Exit);
        let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
        assert!(matches!(out.end, End::Returned), "{:?}", out.end);
        assert_eq!(out.results[0].unwrap_i32(), 5);
    }
}

#[test]
fn the_shared_gc_heap_is_collected_while_a_thread_blocks_in_a_wasi_call() {
    // The thread blocks in `path_open` on a FIFO, which returns once a writer
    // opens it: the test opens it only after main has made the garbage (more
    // than half the shared GC heap) and created `done`. A collection that
    // waited for the thread would wait until the test gives up.
    let wat = module(
        r#"
  (import "wasi_snapshot_preview1" "path_open" (func $open (param i32 i32 i32 i32 i32 i64 i64 i32 i32) (result i32)))
  (type $node (shared (struct (field i32) (field (ref null $node)))))
  (data (memory 0) (i32.const 64) "fifo")
  (data (memory 0) (i32.const 80) "done")
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (drop (i32.atomic.rmw.add (i32.const 4) (i32.const 1)))
    ;; Read rights.
    (i32.atomic.store (i32.const 8)
      (call $open (i32.const 3) (i32.const 0) (i32.const 64) (i32.const 4) (i32.const 0) (i64.const 2) (i64.const 0) (i32.const 0) (i32.const 96)))
    (call $finished))
  (func (export "main") (result i32 i32 i32)
    (local $keep (ref null $node)) (local $i i32)
    (drop (call $spawn (i32.const 0)))
    (loop $arrived
      (br_if $arrived (i32.eqz (i32.atomic.load (i32.const 4)))))
    (local.set $keep (struct.new $node (i32.const 5) (ref.null $node)))
    (loop $garbage
      (drop (struct.new $node (local.get $i) (local.get $keep)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $garbage (i32.lt_u (local.get $i) (i32.const 40000000))))
    (struct.get $node 0 (ref.as_non_null (local.get $keep)))
    ;; Create, with write rights.
    (call $open (i32.const 3) (i32.const 0) (i32.const 80) (i32.const 4) (i32.const 1) (i64.const 64) (i64.const 0) (i32.const 0) (i32.const 100))
    (call $wait_count (i32.const 1))
    (i32.atomic.load (i32.const 8)))
"#,
    );
    for async_preemption in [true, false] {
        let dir = std::env::temp_dir().join(format!("greent-gc-fifo-{}-{async_preemption}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fifo = dir.join("fifo");
        assert!(std::process::Command::new("mkfifo").arg(&fifo).status().unwrap().success());
        let writer = {
            let dir = dir.clone();
            std::thread::spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(30);
                while !dir.join("done").exists() && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(10));
                }
                let made_in_time = dir.join("done").exists();
                drop(std::fs::OpenOptions::new().write(true).open(dir.join("fifo")).unwrap());
                made_in_time
            })
        };
        let options = Options { async_preemption: async_preemption && options(1).async_preemption, ..options(4) };
        let program = Program::new(&options, wat.as_bytes()).unwrap();
        let (test, _log) = Test::new(OnTrap::Exit);
        let mut wasi = WasiCtxBuilder::new();
        wasi.preopen_dir(&dir, "/");
        let out = run(&program, test, Thread::main(), wasi, "main", &[]).unwrap();
        let made_in_time = writer.join().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(matches!(out.end, End::Returned), "{:?}", out.end);
        assert!(made_in_time, "the collections waited for the thread in path_open");
        let results: Vec<i32> = out.results.iter().map(|v| v.unwrap_i32()).collect();
        // The kept node, and both opens succeeded.
        assert_eq!(results, [5, 0, 0]);
    }
}

#[test]
fn the_shared_gc_heap_is_collected_while_threads_sleep_in_wasi_calls() {
    // Three threads sleep 1 µs in `poll_oneoff` over and over, each keeping a
    // node, while main makes garbage for several collections, each copying
    // main's list of 2 million nodes: the threads' fibers suspend and resume
    // inside WASI calls while collections run.
    let wat = module(
        r#"
  (import "wasi_snapshot_preview1" "poll_oneoff" (func $poll (param i32 i32 i32 i32) (result i32)))
  (type $node (shared (struct (field i32) (field (ref null $node)))))
  (global $total (shared mut i32) (i32.const 0))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (local $keep (ref null $node)) (local $sub i32) (local $n i32)
    (local.set $sub (i32.add (i32.const 256) (i32.mul (local.get $arg) (i32.const 128))))
    ;; A clock subscription (tag 0) on the monotonic clock: 1 µs.
    (i32.store (i32.add (local.get $sub) (i32.const 16)) (i32.const 1))
    (i64.store (i32.add (local.get $sub) (i32.const 24)) (i64.const 1000))
    (local.set $keep (struct.new $node (local.get $arg) (ref.null $node)))
    (loop $sleep
      (drop (call $poll (local.get $sub) (i32.add (local.get $sub) (i32.const 48))
        (i32.const 1) (i32.add (local.get $sub) (i32.const 80))))
      (drop (struct.new $node (local.get $n) (local.get $keep)))
      (local.set $n (i32.add (local.get $n) (i32.const 1)))
      (br_if $sleep (i32.eqz (i32.atomic.load (i32.const 12)))))
    (drop (global.atomic.rmw.add seqcst $total
      (i32.add (struct.get $node 0 (ref.as_non_null (local.get $keep)))
        (i32.ne (local.get $n) (i32.const 0)))))
    (call $finished))
  (func (export "main") (result i32)
    (local $keep (ref null $node)) (local $i i32)
    (drop (call $spawn (i32.const 1)))
    (drop (call $spawn (i32.const 2)))
    (drop (call $spawn (i32.const 3)))
    (loop $list
      (local.set $keep (struct.new $node (i32.const 0) (local.get $keep)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $list (i32.lt_u (local.get $i) (i32.const 2000000))))
    (local.set $keep (struct.new $node (i32.const 100) (local.get $keep)))
    (local.set $i (i32.const 0))
    (loop $garbage
      (drop (struct.new $node (local.get $i) (local.get $keep)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $garbage (i32.lt_u (local.get $i) (i32.const 100000000))))
    (i32.atomic.store (i32.const 12) (i32.const 1))
    (call $wait_count (i32.const 3))
    (i32.add (global.atomic.get seqcst $total) (struct.get $node 0 (ref.as_non_null (local.get $keep)))))
"#,
    );
    for (workers, async_preemption) in [(1, true), (4, true), (4, false)] {
        let options = Options { async_preemption: async_preemption && options(1).async_preemption, ..options(workers) };
        let program = Program::new(&options, wat.as_bytes()).unwrap();
        let (test, _log) = Test::new(OnTrap::Exit);
        let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
        assert!(matches!(out.end, End::Returned), "{:?}", out.end);
        // Each thread's k plus 1 for having slept, and main's 100.
        assert_eq!(out.results[0].unwrap_i32(), (1..4).map(|k| k + 1).sum::<i32>() + 100);
    }
}

#[test]
fn greent_worker_holds_the_running_worker_while_greent_no_preempt_is_set() {
    // Nine threads on two workers spin, and between spins set
    // `greent:no_preempt`, read `greent:worker` and ask the host which worker
    // runs them. The two must agree: the thread never moves to another worker
    // between them. They count mismatches (address 32) and how often the
    // worker they see changes (36), which shows the threads do move.
    let wat = module(
        r#"
  (import "test" "worker" (func $worker (result i32)))
  (global $w (export "greent:worker") (mut i32) (i32.const -1))
  (global $np (export "greent:no_preempt") (mut i32) (i32.const 0))
  (func $check (local $i i32) (local $a i32) (local $last i32) (local $j i32)
    (local.set $last (i32.const -1))
    (loop $l
      ;; Outside the section, where signals make the thread yield.
      (local.set $j (i32.const 0))
      (loop $spin
        (local.set $j (i32.add (local.get $j) (i32.const 1)))
        (br_if $spin (i32.lt_u (local.get $j) (i32.const 2000))))
      (global.set $np (i32.const 1))
      (local.set $a (global.get $w))
      ;; Inside the section, where signals must not make it yield.
      (local.set $j (i32.const 0))
      (loop $work
        (local.set $j (i32.add (local.get $j) (i32.const 1)))
        (br_if $work (i32.lt_u (local.get $j) (i32.const 2000))))
      (if (i32.ne (local.get $a) (call $worker))
        (then (drop (i32.atomic.rmw.add (i32.const 32) (i32.const 1)))))
      (global.set $np (i32.const 0))
      (if (i32.ne (local.get $a) (local.get $last))
        (then
          (drop (i32.atomic.rmw.add (i32.const 36) (i32.const 1)))
          (local.set $last (local.get $a))))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $i) (i32.const 20000)))))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (call $check)
    (call $finished))
  (func (export "main") (result i32 i32)
    (local $i i32)
    (loop $spawn
      (drop (call $spawn (i32.const 0)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $spawn (i32.lt_u (local.get $i) (i32.const 8))))
    (call $check)
    (call $wait_count (i32.const 8))
    (i32.atomic.load (i32.const 32))
    (i32.atomic.load (i32.const 36)))
"#,
    );
    for async_preemption in [true, false] {
        let options = Options { async_preemption: async_preemption && options(1).async_preemption, ..options(2) };
        let program = Program::new(&options, wat.as_bytes()).unwrap();
        let (test, _log) = Test::new(OnTrap::Exit);
        let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
        assert!(matches!(out.end, End::Returned), "{:?}", out.end);
        let mismatches = out.results[0].unwrap_i32();
        let changes = out.results[1].unwrap_i32();
        assert_eq!(mismatches, 0, "async_preemption={async_preemption}");
        // Each thread's first value counts once; more means they moved.
        assert!(changes > 9, "the threads never moved between workers ({changes})");
    }
}

#[test]
fn a_waitqueue_key_is_not_reused_while_a_thread_waits_on_it() {
    // The thread waits (10 s at most) on a queue nothing else refers to, so
    // main's collections find it dead. Main then makes and notifies queues;
    // one that took the waiting queue's key would wake the thread, whose wait
    // must instead time out (2).
    let wat = module(&format!(
        r#"{WAITQUEUE}
  (type $node (shared (struct (field i32) (field (ref null $node)))))
  (global $flag2 (shared mut i32) (i32.const 0))
  (func $wait_on_a_fresh_queue
    (i32.atomic.store (i32.const 8)
      (global.wait $flag2 (waitqueue.new) (i32.const 0) (i64.const 10000000000))))
  (func (export "main") (result i32)
    (local $i i32)
    (drop (call $spawn (i32.const 0)))
    (call $wait_arrived (i32.const 1))
    (loop $garbage
      (drop (struct.new $node (local.get $i) (ref.null $node)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $garbage (i32.lt_u (local.get $i) (i32.const 40000000))))
    (local.set $i (i32.const 0))
    (loop $queues
      (drop (waitqueue.notify (waitqueue.new) (i32.const -1)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $queues (i32.lt_u (local.get $i) (i32.const 1000))))
    (call $wait_count (i32.const 1))
    (i32.atomic.load (i32.const 8)))
"#
    ))
    .replace(
        "(drop (i32.atomic.rmw.add (i32.const 8)\n      (global.wait $flag (global.get $q) (i32.const 0) (i64.const -1))))",
        "(call $wait_on_a_fresh_queue)",
    );
    assert!(wat.contains("(call $wait_on_a_fresh_queue)"));
    let program = Program::new(&options(2), wat.as_bytes()).unwrap();
    let (test, _log) = Test::new(OnTrap::Exit);
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    assert_eq!(out.results[0].unwrap_i32(), 2, "the wait timed out");
}

#[test]
fn exceptions_with_shared_state_share_the_instance() {
    // A module with exception tags used to get an instance per thread, which a
    // shared global rules out; with one GC heap for the run it shares the
    // instance. Each thread throws and catches 1,000 times and adds what it
    // caught to the shared global.
    let wat = module(
        r#"
  (tag $e (param i32))
  (global $total (shared mut i32) (i32.const 0))
  (func $throw_odd (param i32) (result i32)
    (if (i32.and (local.get 0) (i32.const 1)) (then (throw $e (local.get 0))))
    (i32.const 0))
  (func $count (local $i i32) (local $sum i32)
    (loop $l
      (block $caught (result i32)
        (try_table (catch $e $caught) (drop (call $throw_odd (local.get $i))))
        (i32.const 0))
      (local.set $sum (i32.add (local.get $sum)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $i) (i32.const 1000))))
    (drop (global.atomic.rmw.add seqcst $total (local.get $sum))))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (call $count)
    (call $finished))
  (func (export "main") (result i32)
    (drop (call $spawn (i32.const 0)))
    (drop (call $spawn (i32.const 0)))
    (drop (call $spawn (i32.const 0)))
    (call $count)
    (call $wait_count (i32.const 3))
    (global.atomic.get seqcst $total))
"#,
    );
    for workers in [1, 4] {
        let program = Program::new(&options(workers), wat.as_bytes()).unwrap();
        let (test, _log) = Test::new(OnTrap::Exit);
        let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
        assert!(matches!(out.end, End::Returned), "{:?}", out.end);
        // The odd numbers below 1,000 sum to 250,000, on each of four threads.
        assert_eq!(out.results[0].unwrap_i32(), 4 * 250_000);
    }
}

/// Arg 1: the thread traps on `unreachable` instead of finishing.
const TRAPPING: &str = r#"
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (if (local.get $arg) (then unreachable))
    (call $finished))
"#;

#[test]
fn a_trap_with_continue_ends_only_its_thread() {
    let wat = module(&format!(
        r#"{TRAPPING}
  (func (export "main") (result i32)
    (drop (call $spawn (i32.const 1)))
    (drop (call $spawn (i32.const 0)))
    (drop (call $spawn (i32.const 0)))
    (call $wait_count (i32.const 2))
    (i32.const 42))
"#
    ));
    let program = Program::new(&options(2), wat.as_bytes()).unwrap();
    let (test, log) = Test::new(OnTrap::Continue);
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    assert_eq!(out.results[0].unwrap_i32(), 42);
    assert_eq!(wait_for(&log.done, 3), ["0.1", "0.2", "0.3"]);
    let trapped = log.trapped.lock().unwrap().clone();
    assert_eq!(trapped.len(), 1);
    assert!(trapped[0].starts_with("0.1: "), "{trapped:?}");
    assert!(trapped[0].contains("unreachable"), "{trapped:?}");
}

#[test]
fn a_thread_spawned_just_before_main_returns_still_runs() {
    // With one worker, main returns before the spawned thread first runs, so
    // nothing but the spawn keeps the main store (with a shared instance) alive.
    let wat = module(&format!(
        r#"{TRAPPING}
  (func (export "main") (result i32)
    (drop (call $spawn (i32.const 0)))
    (i32.const 42))
"#
    ));
    for _ in 0..20 {
        let program = Program::new(&options(1), wat.as_bytes()).unwrap();
        let (test, log) = Test::new(OnTrap::Exit);
        let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
        assert!(matches!(out.end, End::Returned), "{:?}", out.end);
        assert_eq!(wait_for(&log.done, 1), ["0.1"]);
        let trapped = log.trapped.lock().unwrap().clone();
        assert!(trapped.is_empty(), "{trapped:?}");
        // It ran: `$finished` counted it.
        // SAFETY: every thread of the run has ended.
        assert_eq!(unsafe { *out.run.memory().data()[0].get() }, 1);
    }
}

#[test]
fn a_trap_with_exit_ends_the_run() {
    // Main waits for a count that never comes; the trap stops it.
    let wat = module(&format!(
        r#"{TRAPPING}
  (func (export "main")
    (drop (call $spawn (i32.const 0)))
    (drop (call $spawn (i32.const 1)))
    (call $wait_count (i32.const 100)))
"#
    ));
    let program = Program::new(&options(2), wat.as_bytes()).unwrap();
    let (test, log) = Test::new(OnTrap::Exit);
    let started = Instant::now();
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
    assert!(started.elapsed() < PROMPT);
    match &out.end {
        End::Trap(e) => assert!(format!("{e:?}").contains("unreachable"), "{e:?}"),
        other => panic!("expected a trap, got {other:?}"),
    }
    assert!(out.results.is_empty());
    assert_eq!(out.main.children, 2);
    assert_eq!(wait_for(&log.done, 2), ["0.1", "0.2"]);
    let trapped = log.trapped.lock().unwrap().clone();
    assert_eq!(trapped.len(), 1, "{trapped:?}");
}

#[test]
fn stop_ends_parked_and_spinning_threads() {
    stop_ends_parked_and_spinning_threads_with(options(2));
}

/// With epoch checks in the code, a stopped thread traps at its next check
/// instead of at a signal.
#[test]
fn stop_ends_spinning_threads_without_async_preemption() {
    stop_ends_parked_and_spinning_threads_with(Options { async_preemption: false, ..options(2) });
}

fn stop_ends_parked_and_spinning_threads_with(options: Options) {
    // Arg 1: the thread waits forever at address 64; arg 2: it spins. Each
    // first counts itself at address 0. Main stops the run once all have
    // started, then spins itself.
    const WAITERS: i32 = 4;
    const SPINNERS: i32 = 3;
    let wat = module(&format!(
        r#"
  (import "test" "stop" (func $stop))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (call $finished)
    (if (i32.eq (local.get $arg) (i32.const 1))
      (then (loop $w (drop (memory.atomic.wait32 (i32.const 64) (i32.const 0) (i64.const -1))) (br $w))))
    (loop $s (br $s)))
  (func (export "main") (local $i i32)
    (loop $l
      (drop (call $spawn (i32.const 1)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $i) (i32.const {WAITERS}))))
    (local.set $i (i32.const 0))
    (loop $l
      (drop (call $spawn (i32.const 2)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $i) (i32.const {SPINNERS}))))
    (call $wait_count (i32.const {total}))
    (call $stop)
    (loop $s (br $s)))
"#,
        total = WAITERS + SPINNERS
    ));
    let program = Program::new(&options, wat.as_bytes()).unwrap();
    let (test, log) = Test::new(OnTrap::Exit);
    let started = Instant::now();
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
    assert!(started.elapsed() < PROMPT, "run took {:?}", started.elapsed());
    assert!(matches!(out.end, End::Stopped), "{:?}", out.end);
    assert!(out.run.is_stopped());
    assert_eq!(out.main.children, (WAITERS + SPINNERS) as u32);
    // Every thread reports its end, the spinning ones too.
    assert_eq!(wait_for(&log.done, (WAITERS + SPINNERS) as usize).len(), (WAITERS + SPINNERS) as usize);
    assert!(log.trapped.lock().unwrap().is_empty());
    // And unwinds: every store is dropped, those of the threads (main too)
    // stopped while spinning in wasm.
    let deadline = Instant::now() + PROMPT;
    while out.run.live_stores() != 0 {
        assert!(Instant::now() < deadline, "{} stores still alive", out.run.live_stores());
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(out.run.wait_for_threads(Duration::ZERO), 0);
}

/// A module with GC types, exceptions and no threads: each store has a generational heap
/// of its own (docs/17), so a call aside makes a second one.
#[test]
fn each_store_collects_its_own_heap() {
    let wat = r#"(module
  (type $list (struct (field (mut (ref null $list))) (field i32)))
  (import "test" "aside" (func $aside (result i32)))
  (memory (export "memory") 1)
  (tag (param i32))
  ;; Keeps one list of 1000 among some 190 MiB of garbage, and adds it up.
  (func $churn (export "read") (result i32)
    (local $kept (ref null $list)) (local $i i32) (local $sum i32)
    (loop $more
      (local.set $kept
        (struct.new $list
          (if (result (ref null $list)) (i32.rem_u (local.get $i) (i32.const 6000))
            (then (local.get $kept))
            (else (struct.new $list (local.get $kept) (i32.const 1))))
          (i32.const 0)))
      (if (i32.rem_u (local.get $i) (i32.const 6000))
        (then (local.set $kept (struct.get $list 0 (ref.as_non_null (local.get $kept))))))
      (br_if $more (i32.lt_u (local.tee $i (i32.add (local.get $i) (i32.const 1))) (i32.const 6000000))))
    (loop $add
      (local.set $sum (i32.add (local.get $sum) (struct.get $list 1 (ref.as_non_null (local.get $kept)))))
      (br_if $add (i32.eqz (ref.is_null (local.tee $kept (struct.get $list 0 (ref.as_non_null (local.get $kept))))))))
    (local.get $sum))
  (func (export "main") (result i32)
    (i32.add (call $churn) (i32.add (call $aside) (call $churn)))))"#;
    for max_memory_size in [None, Some(50 << 20)] {
        let program = Program::new(&Options { max_memory_size, ..options(1) }, wat.as_bytes()).unwrap();
        let (test, _) = Test::new(OnTrap::Exit);
        let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
        assert!(matches!(out.end, End::Returned), "{:?}", out.end);
        assert_eq!(out.results[0].unwrap_i32(), 3000);
    }
}

/// A module that the host gives `externref`s keeps the heap that frees them.
#[test]
fn a_gc_module_takes_externrefs() {
    let wat = r#"(module
  (type $box (struct (field externref)))
  (import "test" "extern" (func $extern (result externref)))
  (memory (export "memory") 1)
  (tag (param i32))
  (func (export "main") (result i32)
    (i32.eqz (ref.is_null (struct.get $box 0 (struct.new $box (call $extern)))))))"#;
    let program = Program::new(&options(1), wat.as_bytes()).unwrap();
    let (test, _) = Test::new(OnTrap::Exit);
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    assert_eq!(out.results[0].unwrap_i32(), 1);
}

#[test]
fn call_aside_reads_memory_written_by_main() {
    let wat = module(
        r#"
  (import "test" "aside" (func $aside (result i32)))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32))
  (func (export "read") (result i32) (i32.load (i32.const 128)))
  (func (export "main") (result i32)
    (i32.store (i32.const 128) (i32.const 1234))
    (call $aside))
"#,
    );
    let program = Program::new(&options(1), wat.as_bytes()).unwrap();
    let (test, log) = Test::new(OnTrap::Exit);
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    assert_eq!(out.results[0].unwrap_i32(), 1234);
    // From outside any host call, with the handle `started` was given.
    let handle = log.started.lock().unwrap().expect("started was called");
    let aside = handle.call_aside(Thread { name: "ready".into(), children: 0 }, "read", &[]);
    assert_eq!(aside.result.unwrap()[0].unwrap_i32(), 1234);
    assert_eq!(aside.thread.name, "ready");
    // A missing export is the call's error.
    assert!(handle.call_aside(Thread::main(), "nope", &[]).result.is_err());
    // A stopped run takes no more calls.
    out.run.stop();
    let aside = handle.call_aside(Thread::main(), "read", &[]);
    assert!(aside.result.unwrap_err().is::<greent_wasmtime::Stopped>());
}

#[test]
fn blocking_parks_only_the_green_thread() {
    five_sleeps_overlap("sleep", 1);
}

/// Calls that turn out to be long leave a worker for the other threads.
#[test]
fn blocking_briefly_leaves_a_worker() {
    for workers in [1, 2, 4] {
        five_sleeps_overlap("sleep_briefly", workers);
    }
}

fn five_sleeps_overlap(sleep: &str, workers: usize) {
    const SLEEPERS: i32 = 4;
    let wat = module(&format!(
        r#"
  (import "test" "{sleep}" (func $sleep))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (call $sleep)
    (call $finished))
  (func (export "main") (local $i i32)
    (loop $l
      (drop (call $spawn (i32.const 0)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $i) (i32.const {SLEEPERS}))))
    (call $sleep)
    (call $wait_count (i32.const {SLEEPERS})))
"#
    ));
    let program = Program::new(&options(workers), wat.as_bytes()).unwrap();
    let (test, _log) = Test::new(OnTrap::Exit);
    let started = Instant::now();
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
    let elapsed = started.elapsed();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    // In sequence on one worker they would take 5 x SLEEP.
    assert!(elapsed >= SLEEP && elapsed < SLEEP * 2, "took {elapsed:?}");
}

#[test]
fn wait_ready_parks_only_the_green_thread() {
    // Five reads that each wait SLEEP for their data, on one worker.
    const READERS: i32 = 4;
    let wat = module(&format!(
        r#"
  (import "test" "read_ready" (func $read_ready (result i32)))
  (import "test" "ready_times_out" (func $ready_times_out (result i32)))
  (func $read
    (if (i32.ne (call $read_ready) (i32.const 7)) (then unreachable)))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (call $read)
    (call $finished))
  (func (export "main") (result i32) (local $i i32)
    (loop $l
      (drop (call $spawn (i32.const 0)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $i) (i32.const {READERS}))))
    (call $read)
    (call $wait_count (i32.const {READERS}))
    (call $ready_times_out))
"#
    ));
    let program = Program::new(&options(1), wat.as_bytes()).unwrap();
    let (test, _log) = Test::new(OnTrap::Exit);
    let started = Instant::now();
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
    let elapsed = started.elapsed();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    assert_eq!(out.results[0].unwrap_i32(), 0, "wait_ready reported a silent socket ready");
    // In sequence the reads would take 5 x SLEEP; the rest is the 50 ms wait
    // and slow runners.
    assert!(elapsed >= SLEEP && elapsed < SLEEP * 3, "took {elapsed:?}");
}

#[test]
fn entries_take_arguments_and_return_results() {
    let wat = module(
        r#"
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32))
  (func (export "add") (param i32 i64) (result i64 i32)
    (i64.add (i64.extend_i32_s (local.get 0)) (local.get 1))
    (i32.const 9))
"#,
    );
    let program = Program::new(&options(1), wat.as_bytes()).unwrap();
    let (test, _log) = Test::new(OnTrap::Exit);
    let out = run(&program, test.clone(), Thread::main(), WasiCtxBuilder::new(), "add", &[Val::I32(2), Val::I64(40)]).unwrap();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    assert_eq!(out.results.len(), 2);
    assert_eq!(out.results[0].unwrap_i64(), 42);
    assert_eq!(out.results[1].unwrap_i32(), 9);
    // A program runs more than once.
    let out = run(&program, test.clone(), Thread::main(), WasiCtxBuilder::new(), "add", &[Val::I32(-1), Val::I64(1)]).unwrap();
    assert_eq!(out.results[0].unwrap_i64(), 0);
    assert!(run(&program, test, Thread::main(), WasiCtxBuilder::new(), "missing", &[]).is_err());
}

#[test]
fn precompiled_programs_run_without_compiling() {
    let wat = module(
        r#"
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32))
  (func (export "add") (param i32 i64) (result i64 i32)
    (i64.add (i64.extend_i32_s (local.get 0)) (local.get 1))
    (i32.const 9))
"#,
    );
    let bytes = Program::precompile(&options(1), wat.as_bytes()).unwrap();
    // SAFETY: just made by `precompile` with the same options.
    let program = unsafe { Program::from_precompiled(&options(1), &bytes) }.unwrap();
    assert_eq!(program.rewritten_atomics(), Program::new(&options(1), wat.as_bytes()).unwrap().rewritten_atomics());
    let (test, _log) = Test::new(OnTrap::Exit);
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "add", &[Val::I32(2), Val::I64(40)]).unwrap();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    assert_eq!(out.results[0].unwrap_i64(), 42);
    // Not greent's format, and a truncated one.
    assert!(unsafe { Program::from_precompiled(&options(1), b"\0asm") }.is_err());
    assert!(unsafe { Program::from_precompiled(&options(1), &bytes[..24]) }.is_err());
}

/// `Options::hoist_large_constants` reaches Cranelift: other code on arm64
/// (the same elsewhere), and the same results. In the outer loop, as constants
/// of a small innermost loop are made in front of it anyway.
#[test]
fn hoist_large_constants_changes_only_the_code() {
    let wat = module(
        r#"
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32))
  (func (export "mix") (param $n i32) (param $x i64) (result i64) (local $i i32)
    (loop $l
      (local.set $x (i64.xor
        (i64.mul (local.get $x) (i64.const 0x123456789abcdef1))
        (i64.shr_u (local.get $x) (i64.const 7))))
      (local.set $i (local.get $n))
      (loop $inner
        (local.set $x (i64.add (local.get $x) (i64.extend_i32_u (local.get $i))))
        (br_if $inner (local.tee $i (i32.shr_u (local.get $i) (i32.const 1)))))
      (br_if $l (local.tee $n (i32.sub (local.get $n) (i32.const 1)))))
    (local.get $x))
"#,
    );
    let hoist = Options { hoist_large_constants: true, ..options(1) };
    let mix = |options: &Options| {
        let bytes = Program::precompile(options, wat.as_bytes()).unwrap();
        // SAFETY: just made by `precompile` with the same options.
        let program = unsafe { Program::from_precompiled(options, &bytes) }.unwrap();
        let (test, _log) = Test::new(OnTrap::Exit);
        let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "mix", &[Val::I32(100), Val::I64(3)]).unwrap();
        assert!(matches!(out.end, End::Returned), "{:?}", out.end);
        (out.results[0].unwrap_i64(), program.module().text().to_vec())
    };
    let (x, code) = mix(&options(1));
    let (y, hoisted) = mix(&hoist);
    assert_eq!(x, y);
    assert_eq!(code != hoisted, cfg!(target_arch = "aarch64"));
}

/// `Options::cpu` reaches Cranelift: another order of the instructions on arm64
/// (the same code elsewhere), the same results, and code for any of the CPUs
/// loads on this one. Precompiled code is for no particular CPU.
#[test]
fn cpu_changes_only_the_order() {
    use greent_wasmtime::cpu::Cpu;
    // Two rounds of SipHash, without a loop.
    let round = r#"
      (local.set $a (i64.add (local.get $a) (local.get $b)))
      (local.set $b (i64.xor (i64.rotl (local.get $b) (i64.const 13)) (local.get $a)))
      (local.set $a (i64.rotl (local.get $a) (i64.const 32)))
      (local.set $c (i64.add (local.get $c) (local.get $d)))
      (local.set $d (i64.xor (i64.rotl (local.get $d) (i64.const 16)) (local.get $c)))
      (local.set $a (i64.add (local.get $a) (local.get $d)))
      (local.set $d (i64.xor (i64.rotl (local.get $d) (i64.const 21)) (local.get $a)))
      (local.set $c (i64.add (local.get $c) (local.get $b)))
      (local.set $b (i64.xor (i64.rotl (local.get $b) (i64.const 17)) (local.get $c)))
      (local.set $c (i64.rotl (local.get $c) (i64.const 32)))"#;
    let wat = module(&format!(
        r#"
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32))
  (func (export "sip") (param $a i64) (param $b i64) (param $c i64) (param $d i64) (result i64)
    {round}{round}
    (i64.xor (i64.xor (local.get $a) (local.get $b)) (i64.xor (local.get $c) (local.get $d))))
"#
    ));
    let sip = |cpu: Cpu| {
        let bytes = Program::precompile(&Options { cpu, ..options(1) }, wat.as_bytes()).unwrap();
        // SAFETY: just made by `precompile`; only the order of instructions differs.
        let program = unsafe { Program::from_precompiled(&options(1), &bytes) }.unwrap();
        let (test, _log) = Test::new(OnTrap::Exit);
        let args = [1, 2, 3, 4].map(Val::I64);
        let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "sip", &args).unwrap();
        assert!(matches!(out.end, End::Returned), "{:?}", out.end);
        assert_eq!(out.results[0].unwrap_i64(), 7334636452840292576);
        program.module().text().to_vec()
    };
    let generic = sip(Cpu::Generic);
    assert!(sip(Cpu::Host) == generic);
    assert_eq!(sip(Cpu::NeoverseN2) != generic, cfg!(target_arch = "aarch64"));
    // V3's order differs in loops only.
    assert!(sip(Cpu::NeoverseV3) == generic);
}

/// Threads waiting in `block_on` while their stacks are compacted: the
/// wait's bookkeeping (a waker list node of the stop notification) must not
/// live on the fiber stack, whose pages go back to the OS while it waits.
#[test]
fn block_on_survives_stack_compaction() {
    const NAPPERS: i32 = 8;
    let wat = module(&format!(
        r#"
  (import "test" "nap" (func $nap))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (call $nap)
    (call $finished))
  (func (export "main") (local $i i32)
    (loop $l
      (drop (call $spawn (i32.const 0)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $i) (i32.const {NAPPERS}))))
    (call $nap)
    (call $wait_count (i32.const {NAPPERS})))
"#
    ));
    for _ in 0..3 {
        let options = Options { compact: Some(Duration::from_millis(5)), ..options(2) };
        let program = Program::new(&options, wat.as_bytes()).unwrap();
        let (test, _log) = Test::new(OnTrap::Exit);
        let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
        assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    }
}

/// A trapped thread's `start_arg` and exported globals reach
/// `thread_trapped`; the main thread's and an aside call's come back too.
#[test]
fn traps_report_start_arg_and_exported_globals() {
    let wat = module(
        r#"
  (global $site (export "site") (mut i32) (i32.const 0))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (global.set $site (i32.add (local.get $arg) (i32.const 100)))
    (if (i32.eq (local.get $arg) (i32.const 7)) (then unreachable))
    (call $finished))
  (func (export "main")
    (drop (call $spawn (i32.const 5)))
    (drop (call $spawn (i32.const 7)))
    (call $wait_count (i32.const 1)))
  (func (export "fail_main")
    (global.set $site (i32.const 42))
    unreachable)
"#,
    );
    // An instance per thread, as with Ayu's modules (which use exceptions):
    // a shared instance keeps a thread's globals in its store context, where
    // they are not exported (`Trapped::globals` is empty then).
    let mut options = options(2);
    options.tuning.shared_instance = false;
    let program = Program::new(&options, wat.as_bytes()).unwrap();
    let (test, log) = Test::new(OnTrap::Continue);
    let out = run(&program, test.clone(), Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    assert_eq!(sorted_i32(&log.start_args), vec![5, 7]);
    let deadline = Instant::now() + PROMPT;
    while log.trap_sites.lock().unwrap().is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(*log.trap_sites.lock().unwrap(), vec![(7, Some(107))]);

    // An aside call's trap (on the run above, which returned and so takes calls).
    let aside = out.run.call_aside(Thread::main(), "fail_main", &[]);
    assert!(aside.result.is_err());
    assert!(aside.trap_globals.iter().any(|(n, v)| n == "site" && v.unwrap_i32() == 42));

    // The main thread's trap.
    let out = run(&program, test.clone(), Thread::main(), WasiCtxBuilder::new(), "fail_main", &[]).unwrap();
    assert!(matches!(out.end, End::Trap(_)), "{:?}", out.end);
    assert!(out.trap_globals.iter().any(|(n, v)| n == "site" && v.unwrap_i32() == 42), "{:?}", out.trap_globals.len());
}

fn sorted_i32(v: &Mutex<Vec<i32>>) -> Vec<i32> {
    let mut v = v.lock().unwrap().clone();
    v.sort();
    v
}

/// `RunHandle::notify` wakes a guest waiter; `memory` is the run's memory;
/// `wait_for_threads` sees spawned threads end; the `configure` hook runs.
#[test]
fn run_handle_notify_memory_and_config_hook() {
    let wat = module(
        r#"
  (import "test" "poke" (func $poke))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    ;; Waits at address 8 until the host's notify (the value stays 0).
    (drop (memory.atomic.wait32 (i32.const 8) (i32.const 0) (i64.const -1)))
    (i32.atomic.store (i32.const 12) (i32.const 1))
    (call $finished))
  (func (export "main")
    (drop (call $spawn (i32.const 0)))
    (call $poke)
    (call $wait_count (i32.const 1)))
"#,
    );
    let hooked = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let h = hooked.clone();
    let configure = Some(ConfigHook(Arc::new(move |c: &mut greent_wasmtime::wasmtime::Config| {
        c.wasm_backtrace_max_frames(std::num::NonZeroUsize::new(100_000));
        h.store(true, std::sync::atomic::Ordering::SeqCst);
    })));
    let options = Options { configure, ..options(2) };
    let program = Program::new(&options, wat.as_bytes()).unwrap();
    assert!(hooked.load(std::sync::atomic::Ordering::SeqCst));
    let (test, log) = Test::new(OnTrap::Exit);
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    assert_eq!(out.run.wait_for_threads(PROMPT), 0);
    let memory = out.run.memory();
    // SAFETY: plain reads of the guest's memory after its threads ended.
    let flag = unsafe { *memory.data()[12].get() };
    assert_eq!(flag, 1);
    assert_eq!(wait_for(&log.done, 1), vec!["0.1".to_string()]);
}

/// `wake_all` from the host wakes a guest waiting in `memory.atomic.wait`
/// (its loop re-checks a flag the host set first); from the guest, it gives
/// threads that are not waiting a permit, so their next wait returns at once.
#[test]
fn wake_all_wakes_waiters_and_leaves_a_permit() {
    let wat = module(
        r#"
  (import "greent" "wake_all" (func $wake_all (result i32)))
  (import "test" "flag_and_wake" (func $flag_and_wake))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    ;; Waits at 8 (always 0, no timeout) until the flag at 16 is set.
    (loop $l
      (if (i32.eqz (i32.atomic.load (i32.const 16)))
        (then
          (drop (memory.atomic.wait32 (i32.const 8) (i32.const 0) (i64.const -1)))
          (br $l))))
    (call $finished))
  (func (export "main")
    (drop (call $spawn (i32.const 0)))
    (call $flag_and_wake)
    (call $wait_count (i32.const 1)))
  (func (export "permit") (result i32)
    (drop (call $wake_all))
    ;; Returns 0 at once (the permit), not after the 1 s timeout (2).
    (memory.atomic.wait32 (i32.const 8) (i32.const 0) (i64.const 1000000000)))
"#,
    );
    let program = Program::new(&options(2), wat.as_bytes()).unwrap();
    let (test, _log) = Test::new(OnTrap::Exit);
    let started = Instant::now();
    let out = run(&program, test.clone(), Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    assert!(started.elapsed() < PROMPT, "the waiter was not woken");
    let started = Instant::now();
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "permit", &[]).unwrap();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    assert_eq!(out.results[0].unwrap_i32(), 0);
    assert!(started.elapsed() < Duration::from_millis(500), "the wait did not return at once");
}

/// Sets `mode` to 5 by a `GlobalIndex` looked up once, falling back to the
/// name when the index is refused.
#[derive(Default)]
struct Indexed {
    index: Mutex<Option<GlobalIndex>>,
    refused: std::sync::atomic::AtomicUsize,
}

impl Embedder for Indexed {
    type Thread = ();

    fn link(&self, _linker: &mut Linker<Host>) -> greent_wasmtime::wasmtime::Result<()> {
        Ok(())
    }

    fn spawn(&self, _parent: &mut (), _tid: i32, _start_arg: i32) -> Option<()> {
        Some(())
    }

    fn instantiated(&self, _thread: &mut (), globals: &mut InstanceGlobals<'_>) -> greent_wasmtime::wasmtime::Result<()> {
        let index = *self.index.lock().unwrap().get_or_insert_with(|| globals.index("mode").unwrap());
        if globals.get_at(index).is_some() {
            return globals.set_at(index, Val::I32(5));
        }
        assert!(globals.set_at(index, Val::I32(5)).is_err());
        self.refused.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        globals.set("mode", Val::I32(5))
    }
}

/// A `GlobalIndex` holds for every instance and run of a program, and is
/// refused by a module with other exported globals.
#[test]
fn global_index_holds_across_runs() {
    let body = |extra: &str| {
        module(&format!(
            r#"
  {extra}
  (global $mode (export "mode") (mut i32) (i32.const 0))
  (global $seed (export "seed") (mut i32) (i32.const 0))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (i32.store (i32.const 32) (global.get $mode))
    (call $finished))
  (func (export "main") (result i32)
    (drop (call $spawn (i32.const 0)))
    (call $wait_count (i32.const 1))
    (i32.add (i32.mul (global.get $mode) (i32.const 10)) (i32.load (i32.const 32))))
"#
        ))
    };
    let mut options = options(2);
    options.tuning.shared_instance = false;
    let embedder = Arc::new(Indexed::default());
    let program = Program::new(&options, body("").as_bytes()).unwrap();
    for _ in 0..2 {
        let out = run(&program, embedder.clone(), (), WasiCtxBuilder::new(), "main", &[]).unwrap();
        assert!(matches!(out.end, End::Returned), "{:?}", out.end);
        assert_eq!(out.results[0].unwrap_i32(), 55);
    }
    assert_eq!(embedder.refused.load(std::sync::atomic::Ordering::Relaxed), 0);
    // `mode` is at another place among this module's exported globals.
    let other = Program::new(&options, body(r#"(global (export "a") i32 (i32.const 0))"#).as_bytes()).unwrap();
    let out = run(&other, embedder.clone(), (), WasiCtxBuilder::new(), "main", &[]).unwrap();
    assert_eq!(out.results[0].unwrap_i32(), 55);
    assert_eq!(embedder.refused.load(std::sync::atomic::Ordering::Relaxed), 2);
}

/// `Embedder::instantiated` sets an exported global before each instance
/// runs: the main thread's, a spawned thread's own instance, an aside call's.
#[test]
fn instantiated_sets_globals_before_start() {
    let wat = module(
        r#"
  (global $mode (export "mode") (mut i32) (i32.const 0))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (i32.store (i32.const 32) (global.get $mode))
    (call $finished))
  (func (export "main") (result i32)
    (drop (call $spawn (i32.const 0)))
    (call $wait_count (i32.const 1))
    ;; This thread's mode, times 10, plus the spawned thread's.
    (i32.add (i32.mul (global.get $mode) (i32.const 10)) (i32.load (i32.const 32))))
  (func (export "get_mode") (result i32) (global.get $mode))
"#,
    );
    let mut options = options(2);
    options.tuning.shared_instance = false;
    let program = Program::new(&options, wat.as_bytes()).unwrap();
    let (test, _log) = Test::new(OnTrap::Exit);
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    assert_eq!(out.results[0].unwrap_i32(), 55);
    let aside = out.run.call_aside(Thread::main(), "get_mode", &[]);
    assert_eq!(aside.result.unwrap()[0].unwrap_i32(), 5);
}

/// `precompile_for` compiles for another target: this machine refuses that
/// code, and runs code precompiled for its own triple.
#[test]
fn precompile_for_another_target() {
    let wat = module(
        r#"
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32))
  (func (export "seven") (result i32) (i32.const 7))
"#,
    );
    let (other, host) = if cfg!(target_arch = "aarch64") {
        ("x86_64-unknown-linux-gnu", if cfg!(target_os = "macos") { "aarch64-apple-darwin" } else { "aarch64-unknown-linux-gnu" })
    } else {
        ("aarch64-unknown-linux-gnu", if cfg!(target_os = "macos") { "x86_64-apple-darwin" } else { "x86_64-unknown-linux-gnu" })
    };
    // Another architecture needs the `cross` feature (all of Cranelift's backends).
    let foreign = Program::precompile_for(&options(1), wat.as_bytes(), other);
    if cfg!(feature = "cross") {
        // SAFETY: made by `precompile_for`; it must be refused, not run.
        assert!(unsafe { Program::from_precompiled(&options(1), &foreign.unwrap()) }.is_err());
    } else {
        assert!(foreign.is_err());
    }
    let native = Program::precompile_for(&options(1), wat.as_bytes(), host).unwrap();
    // SAFETY: made by `precompile_for` for this machine with the same options.
    let program = unsafe { Program::from_precompiled(&options(1), &native) }.unwrap();
    let (test, _log) = Test::new(OnTrap::Exit);
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "seven", &[]).unwrap();
    assert_eq!(out.results[0].unwrap_i32(), 7);
}

/// greent replaces `throw` with a call to a function that throws (Cranelift
/// saves every callee-saved register in a function containing `throw`): a
/// throw in the same function as its `try_table` is still caught with its
/// payload, and an uncaught one still ends the call with an error.
#[test]
fn throws_are_caught_through_the_helper() {
    let wat = module(
        r#"
  (tag $e (param i32 i64))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32))
  (func (export "caught") (param $x i32) (result i64) (local $y i64)
    (block $h (result i32 i64)
      (try_table (catch $e $h)
        (throw $e (local.get $x) (i64.extend_i32_u (i32.mul (local.get $x) (i32.const 3)))))
      unreachable)
    ;; The i32 payload in the high half, the i64 in the low.
    (local.set $y)
    (local.set $x)
    (i64.or (i64.shl (i64.extend_i32_u (local.get $x)) (i64.const 32)) (local.get $y)))
  (func (export "uncaught")
    (throw $e (i32.const 1) (i64.const 2)))
"#,
    );
    let program = Program::new(&options(1), wat.as_bytes()).unwrap();
    let (test, _log) = Test::new(OnTrap::Exit);
    let out = run(&program, test.clone(), Thread::main(), WasiCtxBuilder::new(), "caught", &[Val::I32(7)]).unwrap();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    assert_eq!(out.results[0].unwrap_i64(), (7i64 << 32) | 21);
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "uncaught", &[]).unwrap();
    assert!(matches!(out.end, End::Trap(_)), "{:?}", out.end);
}

/// `memory.atomic.wait32/64` and `notify`, which greent rewrites into host
/// calls, behave as the threads proposal specifies: results 0 (woken),
/// 1 (not equal), 2 (timed out); notify returns how many it woke, at most
/// `count`; the memarg offset counts; misaligned or out-of-bounds addresses trap.
#[test]
fn atomic_wait_and_notify_follow_the_spec() {
    let wat = module(
        r#"
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    ;; Waits at 64 (value 0) until notified; records the result at 68.
    (i32.store (i32.const 68) (memory.atomic.wait32 (i32.const 64) (i32.const 0) (i64.const -1)))
    (call $finished))
  (func (export "not_equal32") (result i32)
    (i32.store (i32.const 16) (i32.const 5))
    (memory.atomic.wait32 (i32.const 16) (i32.const 4) (i64.const -1)))
  (func (export "not_equal64") (result i32)
    (i64.store (i32.const 24) (i64.const 5))
    (memory.atomic.wait64 (i32.const 24) (i64.const 4) (i64.const -1)))
  (func (export "timeout0") (result i32)
    (memory.atomic.wait32 (i32.const 16) (i32.load (i32.const 16)) (i64.const 0)))
  (func (export "timeout1ms") (result i32)
    (memory.atomic.wait64 (i32.const 24) (i64.load (i32.const 24)) (i64.const 1000000)))
  (func (export "offset") (result i32)
    ;; The address is 8 + offset 8 = 16, which holds 5: not equal.
    (i32.store (i32.const 16) (i32.const 5))
    (memory.atomic.wait32 offset=8 (i32.const 8) (i32.const 4) (i64.const -1)))
  (func (export "notify_none") (result i32)
    (memory.atomic.notify (i32.const 32) (i32.const 10)))
  (func (export "wake_one") (result i32) (local $woken i32)
    (drop (call $spawn (i32.const 0)))
    ;; Retried until the thread waits; then it is woken once.
    (loop $l
      (local.set $woken (memory.atomic.notify (i32.const 64) (i32.const 1)))
      (br_if $l (i32.eqz (local.get $woken))))
    (call $wait_count (i32.const 1))
    ;; Woken once (1), and the waiter's wait returned 0: 10 + 0.
    (i32.add (i32.mul (local.get $woken) (i32.const 10)) (i32.load (i32.const 68))))
  (func (export "notify_zero_count") (result i32)
    (memory.atomic.notify (i32.const 64) (i32.const 0)))
  (func (export "misaligned_wait") (result i32)
    (memory.atomic.wait32 (i32.const 2) (i32.const 0) (i64.const 0)))
  (func (export "misaligned_notify") (result i32)
    (memory.atomic.notify (i32.const 2) (i32.const 1)))
  (func (export "out_of_bounds_wait") (result i32)
    (memory.atomic.wait32 (i32.const 65536) (i32.const 0) (i64.const 0)))
  (func (export "out_of_bounds_notify") (result i32)
    (memory.atomic.notify (i32.const 65536) (i32.const 1)))
"#,
    );
    let program = Program::new(&options(2), wat.as_bytes()).unwrap();
    let (test, _log) = Test::new(OnTrap::Exit);
    let call = |entry: &str| {
        let out = run(&program, test.clone(), Thread::main(), WasiCtxBuilder::new(), entry, &[]).unwrap();
        match out.end {
            End::Returned => Ok(out.results[0].unwrap_i32()),
            End::Trap(e) => Err(format!("{e:?}")),
            other => panic!("{entry}: {other:?}"),
        }
    };
    assert_eq!(call("not_equal32"), Ok(1));
    assert_eq!(call("not_equal64"), Ok(1));
    assert_eq!(call("timeout0"), Ok(2));
    assert_eq!(call("timeout1ms"), Ok(2));
    assert_eq!(call("offset"), Ok(1));
    assert_eq!(call("notify_none"), Ok(0));
    assert_eq!(call("notify_zero_count"), Ok(0));
    assert_eq!(call("wake_one"), Ok(10));
    for entry in ["misaligned_wait", "misaligned_notify", "out_of_bounds_wait", "out_of_bounds_notify"] {
        assert!(call(entry).is_err(), "{entry} did not trap");
    }
}

/// A memory of 1 page that may grow to 16, `main` growing it by 1, 1 and 0
/// pages; a spawned thread grows it by 1 first and stores the result at 4.
fn growing() -> String {
    format!(
        r#"(module
  (import "env" "memory" (memory 1 16 shared))
  (import "wasi" "thread-spawn" (func $spawn (param i32) (result i32)))
  {COMMON}
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (i32.atomic.store (i32.const 4) (memory.grow (i32.const 1)))
    (call $finished))
  (func (export "main") (result i32 i32 i32 i32)
    (drop (call $spawn (i32.const 0)))
    (call $wait_count (i32.const 1))
    (i32.atomic.load (i32.const 4))
    (memory.grow (i32.const 1))
    (memory.grow (i32.const 1))
    (memory.grow (i32.const 0))))"#
    )
}

#[test]
fn max_memory_size_limits_every_threads_growth() {
    let results = |max_memory_size| {
        let options = Options { max_memory_size, ..options(2) };
        let program = Program::new(&options, growing().as_bytes()).unwrap();
        let (test, _log) = Test::new(OnTrap::Exit);
        let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
        assert!(matches!(out.end, End::Returned), "{:?}", out.end);
        out.results.iter().map(Val::unwrap_i32).collect::<Vec<_>>()
    };
    // The thread's page counts for main too: the memory is shared.
    assert_eq!(results(None), [1, 2, 3, 4]);
    assert_eq!(results(Some(3 * 64 * 1024)), [1, 2, -1, 3]);
    assert_eq!(results(Some(64 * 1024)), [-1, -1, -1, 1]);
}

#[test]
fn a_memory_starting_above_max_memory_size_does_not_run() {
    let options = Options { max_memory_size: Some(1024), ..options(1) };
    let program = Program::new(&options, growing().as_bytes()).unwrap();
    let (test, _log) = Test::new(OnTrap::Exit);
    let error = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).err().expect("an error");
    assert!(format!("{error:?}").contains("more than the limit of 1024"), "{error:?}");
}

/// Two runs of one `Program` at once, each with its own memory: compacting a
/// waiting thread of the second run returns pages of the second run's memory,
/// never of the first's. The thread's stack bounds are laid out the way
/// wasi-libc's `pthread_create` leaves them (`guest_stack::find`).
#[test]
fn guest_stack_release_stays_in_its_own_run() {
    // Each run writes a marker at 0x20000, waits, and returns what is there
    // then. Run 1 writes it from a thread whose stack is [0x10000, 0x80000)
    // with its stack pointer at 0x70000, which waits while it is compacted.
    let wat = r#"(module
  (import "env" "memory" (memory 16 16 shared))
  (import "wasi" "thread-spawn" (func $spawn (param i32) (result i32)))
  (global $__stack_pointer (mut i32) (i32.const 0x8000))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (i32.store (i32.const 0x20000) (i32.const 0x12345678))
    (global.set $__stack_pointer (i32.const 0x70000))
    (drop (memory.atomic.wait32 (i32.const 8) (i32.const 0) (i64.const 300000000)))
    ;; Below its stack pointer: zero once released.
    (i32.store (i32.const 16) (i32.load (i32.const 0x20000)))
    (drop (i32.atomic.rmw.add (i32.const 0) (i32.const 1)))
    (drop (memory.atomic.notify (i32.const 0) (i32.const 1))))
  (func (export "main") (param $run i32) (result i32)
    (if (i32.eqz (local.get $run))
      (then
        (i32.store (i32.const 0x20000) (i32.const 0x12345678))
        (drop (memory.atomic.wait32 (i32.const 8) (i32.const 0) (i64.const 600000000)))
        (return (i32.load (i32.const 0x20000)))))
    ;; start_args at 0x7fff0: stack top, TLS block.
    (i32.store (i32.const 0x7fff0) (i32.const 0x7ffe0))
    (i32.store (i32.const 0x7fff4) (i32.const 0x90000))
    ;; struct pthread at the TLS block: self, ..., map_base, map_size, stack, stack_size.
    (i32.store (i32.const 0x90000) (i32.const 0x90000))
    (i32.store (i32.const 0x90008) (i32.const 0x10000))
    (i32.store (i32.const 0x9000c) (i32.const 0x70000))
    (i32.store (i32.const 0x90010) (i32.const 0x7ffe0))
    (i32.store (i32.const 0x90014) (i32.const 0x6fff0))
    (drop (call $spawn (i32.const 0x7fff0)))
    (loop $l
      (if (i32.eqz (i32.atomic.load (i32.const 0)))
        (then
          (drop (memory.atomic.wait32 (i32.const 0) (i32.const 0) (i64.const -1)))
          (br $l))))
    (i32.load (i32.const 16))))"#;
    let options = Options { compact: Some(Duration::from_millis(2)), ..options(2) };
    let program = Arc::new(Program::new(&options, wat.as_bytes()).unwrap());
    let first = {
        let program = program.clone();
        std::thread::spawn(move || {
            let (test, _log) = Test::new(OnTrap::Exit);
            let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[Val::I32(0)]).unwrap();
            out.results[0].unwrap_i32()
        })
    };
    std::thread::sleep(Duration::from_millis(100));
    let (test, _log) = Test::new(OnTrap::Exit);
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[Val::I32(1)]).unwrap();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    assert_eq!(first.join().unwrap(), 0x12345678, "the first run's memory was released");
    assert_eq!(out.results[0].unwrap_i32(), 0, "the second run's thread stack was not released");
}

/// docs/17 (shared-everything-threads): a `shared` mutable global is one value
/// for every thread, and `global.atomic.rmw.add` from several threads loses no
/// increment. An unshared mutable global stays each thread's own.
#[test]
fn a_shared_global_is_one_value_for_every_thread() {
    let wat = module(
        r#"
  (global $count (shared mut i32) (i32.const 0))
  (global $mine (mut i32) (i32.const 0))
  (func $add (local $i i32)
    (loop $l
      (drop (global.atomic.rmw.add seqcst $count (i32.const 1)))
      (global.set $mine (i32.add (global.get $mine) (i32.const 1)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $i) (i32.const 10000)))))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (call $add)
    (i32.atomic.store (i32.add (i32.const 32) (i32.shl (local.get $arg) (i32.const 2))) (global.get $mine))
    (call $finished))
  (func (export "main") (result i32) (local $t i32)
    (loop $l
      (drop (call $spawn (local.get $t)))
      (local.set $t (i32.add (local.get $t) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $t) (i32.const 8))))
    (call $wait_count (i32.const 8))
    (global.atomic.get seqcst $count))
"#,
    );
    let program = Program::new(&options(4), wat.as_bytes()).unwrap();
    let (test, _log) = Test::new(OnTrap::Exit);
    let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
    assert!(matches!(out.end, End::Returned), "{:?}", out.end);
    assert_eq!(out.results[0].unwrap_i32(), 80000);
    let memory = out.run.memory();
    for t in 0..8 {
        // SAFETY: plain reads of the guest's memory after its threads ended.
        let mine = i32::from_le_bytes(std::array::from_fn(|i| unsafe { *memory.data()[32 + 4 * t + i].get() }));
        assert_eq!(mine, 10000, "thread {t}");
    }
}

/// A thread that runs on the fiber of one that finished (`park_threads`)
/// starts with the module's initial values in its per-thread globals, with a
/// shared instance and with an instance of its own.
#[test]
fn a_thread_on_a_parked_fiber_starts_with_fresh_globals() {
    let wat = module(
        r#"
  (global $mine (mut i32) (i32.const 5))
  (global $wide (mut i64) (i64.const 7))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32)
    (global.set $mine (i32.add (global.get $mine) (i32.const 1)))
    (global.set $wide (i64.add (global.get $wide) (i64.const 1)))
    (i32.atomic.store (i32.add (i32.const 32) (i32.shl (local.get $arg) (i32.const 3))) (global.get $mine))
    (i32.atomic.store (i32.add (i32.const 36) (i32.shl (local.get $arg) (i32.const 3))) (i32.wrap_i64 (global.get $wide)))
    (call $finished))
  (func (export "main") (local $t i32)
    (loop $l
      (drop (call $spawn (local.get $t)))
      (local.set $t (i32.add (local.get $t) (i32.const 1)))
      (call $wait_count (local.get $t))
      (br_if $l (i32.lt_u (local.get $t) (i32.const 4)))))
"#,
    );
    for shared in [true, false] {
        // One worker: each thread ends before the next spawn, which takes its fiber.
        let mut options = options(1);
        options.tuning.shared_instance = shared;
        let program = Program::new(&options, wat.as_bytes()).unwrap();
        let (test, _log) = Test::new(OnTrap::Exit);
        let out = run(&program, test, Thread::main(), WasiCtxBuilder::new(), "main", &[]).unwrap();
        assert!(matches!(out.end, End::Returned), "{:?}", out.end);
        let memory = out.run.memory();
        for t in 0..4 {
            // SAFETY: plain reads of the guest's memory after its threads ended.
            let at = |o: usize| i32::from_le_bytes(std::array::from_fn(|i| unsafe { *memory.data()[o + 8 * t + i].get() }));
            assert_eq!((at(32), at(36)), (6, 8), "thread {t}, shared instance {shared}");
        }
    }
}

/// A module that defines a shared global cannot run with an instance per
/// thread, which would give each thread its own copy.
#[test]
fn a_shared_global_needs_the_shared_instance() {
    let wat = module(
        r#"
  (global $count (shared mut i32) (i32.const 0))
  (func (export "wasi_thread_start") (param $tid i32) (param $arg i32))
  (func (export "main"))
"#,
    );
    let mut options = options(1);
    options.tuning.shared_instance = false;
    let err = Program::new(&options, wat.as_bytes()).err().expect("an instance per thread");
    assert!(format!("{err:#}").contains("shared globals or tables"), "{err:#}");
}
