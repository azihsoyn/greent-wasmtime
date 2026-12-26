//! Differential fuzzing of the rewrite (`src/rewrite.rs`): random modules
//! (wasm-smith, with threads and exceptions) run as they are and rewritten,
//! both on plain Wasmtime, must agree on every exported function's results or
//! trap, on memory and on exported globals after each call.
//!
//! The rewritten module's `greent.wait32/wait64/notify` get single-threaded
//! versions of the threads proposal's semantics: nobody else can notify, so a
//! wait whose value matches times out, and one that would block for long ends
//! the comparison of that module.
//!
//! GREENT_FUZZ_ITERS sets the number of modules (default 300);
//! GREENT_FUZZ_SEED runs the one module of a reported failure.

use arbitrary::Unstructured;
use greent_wasmtime::rewrite::{
    IMPORT_MODULE, NEXT_JOB, NOTIFY, NOTIFY_M64, WAIT_UNSHARED, WAIT32, WAIT32_M64, WAIT64, WAIT64_M64, rewrite,
};
use wasmtime::*;

const DEFAULT_ITERS: u64 = 300;
/// How long one module may take before the test names its seed and aborts.
const SEED_LIMIT: std::time::Duration = std::time::Duration::from_secs(120);
const FUEL: u64 = 200_000;
/// Waits longer than this are treated as blocking for ever.
const MAX_WAIT_NS: i64 = 1_000_000;
const INPUT_BYTES: usize = 16 * 1024;

/// The imports a generated module may have: a function the host gives both
/// sides alike, and a shared memory (atomics need one; without it the module
/// defines its own, which the rewrite converts).
const AVAILABLE_IMPORTS: &str = r#"(module
  (import "host" "f" (func (param i32) (result i32)))
  (import "env" "memory" (memory 1 4 shared)))"#;

#[derive(Debug, PartialEq, Clone)]
enum Outcome {
    Values(Vec<String>),
    Trap(String),
}

/// How a call ended, or why the comparison of this module stops.
enum Ended {
    Outcome(Outcome),
    /// Out of fuel, stack overflow or a long wait: the two sides may differ
    /// (the rewrite adds calls), so nothing after it is compared.
    Stop,
}

fn engine() -> Engine {
    let mut c = Config::new();
    c.wasm_threads(true).wasm_exceptions(true).shared_memory(true).consume_fuel(true);
    Engine::new(&c).unwrap()
}

fn config() -> wasm_smith::Config {
    let mut c = wasm_smith::Config::default();
    c.threads_enabled = true;
    c.exceptions_enabled = true;
    c.max_memories = 3;
    c.memory64_enabled = true;
    c.gc_enabled = false;
    c.tail_call_enabled = false;
    c.custom_page_sizes_enabled = false;
    c.wide_arithmetic_enabled = false;
    c.export_everything = true;
    c.allow_start_export = false;
    c.max_memory32_bytes = 1 << 20;
    c.max_memory64_bytes = 1 << 20;
    // Without maxima, a module may grow a memory or table by gigabytes (an
    // unshared 64-bit memory copies itself to a new place to grow).
    c.memory_max_size_required = true;
    c.table_max_size_required = true;
    c.max_table_elements = 1 << 16;
    c.compact_imports_enabled = false;
    c.min_funcs = 2;
    c.available_imports = Some(wat::parse_str(AVAILABLE_IMPORTS).unwrap());
    c
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

fn input(seed: u64) -> Vec<u8> {
    let mut r = Rng(seed | 1);
    (0..INPUT_BYTES / 8).flat_map(|_| r.next().to_le_bytes()).collect()
}

fn val_key(v: &Val) -> String {
    match v {
        Val::I32(x) => format!("i32:{x}"),
        Val::I64(x) => format!("i64:{x}"),
        Val::F32(x) => format!("f32:{x:#x}"),
        Val::F64(x) => format!("f64:{x:#x}"),
        Val::V128(x) => format!("v128:{:#x}", x.as_u128()),
        Val::FuncRef(f) => format!("funcref:{}", f.is_some()),
        Val::ExternRef(r) => format!("externref:{}", r.is_some()),
        Val::AnyRef(r) => format!("anyref:{}", r.is_some()),
        Val::ExnRef(r) => format!("exnref:{}", r.is_some()),
        Val::ContRef(r) => format!("contref:{}", r.is_some()),
    }
}

fn trap_key(e: &Error) -> String {
    if let Some(t) = e.downcast_ref::<Trap>() {
        format!("{t:?}")
    } else if e.is::<ThrownException>() {
        "uncaught exception".into()
    } else {
        format!("error: {e}")
    }
}

/// A memory access of a wait or notify: traps as Wasmtime's compiled code
/// does (and greent's host, `GuestMemory::atomic_ptr`): an address past 4 GiB
/// is out of bounds, then misalignment, then the memory's size.
fn check_access(len: usize, addr: u32, offset: u32, size: u64) -> Result<usize> {
    let ea = u64::from(addr) + u64::from(offset);
    if ea > u64::from(u32::MAX) {
        return Err(Error::new(Trap::MemoryOutOfBounds));
    }
    check_access_ea(len, ea, size)
}

/// The same for a 64-bit memory: only an address past 2^64 is out of bounds
/// before the alignment check.
fn check_access64(len: usize, addr: i64, offset: i64, size: u64) -> Result<usize> {
    let ea = (addr as u64).checked_add(offset as u64).ok_or_else(|| Error::new(Trap::MemoryOutOfBounds))?;
    check_access_ea(len, ea, size)
}

fn check_access_ea(len: usize, ea: u64, size: u64) -> Result<usize> {
    if ea % size != 0 {
        return Err(Error::new(Trap::HeapMisaligned));
    }
    if ea.checked_add(size).is_none_or(|end| end > len as u64) {
        return Err(Error::new(Trap::MemoryOutOfBounds));
    }
    Ok(ea as usize)
}

#[derive(Debug)]
struct WouldBlock;
impl std::fmt::Display for WouldBlock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("wait would block")
    }
}
impl std::error::Error for WouldBlock {}

fn read_shared(m: &SharedMemory, at: usize, size: usize) -> u64 {
    let data = m.data();
    let mut v = 0u64;
    for i in (0..size).rev() {
        // SAFETY: single-threaded; the bounds were checked.
        v = (v << 8) | u64::from(unsafe { *data[at + i].get() });
    }
    v
}

fn wait_result(m: &SharedMemory, at: usize, size: usize, expected: u64, timeout: i64) -> Result<i32> {
    if read_shared(m, at, size) != expected {
        return Ok(1);
    }
    if timeout < 0 || timeout > MAX_WAIT_NS {
        return Err(Error::new(WouldBlock));
    }
    Ok(2)
}

/// Links every import of `module`: `host.f` returns its argument plus one; a
/// shared memory import gets a fresh shared memory, which is returned.
fn link(store: &mut Store<()>, module: &Module) -> Result<(Linker<()>, Option<SharedMemory>)> {
    let engine = store.engine().clone();
    let mut linker = Linker::new(&engine);
    linker.func_wrap("host", "f", |x: i32| x.wrapping_add(1))?;
    let mut shared = None;
    for imp in module.imports() {
        if let ExternType::Memory(ty) = imp.ty() {
            let m = SharedMemory::new(&engine, ty)?;
            linker.define(&mut *store, imp.module(), imp.name(), m.clone())?;
            shared = Some(m);
        }
    }
    let m = match shared.clone() {
        Some(m) => m,
        // No memory: the rewrite still adds the imports, which nothing calls.
        None => SharedMemory::new(&engine, MemoryType::shared(0, 1)?)?,
    };
    linker.func_wrap(IMPORT_MODULE, WAIT_UNSHARED, || -> Result<()> { Err(Error::new(Trap::AtomicWaitNonSharedMemory)) })?;
    linker.func_wrap(IMPORT_MODULE, NEXT_JOB, || -1i64)?;
    {
        let len = move |m: &SharedMemory| m.data().len();
        let mm = m.clone();
        linker.func_wrap(IMPORT_MODULE, WAIT32, move |addr: i32, expected: i32, timeout: i64, offset: i32| {
            let at = check_access(len(&mm), addr as u32, offset as u32, 4)?;
            wait_result(&mm, at, 4, u64::from(expected as u32), timeout)
        })?;
        let mm = m.clone();
        linker.func_wrap(IMPORT_MODULE, WAIT64, move |addr: i32, expected: i64, timeout: i64, offset: i32| {
            let at = check_access(len(&mm), addr as u32, offset as u32, 8)?;
            wait_result(&mm, at, 8, expected as u64, timeout)
        })?;
        let mm = m.clone();
        linker.func_wrap(IMPORT_MODULE, NOTIFY, move |addr: i32, _count: i32, offset: i32| -> Result<i32> {
            check_access(len(&mm), addr as u32, offset as u32, 4)?;
            Ok(0)
        })?;
        let mm = m.clone();
        linker.func_wrap(IMPORT_MODULE, WAIT32_M64, move |addr: i64, expected: i32, timeout: i64, offset: i64| {
            let at = check_access64(len(&mm), addr, offset, 4)?;
            wait_result(&mm, at, 4, u64::from(expected as u32), timeout)
        })?;
        let mm = m.clone();
        linker.func_wrap(IMPORT_MODULE, WAIT64_M64, move |addr: i64, expected: i64, timeout: i64, offset: i64| {
            let at = check_access64(len(&mm), addr, offset, 8)?;
            wait_result(&mm, at, 8, expected as u64, timeout)
        })?;
        let mm = m.clone();
        linker.func_wrap(IMPORT_MODULE, NOTIFY_M64, move |addr: i64, _count: i32, offset: i64| -> Result<i32> {
            check_access64(len(&mm), addr, offset, 4)?;
            Ok(0)
        })?;
    }
    Ok((linker, shared))
}

/// Out of fuel, stack overflow or a long wait: the rewrite adds and removes
/// calls, so the two sides may reach these at different points.
fn stops(e: &Error) -> bool {
    e.is::<WouldBlock>() || matches!(e.downcast_ref::<Trap>(), Some(Trap::OutOfFuel | Trap::StackOverflow))
}

struct Side {
    store: Store<()>,
    instance: Option<Instance>,
}

impl Side {
    fn new(engine: &Engine, module: &Module) -> Result<(Self, Option<Outcome>)> {
        let mut store = Store::new(engine, ());
        store.set_fuel(FUEL)?;
        let (linker, _) = link(&mut store, module)?;
        let (instance, outcome) = match linker.instantiate(&mut store, module) {
            Ok(i) => (Some(i), None),
            Err(e) if stops(&e) => (None, None),
            Err(e) => (None, Some(Outcome::Trap(trap_key(&e)))),
        };
        Ok((Self { store, instance }, outcome))
    }

    fn call(&mut self, name: &str) -> Ended {
        let instance = self.instance.unwrap();
        let func = instance.get_func(&mut self.store, name).unwrap();
        let ty = func.ty(&self.store);
        let Some(params) = ty.params().map(|t| Val::default_for_ty(&t)).collect::<Option<Vec<_>>>() else {
            return Ended::Outcome(Outcome::Trap("parameters without a default".into()));
        };
        let mut results: Vec<Val> = ty.results().map(|_| Val::I32(0)).collect();
        self.store.set_fuel(FUEL).unwrap();
        match func.call(&mut self.store, &params, &mut results) {
            Ok(()) => Ended::Outcome(Outcome::Values(results.iter().map(val_key).collect())),
            Err(e) if stops(&e) => Ended::Stop,
            Err(e) => Ended::Outcome(Outcome::Trap(trap_key(&e))),
        }
    }

    /// Exported memory contents and exported global values, by export name.
    fn state(&mut self) -> Vec<(String, String)> {
        let instance = self.instance.unwrap();
        let exports: Vec<(String, Extern)> =
            instance.exports(&mut self.store).map(|e| (e.name().to_string(), e.into_extern())).collect();
        let mut out = Vec::new();
        for (name, ext) in exports {
            match ext {
                Extern::Memory(m) => out.push((name, digest(m.data(&self.store)))),
                Extern::SharedMemory(m) => out.push((name, digest_shared(&m))),
                Extern::Global(g) => out.push((name, val_key(&g.get(&mut self.store)))),
                _ => {}
            }
        }
        out
    }
}

fn digest(bytes: &[u8]) -> String {
    // FNV-1a
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in bytes {
        h = (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3);
    }
    format!("{}:{h:#x}", bytes.len())
}

fn digest_shared(m: &SharedMemory) -> String {
    // SAFETY: single-threaded.
    let bytes: Vec<u8> = m.data().iter().map(|c| unsafe { *c.get() }).collect();
    digest(&bytes)
}

#[derive(Default)]
struct Tally {
    compared: u64,
    calls: u64,
    /// wasm-smith ran out of input bytes.
    not_generated: u64,
    /// Wasmtime rejected the generated module (a feature it lacks).
    rejected: u64,
    /// Instantiation stopped (see `stops`) on either side.
    stopped: u64,
    waits: u64,
    throws: u64,
}

/// Compares one module; Err describes a difference.
fn check(engine: &Engine, seed: u64, tally: &mut Tally) -> Result<(), String> {
    let bytes = input(seed);
    let mut u = Unstructured::new(&bytes);
    let Ok(m) = wasm_smith::Module::new(config(), &mut u) else {
        tally.not_generated += 1;
        return Ok(());
    };
    let wasm = m.to_bytes();
    if let Ok(dir) = std::env::var("GREENT_FUZZ_DUMP") {
        std::fs::write(format!("{dir}/{seed}.wasm"), &wasm).unwrap();
        if let Ok(r) = rewrite(&wasm, false) {
            std::fs::write(format!("{dir}/{seed}.rewritten.wasm"), &r.wasm).unwrap();
        }
    }
    compare(engine, &wasm, tally)
}

/// Runs a module as it is and rewritten; Err describes a difference.
fn compare(engine: &Engine, wasm: &[u8], tally: &mut Tally) -> Result<(), String> {
    let original = match Module::new(engine, wasm) {
        Ok(m) => m,
        Err(e) => {
            if tally.rejected == 0 {
                eprintln!("first module Wasmtime rejected: {e:?}");
            }
            tally.rejected += 1;
            return Ok(());
        }
    };
    let rewritten = match rewrite(wasm, false) {
        Ok(r) => r,
        Err(e) => return Err(format!("rewrite failed: {e:?}")),
    };
    let rewritten_module =
        Module::new(engine, &rewritten.wasm).map_err(|e| format!("rewritten module does not compile: {e:?}"))?;
    tally.compared += 1;
    tally.waits += u64::from(rewritten.replaced > 0);
    tally.throws += u64::from(rewritten.uses_exceptions);
    // The rewritten side first: a start function's wait that would block
    // there would block the original for ever.
    let (mut b, b_init) = Side::new(engine, &rewritten_module).map_err(|e| format!("{e:?}"))?;
    if b.instance.is_none() && b_init.is_none() {
        tally.stopped += 1;
        return Ok(());
    }
    let (mut a, a_init) = Side::new(engine, &original).map_err(|e| format!("{e:?}"))?;
    if a.instance.is_none() && a_init.is_none() {
        tally.stopped += 1;
        return Ok(());
    }
    match (&a_init, &b_init) {
        (None, None) => {}
        // A wait on an unshared memory traps with the same trap, through
        // `greent.wait_unshared`.
        (Some(x), Some(y)) if x == y => return Ok(()),
        _ => return Err(format!("instantiation: original {a_init:?}, rewritten {b_init:?}")),
    }
    let funcs: Vec<String> = original
        .exports()
        .filter(|e| matches!(e.ty(), ExternType::Func(_)))
        .map(|e| e.name().to_string())
        .collect();
    for name in funcs {
        tally.calls += 1;
        // The rewritten side first: a wait that would block there would
        // block the original for ever.
        let rb = match b.call(&name) {
            Ended::Stop => return Ok(()),
            Ended::Outcome(o) => o,
        };
        let ra = match a.call(&name) {
            Ended::Stop => return Ok(()),
            Ended::Outcome(o) => o,
        };
        if ra != rb {
            return Err(format!("{name}: original {ra:?}, rewritten {rb:?}"));
        }
        let (sa, sb) = (a.state(), b.state());
        let sb: Vec<_> = sb.into_iter().filter(|(n, _)| sa.iter().any(|(m, _)| m == n)).collect();
        if sa != sb {
            return Err(format!("after {name}: original state {sa:?}, rewritten {sb:?}"));
        }
    }
    Ok(())
}

#[test]
fn rewritten_modules_behave_like_the_originals() {
    let engine = engine();
    let mut tally = Tally::default();
    let seeds: Vec<u64> = match std::env::var("GREENT_FUZZ_SEED") {
        Ok(s) => vec![s.parse().expect("GREENT_FUZZ_SEED")],
        Err(_) => {
            let iters = std::env::var("GREENT_FUZZ_ITERS").map_or(DEFAULT_ITERS, |s| s.parse().expect("GREENT_FUZZ_ITERS"));
            let start = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64;
            let mut r = Rng(start | 1);
            (0..iters).map(|_| r.next()).collect()
        }
    };
    let mut failures = Vec::new();
    // A module that hangs (a wait no fuel limits) would otherwise end in a CI
    // timeout without its seed: name the seed and abort instead.
    let current = std::sync::Arc::new((std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0)));
    let watched = current.clone();
    std::thread::spawn(move || {
        let mut last = (0, 0);
        loop {
            std::thread::sleep(SEED_LIMIT);
            let now = (watched.0.load(std::sync::atomic::Ordering::Relaxed), watched.1.load(std::sync::atomic::Ordering::Relaxed));
            if now == last && now.1 != 0 {
                eprintln!("GREENT_FUZZ_SEED={} has run for over {SEED_LIMIT:?}", now.0);
                std::process::abort();
            }
            last = now;
        }
    });
    for (i, seed) in seeds.into_iter().enumerate() {
        current.0.store(seed, std::sync::atomic::Ordering::Relaxed);
        current.1.store(i as u64 + 1, std::sync::atomic::Ordering::Relaxed);
        if let Err(e) = check(&engine, seed, &mut tally) {
            failures.push(format!("GREENT_FUZZ_SEED={seed}: {e}"));
        }
    }
    eprintln!(
        "rewrite fuzz: {} modules compared ({} with waits, {} with exceptions), {} calls; \
         skipped: {} not generated, {} rejected by Wasmtime, {} stopped while instantiating",
        tally.compared, tally.waits, tally.throws, tally.calls, tally.not_generated, tally.rejected, tally.stopped
    );
    assert!(failures.is_empty(), "{} differences:\n{}", failures.len(), failures.join("\n"));
}

/// A wait on an unshared memory traps for its address in Wasmtime's order:
/// past the address space (4 GiB or 2^64) with the offset, then misaligned,
/// then past the memory's end, and the rewrite keeps that order (an atomic
/// load alone checks alignment first, even past the address space).
#[test]
fn unshared_waits_trap_like_the_originals() {
    let engine = engine();
    for memory in ["i32", "i64"] {
        let mut funcs = String::new();
        let mut n = 0;
        for (addr, offset) in [(-1, 471869), (-1, 1), (3, 0), (65533, 0), (65536, 0), (0, 0)] {
            for (op, value) in [("memory.atomic.wait32", "i32.const 1"), ("memory.atomic.wait64", "i64.const 1")] {
                funcs.push_str(&format!(
                    "(func (export \"f{n}\") (result i32) \
                     ({op} offset={offset} ({memory}.const {addr}) ({value}) (i64.const 0)))\n"
                ));
                n += 1;
            }
        }
        let wasm = wat::parse_str(format!("(module (memory {memory} 1)\n{funcs})")).unwrap();
        let mut tally = Tally::default();
        compare(&engine, &wasm, &mut tally).unwrap();
        assert_eq!(tally.calls, n);
    }
}

#[test]
fn waits_on_other_memories_behave_like_the_originals() {
    // Memory 1 unshared (the rewrite makes it shared and traps its waits),
    // memory 2 shared (a wait there stays Wasmtime's, and times out).
    let engine = engine();
    let mut funcs = String::new();
    let mut n = 0;
    for mem in [1, 2] {
        for (addr, offset) in [(-1, 471869), (-1, 1), (3, 0), (65533, 0), (65536, 0), (0, 0)] {
            for (op, value) in [("memory.atomic.wait32", "i32.const 0"), ("memory.atomic.wait64", "i64.const 0")] {
                funcs.push_str(&format!(
                    "(func (export \"f{n}\") (result i32) ({op} {mem} offset={offset} (i32.const {addr}) ({value}) (i64.const 0)))\n"
                ));
                n += 1;
            }
            funcs.push_str(&format!(
                "(func (export \"f{n}\") (result i32) (memory.atomic.notify {mem} offset={offset} (i32.const {addr}) (i32.const 1)))\n"
            ));
            n += 1;
        }
    }
    let wasm = wat::parse_str(format!("(module (memory 1) (memory 1) (memory 1 1 shared)\n{funcs})")).unwrap();
    let mut tally = Tally::default();
    compare(&engine, &wasm, &mut tally).unwrap();
    assert_eq!(tally.calls, n);
}
