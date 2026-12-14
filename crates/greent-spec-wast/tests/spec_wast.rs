//! Wasmtime's wast suites (spec and misc tests) with every core module passed
//! through greent's rewrite first, as `greent` runs a guest: a defined memory 0
//! becomes an imported shared `env.memory`, and atomic wait/notify on it become
//! `greent.*` host calls. `scripts/wasmtime-wast.sh` runs the same suites
//! without the rewrite.

use std::sync::Arc;
use std::time::Duration;

use libtest_mimic::{Arguments, FormatSetting, Trial};
use wasmtime::{Caller, Engine, Extern, ExternType, Linker, MemoryType, Module, SharedMemory, Store, WaitResult, bail};
use wasmtime::error::Context as _;
use wasmtime_test_util::wast::{Compiler, WastConfig, WastTest};
use wasmtime_wast::{Async, CoreModuleHooks, SpectestConfig, WastContext, WastStore};

use greent_wasmtime::rewrite::{
    IMPORT_MODULE, NEXT_JOB, NOTIFY, NOTIFY_M64, PREFETCH, WAIT_UNSHARED, WAIT32, WAIT32_M64, WAIT64, WAIT64_M64, rewrite,
};

struct Rewrite;

impl CoreModuleHooks for Rewrite {
    fn transform(&self, engine: &Engine, wasm: &[u8]) -> wasmtime::Result<Vec<u8>> {
        // Invalid input: let Wasmtime reject it with its own message; the
        // rewrite could make it valid (a wait with no memory becomes a call).
        if Module::validate(engine, wasm).is_err() {
            return Ok(wasm.to_vec());
        }
        Ok(rewrite(wasm, false)?.wasm)
    }

    fn before_instantiate(
        &self,
        store: &mut Store<WastStore>,
        linker: &mut Linker<WastStore>,
        module: &Module,
    ) -> wasmtime::Result<()> {
        // greent shares every memory, the spectest one too (1 to 2 pages).
        if let Ok(Extern::Memory(_)) = linker.get(&mut *store, "spectest", "memory") {
            let m = SharedMemory::new(store.engine(), MemoryType::shared(1, 2)?)?;
            linker.define(&mut *store, "spectest", "memory", m)?;
        }
        // The `greent.*` calls wait on memory 0, the first memory import.
        let mut memories = module.imports().filter_map(|i| match i.ty() {
            ExternType::Memory(ty) => Some((i.module().to_string(), i.name().to_string(), ty)),
            _ => None,
        });
        let mut memory = None;
        if let Some((module_name, name, ty)) = memories.next() {
            if (module_name.as_str(), name.as_str()) == ("env", "memory") && ty.is_shared() {
                // The module's own memory, which the rewrite made an import.
                let m = SharedMemory::new(store.engine(), ty)?;
                linker.define(&mut *store, "env", "memory", m.clone())?;
                memory = Some(m);
            } else if let Ok(Extern::SharedMemory(m)) = linker.get(&mut *store, &module_name, &name) {
                memory = Some(m);
            }
        }
        define_atomics(linker, memory)
    }
}

fn effective_addr(addr: i32, offset: i32) -> u64 {
    u64::from(addr as u32) + u64::from(offset as u32)
}

fn effective_addr64(addr: i64, offset: i64) -> wasmtime::Result<u64> {
    (addr as u64).checked_add(offset as u64).ok_or_else(|| wasmtime::Trap::MemoryOutOfBounds.into())
}

fn timeout(ns: i64) -> Option<Duration> {
    u64::try_from(ns).ok().map(Duration::from_nanos)
}

fn wait_code(r: WaitResult) -> i32 {
    match r {
        WaitResult::Ok => 0,
        WaitResult::Mismatch => 1,
        WaitResult::TimedOut => 2,
    }
}

/// `greent.*` as the runtime defines them, over `memory`, for one instance.
fn define_atomics(linker: &mut Linker<WastStore>, memory: Option<SharedMemory>) -> wasmtime::Result<()> {
    let m = move || memory.clone().ok_or_else(|| wasmtime::format_err!("no shared memory to wait on"));
    let m32 = m.clone();
    linker.func_wrap(IMPORT_MODULE, WAIT32, move |_: Caller<'_, WastStore>, addr: i32, expected: i32, ns: i64, offset: i32| {
        Ok(wait_code(m32()?.atomic_wait32(effective_addr(addr, offset), expected as u32, timeout(ns))?))
    })?;
    let m64 = m.clone();
    linker.func_wrap(IMPORT_MODULE, WAIT64, move |_: Caller<'_, WastStore>, addr: i32, expected: i64, ns: i64, offset: i32| {
        Ok(wait_code(m64()?.atomic_wait64(effective_addr(addr, offset), expected as u64, timeout(ns))?))
    })?;
    let n = m.clone();
    linker.func_wrap(IMPORT_MODULE, NOTIFY, move |_: Caller<'_, WastStore>, addr: i32, count: i32, offset: i32| {
        Ok(n()?.atomic_notify(effective_addr(addr, offset), count as u32)? as i32)
    })?;
    let m32 = m.clone();
    linker.func_wrap(IMPORT_MODULE, WAIT32_M64, move |_: Caller<'_, WastStore>, addr: i64, expected: i32, ns: i64, offset: i64| {
        Ok(wait_code(m32()?.atomic_wait32(effective_addr64(addr, offset)?, expected as u32, timeout(ns))?))
    })?;
    let m64 = m.clone();
    linker.func_wrap(IMPORT_MODULE, WAIT64_M64, move |_: Caller<'_, WastStore>, addr: i64, expected: i64, ns: i64, offset: i64| {
        Ok(wait_code(m64()?.atomic_wait64(effective_addr64(addr, offset)?, expected as u64, timeout(ns))?))
    })?;
    linker.func_wrap(IMPORT_MODULE, NOTIFY_M64, move |_: Caller<'_, WastStore>, addr: i64, count: i32, offset: i64| {
        Ok(m()?.atomic_notify(effective_addr64(addr, offset)?, count as u32)? as i32)
    })?;
    linker.func_wrap(IMPORT_MODULE, PREFETCH, |_: Caller<'_, WastStore>, _: i32| {})?;
    linker.func_wrap(IMPORT_MODULE, WAIT_UNSHARED, |_: Caller<'_, WastStore>| -> wasmtime::Result<()> {
        Err(wasmtime::Trap::AtomicWaitNonSharedMemory.into())
    })?;
    // The spec tests start no threads, so the thread loop never runs.
    linker.func_wrap(IMPORT_MODULE, NEXT_JOB, |_: Caller<'_, WastStore>| -1i64)?;
    Ok(())
}

fn main() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vendor/wasmtime-src");
    let tests = wasmtime_test_util::wast::find_tests(root.as_ref()).unwrap();
    let mut trials = Vec::new();
    for test in tests {
        let name = test.path.strip_prefix(root).unwrap_or(&test.path).to_str().unwrap().to_string();
        // Components are not rewritten, and stack switching needs x86_64 Linux.
        if name.contains("component-model") || test.config.stack_switching() {
            continue;
        }
        let config = WastConfig { compiler: Compiler::CraneliftNative, pooling: false };
        trials.push(Trial::test(name, move || run(&test, config).map_err(|e| format!("{e:?}").into())));
    }
    let mut args = Arguments::from_args();
    if args.format.is_none() {
        args.format = Some(FormatSetting::Terse);
    }
    libtest_mimic::run(&args, trials).exit()
}

fn run(test: &WastTest, config: WastConfig) -> wasmtime::Result<()> {
    let should_fail = test.should_fail(&config);
    let result = (|| {
        let mut opts = config.compiler.common_options();
        opts.wasm.shared_memory = Some(true);
        test.config.apply(&mut opts)?;
        let mut cfg = opts.config(None)?;
        // greent's own configuration: every memory is shared.
        cfg.wasm_threads(true).shared_memory(true);
        let engine = Engine::new(&cfg)?;
        let opts = opts.clone();
        let mut cx = WastContext::new(&engine, Async::Yes, move |store| {
            opts.configure_store(store).unwrap();
            store.data_mut().set_limits(opts.store_limits());
        });
        cx.core_module_hooks(Arc::new(Rewrite));
        cx.register_spectest(&SpectestConfig { use_shared_memory: true, suppress_prints: true })?;
        cx.default_spectest_imports(test.config.shared_everything_threads.unwrap_or(false));
        if test.config.spec_test.unwrap_or(false) {
            cx.ignore_error_messages(true);
        }
        if test.path.to_str().is_some_and(|s| s.contains("misc_testsuite")) {
            cx.register_wasmtime()?;
        }
        cx.run_wast(test.path.to_str().unwrap(), test.contents.as_bytes())
    })()
    .context("through greent's rewrite");
    let known = KNOWN_FAILURES.iter().find(|(path, _)| test.path.ends_with(path));
    match (should_fail, result) {
        (true, Ok(())) => bail!("this test is flagged as should-fail but it succeeded"),
        (true, Err(_)) => Ok(()),
        (false, Ok(())) => match known {
            Some((_, why)) => bail!("passes now; remove it from KNOWN_FAILURES ({why})"),
            None => Ok(()),
        },
        (false, Err(e)) => {
            let message = format!("{e:?}");
            if known.is_some() || UNSUPPORTED.iter().any(|m| message.contains(m)) { Ok(()) } else { Err(e) }
        }
    }
}

/// What the rewrite rejects for now; a test failing only with these passes.
const UNSUPPORTED: [&str; 0] = [];

/// Tests that fail through the rewrite for other reasons, and why.
const KNOWN_FAILURES: [(&str, &str); 7] = [
    // The rewrite turns `throw` into a call to a function that throws (see
    // `ThrowHelper`), which uses more fuel; greent does not use fuel.
    ("misc_testsuite/fuel/costs.wast", "fuel counts"),
    ("misc_testsuite/fuel/costs-gc.wast", "fuel counts"),
    ("misc_testsuite/fuel/execution.wast", "fuel counts"),
    // Needs Wasmtime's `debug` feature, which greent does not build.
    ("misc_testsuite/gc/guest-debug-if-params.wast", "debug feature"),
    ("misc_testsuite/gc/guest-debug-no-program-points.wast", "debug feature"),
    // Every memory is shared, so an import declared shared links to a memory
    // defined without it (and the reverse).
    ("spec_testsuite/proposals/threads/imports.wast", "all memories shared"),
    // Same error, other message: the maximum the rewrite gives a shared
    // memory (it needs one) shows in a link error.
    ("misc_testsuite/linking-errors.wast", "error message"),
];
