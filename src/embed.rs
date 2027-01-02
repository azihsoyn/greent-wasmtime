//! Running a wasi-threads module from another program (docs/16).
//!
//! [`Program::new`] compiles a module the way the `greent` CLI does;
//! [`run`] runs one of its exports with the embedder's host functions and a
//! state per thread ([`Embedder`]).

use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use greent_wasi::WasiCtxBuilder;
use wasmtime::{Caller, Config, Engine, Linker, Module, Val};

use crate::executor::{Executor, OnStart};
use crate::runtime::{self, Embedding, Ending, ThreadHooks, ThreadState, Tuning};

pub use crate::runtime::{Aside, GlobalIndex, Globals, Host, InstanceGlobals, OnTrap, RunHandle, Stopped, Trapped};

/// How much of a fiber's 2 MiB stack wasm may use; the rest is for host
/// functions. Wasmtime's default is 512 KiB, which an interpreter such as
/// QuickJS, with up to 1.7 KiB a call, uses up in about 300 nested calls.
const MAX_WASM_STACK: usize = 1 << 20;

/// The default preemption tick.
pub const DEFAULT_TICK: Duration = Duration::from_millis(1);
/// pingpong (200 threads, 16 workers): 256 shards still collide, 1024 and above are on par.
pub const DEFAULT_PARKER_SHARDS: usize = 1024;
/// How often parked green threads are checked for stack compaction; one parked
/// for two checks has its fiber stack copied out and the pages returned to the OS.
pub const DEFAULT_COMPACT: Duration = Duration::from_millis(100);
/// Direct fiber-to-fiber switching is implemented for aarch64 and x86_64 unix
/// (see patches/wasmtime-fiber-main-handoff.patch).
pub const HANDOFF_SUPPORTED: bool = cfg!(all(unix, any(target_arch = "aarch64", target_arch = "x86_64")));
/// Spawned threads run the main thread's instance (docs/09). It needs the
/// store context in the pinned register, which patched Wasmtime implements on
/// aarch64 and x86_64.
pub const SHARED_INSTANCE_SUPPORTED: bool = cfg!(any(target_arch = "aarch64", target_arch = "x86_64"));
/// Address space reserved for a store's GC heap (see `Program::new`).
const GC_HEAP_RESERVATION: u64 = 1 << 20;

/// Which executor runs the green threads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutorKind {
    /// greent's M:N executor (the default).
    Mn,
    /// tokio's multi-threaded runtime, for comparison; only the CLI runs it.
    Tokio,
}

/// How a [`Program`] is compiled and scheduled. The defaults are the CLI's.
#[derive(Clone, Debug)]
pub struct Options {
    /// OS threads that run the green threads.
    pub workers: usize,
    /// The preemption tick.
    pub tick: Duration,
    pub executor: ExecutorKind,
    /// Epoch interruption (preemption) at all (`GREENT_EPOCH`).
    pub epoch: bool,
    /// Preempt with a signal instead of epoch checks in the code (docs/10,
    /// `GREENT_ASYNC_PREEMPTION`); needs `epoch` and the M:N executor.
    pub async_preemption: bool,
    /// Cache compiled code on disk (`GREENT_CACHE`), in a directory of the
    /// Wasmtime CLI's cache, keyed by the module as given.
    pub cache: bool,
    /// Reuse fiber stacks (`GREENT_STACK_CACHE`).
    pub stack_cache: bool,
    /// How often parked threads' stacks are compacted; `None` turns it off (`GREENT_COMPACT_MS`).
    pub compact: Option<Duration>,
    /// Compile with LLVM (docs/12, `GREENT_LLVM`); needs the `llvm` feature.
    pub llvm: bool,
    pub llvm_verbose: bool,
    /// Without `llvm`, with `cache` (`GREENT_TIER`): run with Cranelift's
    /// code while LLVM's is not cached yet, and with LLVM's once it is. The
    /// CLI compiles it in a background process ([`Program::tier_up`]). On by
    /// default in builds with the `llvm` feature.
    pub tier: bool,
    /// Without the code in the cache, start a large module that defines GC
    /// types on code that is quick to compile, and compile the functions that
    /// turn out to run for long as usual while it runs (docs/12,
    /// `GREENT_QUICK_START`). On by default in the CLI only: such a run puts
    /// nothing into the cache, which
    /// [`compile_for_next_run`](Program::compile_for_next_run) does.
    pub quick_start: bool,
    /// With `llvm`: the guest memory at a fixed address (`GREENT_FIXED_MEMORY`).
    pub fixed_memory: bool,
    /// Keep the store context in the pinned register even without a shared instance (`GREENT_PINNED_REG`).
    pub pinned_reg: bool,
    /// Write a perf map (`GREENT_PERF_MAP`); needs the `perf-map` feature.
    pub perf_map: bool,
    pub tuning: Tuning,
    /// Let Cranelift inline calls within the module (`GREENT_INLINING`).
    pub inlining: bool,
    /// Turn `inlining` on for a module that defines struct or array types
    /// itself, not only through shared structs (`GREENT_INLINING_GC`): compilers to WasmGC, such as greent-tsc, leave
    /// small methods to the engine, while toolchains for linear memory have
    /// inlined what pays already. (Wasmtime's `InterModuleAndIntraGc` decides
    /// by a flag it sets only after compiling, so it does not do this.)
    pub inlining_gc: bool,
    /// Let Cranelift build integer constants that do not fit in 16 bits once,
    /// in front of a loop, instead of again in each block that uses them
    /// (`GREENT_HOIST_LARGE_CONSTANTS`; arm64 only). Each takes a register for
    /// the whole loop: some programs get faster, others slower.
    pub hoist_large_constants: bool,
    /// The CPU that Cranelift orders instructions for (`GREENT_CPU`; arm64
    /// only). The code runs on every CPU all the same.
    pub cpu: crate::cpu::Cpu,
    /// For a module that defines struct or array types itself, keep
    /// Wasmtime's GC heap (4 GiB reserved, a guard, never moving) instead of
    /// greent's small one (`GREENT_LARGE_GC_HEAP`): then a field access needs
    /// no bounds check and no reload of the heap's base.
    pub large_gc_heap: bool,
    /// A task woken or spawned into an empty runnext does not wake a sleeping
    /// worker; the ticker bounds the wait (`GREENT_LAZY_WAKE`, docs/05).
    pub lazy_wake: bool,
    /// Defines the `greent.ss_*` imports (shared structs for C programs,
    /// docs/17) with code added to the module (`GREENT_SHARED_STRUCTS`),
    /// which makes it a GC module. Off, or without the shared instance, they
    /// trap and `ss_available` returns 0. On by default where the shared GC
    /// heap can be collected: with the shared instance and epochs, without LLVM.
    pub shared_structs: bool,
    /// Bytes the guest's memory may grow to; `memory.grow` past it returns
    /// -1. `None`: up to the module's maximum.
    pub max_memory_size: Option<usize>,
    /// Called last on the Engine's `Config`, for settings greent does not
    /// expose (`wasm_backtrace_max_frames`, ...). It may override greent's;
    /// keep what greent relies on (shared memory, threads, exceptions).
    pub configure: Option<ConfigHook>,
}

impl Default for Tuning {
    fn default() -> Self {
        Tuning {
            reset_deadline_on_resume: true,
            parker_shards: DEFAULT_PARKER_SHARDS,
            trace_addrs: false,
            reuse_instances: true,
            park_threads: true,
            handoff: HANDOFF_SUPPORTED,
            release_guest_stacks: true,
            shared_instance: SHARED_INSTANCE_SUPPORTED,
            dense_memories: true,
            fixed_memory_base: 0,
            // No limit, as Wasmtime: programs that spawn a burst of a
            // million threads before they run are fine, and those cost little.
            max_threads: 0,
            collect_shared_gc_heap: false,
            gc_safepoint_sites: false,
            generational_gc: true,
        }
    }
}

/// Whether this build can preempt with signals.
fn async_preemption_possible(epoch: bool, executor: ExecutorKind) -> bool {
    #[cfg(unix)]
    let supported = crate::preempt::SUPPORTED;
    #[cfg(not(unix))]
    let supported = false;
    epoch && executor == ExecutorKind::Mn && supported
}

impl Default for Options {
    fn default() -> Self {
        Options {
            workers: std::thread::available_parallelism().map_or(1, |n| n.get()),
            tick: DEFAULT_TICK,
            executor: ExecutorKind::Mn,
            epoch: true,
            async_preemption: async_preemption_possible(true, ExecutorKind::Mn),
            cache: cfg!(feature = "cache"),
            stack_cache: true,
            compact: Some(DEFAULT_COMPACT),
            llvm: false,
            llvm_verbose: false,
            tier: cfg!(feature = "llvm"),
            quick_start: false,
            fixed_memory: false,
            pinned_reg: false,
            perf_map: false,
            tuning: Tuning::default(),
            inlining: false,
            inlining_gc: true,
            hoist_large_constants: false,
            cpu: crate::cpu::Cpu::default(),
            large_gc_heap: true,
            lazy_wake: true,
            shared_structs: SHARED_INSTANCE_SUPPORTED,
            max_memory_size: None,
            configure: None,
        }
    }
}

fn env_flag<T: std::str::FromStr>(name: &str, default: T) -> wasmtime::Result<T>
where
    T::Err: std::error::Error + Send + Sync + 'static,
{
    match std::env::var(name) {
        Ok(v) => Ok(v.parse()?),
        Err(_) => Ok(default),
    }
}

impl Options {
    /// The options of the code that replaces Cranelift's (`tier`): as
    /// `from_env` gives them with `GREENT_LLVM=true`.
    #[cfg(feature = "cache")]
    fn tiered(&self) -> Options {
        let mut options = self.clone();
        options.llvm = true;
        options.tier = false;
        options.shared_structs = false;
        options
    }

    /// The defaults, changed by the `GREENT_*` environment variables the CLI
    /// reads (see the README).
    pub fn from_env() -> wasmtime::Result<Options> {
        let d = Options::default();
        let tuning = Tuning {
            reset_deadline_on_resume: env_flag("GREENT_RESET_DEADLINE", d.tuning.reset_deadline_on_resume)?,
            parker_shards: env_flag("GREENT_PARKER_SHARDS", d.tuning.parker_shards)?,
            trace_addrs: env_flag("GREENT_TRACE_ADDRS", d.tuning.trace_addrs)?,
            reuse_instances: env_flag("GREENT_REUSE_INSTANCES", d.tuning.reuse_instances)?,
            park_threads: env_flag("GREENT_PARK_THREADS", d.tuning.park_threads)?,
            handoff: {
                let on = env_flag("GREENT_HANDOFF", HANDOFF_SUPPORTED)?;
                if on && !HANDOFF_SUPPORTED {
                    wasmtime::bail!("GREENT_HANDOFF=true needs aarch64 or x86_64 unix");
                }
                on
            },
            // Takes effect only with the M:N executor and compaction.
            release_guest_stacks: env_flag("GREENT_GUEST_STACK_RELEASE", d.tuning.release_guest_stacks)?,
            shared_instance: env_flag("GREENT_SHARED_INSTANCE", d.tuning.shared_instance)?,
            dense_memories: env_flag("GREENT_DENSE_MEMORIES", d.tuning.dense_memories)?,
            fixed_memory_base: 0,
            max_threads: env_flag("GREENT_MAX_THREADS", d.tuning.max_threads)?,
            collect_shared_gc_heap: false,
            gc_safepoint_sites: false,
            generational_gc: env_flag("GREENT_GENERATIONAL_GC", d.tuning.generational_gc)?,
        };
        let executor = match std::env::var("GREENT_EXECUTOR").as_deref() {
            Err(_) | Ok("mn") => ExecutorKind::Mn,
            Ok("tokio") => ExecutorKind::Tokio,
            Ok(other) => wasmtime::bail!("GREENT_EXECUTOR must be mn or tokio, got {other}"),
        };
        let epoch = env_flag("GREENT_EPOCH", d.epoch)?;
        let compact_ms: u64 = env_flag("GREENT_COMPACT_MS", DEFAULT_COMPACT.as_millis() as u64)?;
        Ok(Options {
            workers: d.workers,
            tick: Duration::from_micros(env_flag("GREENT_TICK_US", DEFAULT_TICK.as_micros() as u64)?),
            executor,
            epoch,
            async_preemption: env_flag("GREENT_ASYNC_PREEMPTION", async_preemption_possible(epoch, executor))?,
            cache: env_flag("GREENT_CACHE", d.cache)?,
            stack_cache: env_flag("GREENT_STACK_CACHE", d.stack_cache)?,
            compact: (compact_ms > 0).then(|| Duration::from_millis(compact_ms)),
            // Builds without the feature ignore these variables, as the CLI always did.
            llvm: cfg!(feature = "llvm") && env_flag("GREENT_LLVM", d.llvm)?,
            llvm_verbose: cfg!(feature = "llvm") && env_flag("GREENT_LLVM_VERBOSE", d.llvm_verbose)?,
            // `GREENT_LLVM=false` asks for Cranelift's code.
            tier: cfg!(feature = "llvm")
                && env_flag("GREENT_TIER", d.tier && std::env::var_os("GREENT_LLVM").is_none())?,
            fixed_memory: cfg!(feature = "llvm") && env_flag("GREENT_FIXED_MEMORY", d.fixed_memory)?,
            pinned_reg: env_flag("GREENT_PINNED_REG", d.pinned_reg)?,
            perf_map: cfg!(feature = "perf-map") && env_flag("GREENT_PERF_MAP", d.perf_map)?,
            tuning,
            inlining: env_flag("GREENT_INLINING", d.inlining)?,
            inlining_gc: env_flag("GREENT_INLINING_GC", d.inlining_gc)?,
            quick_start: env_flag("GREENT_QUICK_START", d.quick_start)?,
            hoist_large_constants: env_flag("GREENT_HOIST_LARGE_CONSTANTS", d.hoist_large_constants)?,
            cpu: crate::cpu::Cpu::from_env()?,
            large_gc_heap: env_flag("GREENT_LARGE_GC_HEAP", d.large_gc_heap)?,
            lazy_wake: env_flag("GREENT_LAZY_WAKE", d.lazy_wake)?,
            shared_structs: env_flag(
                "GREENT_SHARED_STRUCTS",
                tuning.shared_instance && epoch && !(cfg!(feature = "llvm") && env_flag("GREENT_LLVM", d.llvm)?),
            )?,
            max_memory_size: d.max_memory_size,
            configure: None,
        })
    }
}

/// Starts a module that greent precompiled: the magic, then `Analysis`, then
/// Wasmtime's own serialized module.
const PRECOMPILED_MAGIC: &[u8] = b"greent-precompiled\0\x01";

/// What `Program` needs to know of the rewrite, kept with precompiled code.
struct Analysis {
    replaced: usize,
    reusable_instances: bool,
    uses_exceptions: bool,
    defines_memories: bool,
    defines_shared_state: bool,
    uses_gc_types: bool,
    parks: bool,
    defines_gc_types: bool,
    one_gc_store: bool,
}

impl Analysis {
    /// Whether a run shares one GC heap among its threads (docs/17): a shared
    /// instance with GC objects that threads may pass around. The same test as
    /// `finish` makes, without the module.
    fn shares_gc_heap(&self, tuning: &Tuning) -> bool {
        let exceptions_alone = self.uses_exceptions && !self.defines_shared_state;
        tuning.shared_instance
            && !self.defines_memories
            && !exceptions_alone
            && (self.uses_gc_types || self.uses_exceptions)
    }

    /// Whether LLVM would compile most of the module: it leaves functions
    /// with GC types or exceptions to Cranelift (docs/12).
    #[cfg(feature = "cache")]
    fn tierable(&self) -> bool {
        !self.uses_gc_types && !self.defines_gc_types && !self.uses_exceptions
    }

    /// `options` for compiling this module: collecting a shared GC heap stops
    /// threads where frames have stack maps, which a signal does not. With
    /// async preemption the code gets GC safepoint sites that a collection
    /// patches in; else it keeps its epoch checks.
    /// Such a module is compiled without LLVM.
    fn options(&self, options: &Options) -> Options {
        let mut options = options.clone();
        if options.inlining_gc && self.defines_gc_types {
            options.inlining = true;
        }
        options.large_gc_heap &= self.defines_gc_types;
        // LLVM's code has neither safepoint sites nor stack maps, so the
        // shared heap could never be collected: compile with Cranelift.
        if self.shares_gc_heap(&options.tuning) && options.llvm {
            if options.llvm_verbose {
                eprintln!("greent: compiling with Cranelift: the module shares a collected GC heap");
            }
            options.llvm = false;
        }
        if self.shares_gc_heap(&options.tuning) && options.epoch && !options.llvm && options.async_preemption {
            options.tuning.gc_safepoint_sites = true;
        }
        options.tuning.generational_gc &= if self.shares_gc_heap(&options.tuning) {
            options.epoch && !options.llvm
        } else {
            // Each store makes a heap of its own, which cannot free what
            // `externref`s hold.
            self.one_gc_store && options.large_gc_heap
        };
        options
    }

    #[cfg(feature = "compiler")]
    fn of(r: &crate::rewrite::Rewritten) -> Analysis {
        Analysis {
            replaced: r.replaced,
            reusable_instances: r.reusable_instances,
            uses_exceptions: r.uses_exceptions,
            defines_memories: r.defines_memories,
            defines_shared_state: r.defines_shared_state,
            uses_gc_types: r.uses_gc_types,
            parks: r.parks,
            defines_gc_types: r.defines_gc_types,
            one_gc_store: r.one_gc_store,
        }
    }

    #[cfg(feature = "compiler")]
    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&(self.replaced as u64).to_le_bytes());
        out.push(
            u8::from(self.reusable_instances)
                | u8::from(self.uses_exceptions) << 1
                | u8::from(self.defines_memories) << 2
                | u8::from(self.defines_shared_state) << 3
                | u8::from(self.uses_gc_types) << 4
                | u8::from(self.parks) << 5
                | u8::from(self.defines_gc_types) << 6
                | u8::from(self.one_gc_store) << 7,
        );
    }

    fn read(bytes: &[u8]) -> wasmtime::Result<(Analysis, &[u8])> {
        let (head, rest) = bytes.split_at_checked(9).ok_or_else(|| wasmtime::format_err!("truncated precompiled module"))?;
        let replaced = u64::from_le_bytes(head[..8].try_into().expect("8 bytes")) as usize;
        let flags = head[8];
        let analysis = Analysis {
            replaced,
            reusable_instances: flags & 1 != 0,
            uses_exceptions: flags & 2 != 0,
            defines_memories: flags & 4 != 0,
            defines_shared_state: flags & 8 != 0,
            uses_gc_types: flags & 16 != 0,
            parks: flags & 32 != 0,
            defines_gc_types: flags & 64 != 0,
            one_gc_store: flags & 128 != 0,
        };
        Ok((analysis, rest))
    }
}

/// The input as wasm (WAT text too, with the `wat` feature), rewritten.
#[cfg(feature = "compiler")]
fn rewrite_input(wasm: &[u8], shared_structs: bool) -> wasmtime::Result<crate::rewrite::Rewritten> {
    #[cfg(feature = "wat")]
    let wasm = wat::parse_bytes(wasm)?;
    #[allow(unused_mut)]
    let mut rewritten = crate::rewrite::rewrite(&wasm, shared_structs)?;
    #[cfg(feature = "night")]
    if crate::night::wanted(&rewritten.wasm) {
        rewritten.wasm = crate::night::edit(&rewritten.wasm).map_err(|e| wasmtime::Error::msg(format!("{e:#}")))?;
        // Added functions stay in a thread's table.
        rewritten.reusable_instances = false;
        rewritten.parks = false;
    }
    Ok(rewritten)
}

/// The Engine for `options`, as the CLI configures it; may adjust `tuning`
/// (the fixed memory base).
fn engine(options: &Options, tuning: &mut Tuning, target: Option<&str>) -> wasmtime::Result<Engine> {
    let mut config = Config::new();
    // Modules only: with the component model off, a Store does not carry the
    // component bookkeeping (about 400 bytes per thread).
    // Nor the bookkeeping of component concurrency (WASI 0.3), which the
    // `components` feature would otherwise turn on.
    #[cfg(feature = "components")]
    config.wasm_component_model(false).concurrency_support(false);
    // Compiling for another machine (`Program::precompile_for`): that
    // machine's `from_precompiled` checks what only it can (preemption).
    if let Some(target) = target {
        config.target(target)?;
        // Only the host's features are detected; every Apple Silicon CPU has
        // LSE, so its atomics need not fall back to exclusive loops.
        #[cfg(feature = "compiler")]
        if target.starts_with("aarch64-apple-") || target.starts_with("arm64-apple-") {
            // SAFETY: a valid aarch64 flag, and every CPU of this target has it.
            unsafe { config.cranelift_flag_enable("has_lse") };
        }
        if options.llvm {
            wasmtime::bail!("greent compiles with LLVM for the host only; precompile for {target} without it");
        }
    }
    config
        .wasm_threads(true)
        .shared_memory(true)
        .wasm_shared_everything_threads(true)
        .wasm_exceptions(true)
        .collector(wasmtime::Collector::Copying)
        .epoch_interruption(options.epoch);
    config.max_wasm_stack(MAX_WASM_STACK);
    // Each thread's store of a module with exception tags gets a GC heap at
    // instantiation. Wasmtime's default reserves 4 GiB of address space for it,
    // and unmapping that at every thread's exit serializes spawns across
    // workers (TLB shootdowns). Exceptions need little: 1 MiB that may move.
    if !options.large_gc_heap {
        config
            .gc_heap_reservation(GC_HEAP_RESERVATION)
            .gc_heap_guard_size(0)
            .gc_heap_reservation_for_growth(GC_HEAP_RESERVATION)
            .gc_heap_may_move(true);
    }
    // Stage 1 of docs/09: generated code reads the store context, and the
    // mutable globals kept in it, through the pinned register (x21 / r15).
    // Sharing the instance needs the store context in the pinned register.
    if tuning.shared_instance || options.pinned_reg {
        config.pinned_store_context(true);
    }
    // docs/10: no epoch checks in compiled code; the ticker signals the
    // workers instead. Needs the M:N executor.
    if options.async_preemption {
        if target.is_none() && !async_preemption_possible(options.epoch, options.executor) {
            wasmtime::bail!(
                "GREENT_ASYNC_PREEMPTION needs aarch64 or x86_64 (Linux or macOS), epochs and the mn executor"
            );
        }
        config.async_preemption(true);
        config.gc_safepoint_sites(tuning.gc_safepoint_sites);
    }
    config.generational_gc(tuning.generational_gc);
    // Wasmtime's version does not change with greent's patches, which can
    // change how a module is serialized; code compiled by another greent is
    // then refused (or recompiled from the cache) instead of misread.
    #[allow(unused_mut, reason = "the LLVM build appends to it")]
    let mut module_version = format!("greent-{}", env!("GREENT_PATCHES_HASH"));
    // Defined functions compiled by LLVM where possible (docs/12).
    if options.llvm {
        #[cfg(feature = "llvm")]
        {
            config.external_function_compiler(Arc::new(greent_llvm::LlvmCompiler { verbose: options.llvm_verbose }));
            // The guest memory at a fixed address, its base a constant in LLVM's
            // code; the cache keeps that code apart from code without it.
            if options.fixed_memory {
                tuning.fixed_memory_base = runtime::FIXED_MEMORY_BASE;
                greent_llvm::FIXED_MEMORY_BASE.store(runtime::FIXED_MEMORY_BASE as u64, Ordering::Relaxed);
                module_version.push_str(&format!("-fixed-memory-{:#x}", runtime::FIXED_MEMORY_BASE));
            }
        }
        #[cfg(not(feature = "llvm"))]
        wasmtime::bail!("LLVM compilation needs greent built with --features llvm");
    }
    config.module_version(wasmtime::ModuleVersionStrategy::Custom(module_version))?;
    if options.stack_cache {
        let cache = Arc::new(crate::stack_cache::StackCache::default());
        config.with_host_stack(Arc::new(crate::stack_cache::CachedStackCreator(cache)));
    }
    if options.perf_map {
        #[cfg(feature = "perf-map")]
        config.profiler(wasmtime::ProfilingStrategy::PerfMap);
        #[cfg(not(feature = "perf-map"))]
        wasmtime::bail!("a perf map needs greent built with --features perf-map");
    }
    #[cfg(feature = "compiler")]
    if options.inlining {
        config.compiler_inlining(wasmtime::Inlining::Yes);
    }
    #[cfg(feature = "compiler")]
    if options.hoist_large_constants {
        // SAFETY: the setting changes where constants are computed, not what the code does.
        unsafe { config.cranelift_flag_enable("hoist_large_constants") };
    }
    #[cfg(feature = "compiler")]
    options.cpu.configure(&mut config);
    if let Some(hook) = &options.configure {
        (hook.0)(&mut config);
    }
    Engine::new(&config)
}

/// [`Options::configure`]: a function of the Engine's `Config`.
#[derive(Clone)]
pub struct ConfigHook(pub Arc<dyn Fn(&mut Config) + Send + Sync>);

impl std::fmt::Debug for ConfigHook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ConfigHook(..)")
    }
}

/// A module in greent's cache of compiled code (`Options::cache`). It is
/// keyed by the module as given, so a hit skips the rewrite too, and its code
/// is mapped from the file instead of read and decompressed (Wasmtime's
/// cache took 15-27 ms, and the rewrite 27 ms, for a 2.7 MB Go module).
/// As Wasmtime's cache (`files_total_size_soft_limit`).
#[cfg(feature = "cache")]
const CACHE_SIZE_LIMIT: u64 = 512 << 20;

/// A lock older than this is taken to be left by a process that died: LLVM
/// compiles the largest modules greent runs (QuickJS) in seconds of wall time.
#[cfg(feature = "cache")]
const TIER_LOCK_STALE: Duration = Duration::from_secs(600);

#[cfg(feature = "cache")]
struct TierLock(std::path::PathBuf);

#[cfg(feature = "cache")]
impl Drop for TierLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Where greent keeps what it compiled.
#[cfg(feature = "cache")]
pub(crate) fn cache_dir() -> Option<std::path::PathBuf> {
    // `Cache` would start a thread, which greent's own files have no use for.
    static DIR: OnceLock<Option<std::path::PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| Some(wasmtime::CacheConfig::from_file(None).ok()?.directory()?.join("greent-modules"))).clone()
}

#[cfg(feature = "cache")]
struct CachedModule {
    dir: std::path::PathBuf,
    /// The key's hex digits.
    name: String,
}

/// SHA-256 of a guest, by which the cache finds its code.
#[cfg(feature = "cache")]
pub type Digest = [u8; 32];

#[cfg(feature = "cache")]
pub fn digest(wasm: &[u8]) -> Digest {
    use sha2::Digest;
    sha2::Sha256::digest(wasm).into()
}

/// A file changed less than this before it was read may change again within
/// the resolution of its times, and is not remembered.
#[cfg(feature = "cache")]
const FILE_SETTLED: Duration = Duration::from_secs(2);

/// What identifies a file's content without reading it, as git takes it: the
/// file, its size, and when its content and its inode last changed (a
/// program cannot set the latter).
#[cfg(feature = "cache")]
#[derive(PartialEq)]
struct FileStamp([i64; 7]);

#[cfg(feature = "cache")]
impl FileStamp {
    #[cfg(unix)]
    fn of(m: &std::fs::Metadata) -> Option<FileStamp> {
        use std::os::unix::fs::MetadataExt;
        let ids = [m.dev() as i64, m.ino() as i64, m.size() as i64];
        let times = [m.mtime(), m.mtime_nsec(), m.ctime(), m.ctime_nsec()];
        m.is_file().then(|| FileStamp([ids[0], ids[1], ids[2], times[0], times[1], times[2], times[3]]))
    }

    #[cfg(not(unix))]
    fn of(_: &std::fs::Metadata) -> Option<FileStamp> {
        None
    }

    fn settled(&self) -> bool {
        let changed = Duration::from_secs(self.0[3].max(self.0[5]).max(0) as u64);
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .is_ok_and(|now| now > changed + FILE_SETTLED)
    }

    /// Where the file's `KnownFile` is kept.
    fn path(&self) -> Option<std::path::PathBuf> {
        let bytes: Vec<u8> = self.0.iter().flat_map(|n| n.to_le_bytes()).collect();
        let name: String = digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        Some(cache_dir()?.join(format!("{name}.file")))
    }
}

/// What greent remembers of a guest's file, so that a later run finds its
/// code in the cache without reading the file.
#[cfg(feature = "cache")]
pub struct KnownFile {
    digest: Digest,
    /// For the caller: what else it would read the guest for.
    pub note: u8,
}

#[cfg(feature = "cache")]
impl KnownFile {
    /// `None` if the file has changed since it was remembered.
    pub fn find(path: &std::path::Path) -> Option<KnownFile> {
        let bytes = std::fs::read(FileStamp::of(&std::fs::metadata(path).ok()?)?.path()?).ok()?;
        let (&note, digest) = bytes.split_last()?;
        Some(KnownFile { digest: digest.try_into().ok()?, note })
    }
}

/// A guest read from its file.
#[cfg(feature = "cache")]
pub struct GuestFile {
    pub bytes: Vec<u8>,
    /// Where to remember it, unless it is already or may still be changing.
    record: Option<std::path::PathBuf>,
}

#[cfg(feature = "cache")]
impl GuestFile {
    /// `remember` does nothing unless `cache`.
    pub fn read(path: &std::path::Path, cache: bool) -> std::io::Result<GuestFile> {
        use std::io::Read;
        let mut file = std::fs::File::open(path)?;
        let before = file.metadata()?;
        let mut bytes = Vec::new();
        bytes.reserve_exact(before.len() as usize);
        file.read_to_end(&mut bytes)?;
        let after = FileStamp::of(&file.metadata()?);
        let record = FileStamp::of(&before)
            .filter(|stamp| cache && stamp.settled() && after.as_ref() == Some(stamp))
            .and_then(|stamp| stamp.path())
            .filter(|record| !record.exists());
        Ok(GuestFile { bytes, record })
    }

    /// A guest that was compiled from its file.
    pub fn compiled(bytes: Vec<u8>) -> GuestFile {
        GuestFile { bytes, record: None }
    }

    /// For `KnownFile::find`: `digest` is that of what `Program::new` or
    /// `component` is given for this file. Best effort.
    pub fn remember(&self, digest: &Digest, note: u8) {
        let Some(record) = &self.record else { return };
        let mut bytes = digest.to_vec();
        bytes.push(note);
        // Renamed in as in `CachedModule::write`.
        let tmp = record.with_extension(format!("tmp{}", std::process::id()));
        let _ = std::fs::create_dir_all(record.parent().expect("a file in the cache directory"))
            .and_then(|()| std::fs::write(&tmp, bytes))
            .and_then(|()| std::fs::rename(&tmp, record));
    }
}

#[cfg(feature = "cache")]
impl CachedModule {
    fn find(wasm: &[u8], shared_structs: bool) -> Option<CachedModule> {
        Self::of_digest(&digest(wasm), shared_structs)
    }

    /// As `find`, by the module's `digest`.
    fn of_digest(digest: &Digest, shared_structs: bool) -> Option<CachedModule> {
        use sha2::Digest;
        let dir = cache_dir()?;
        let mut key = sha2::Sha256::new();
        key.update(env!("GREENT_SOURCE_HASH"));
        key.update([u8::from(shared_structs)]);
        key.update(digest);
        let name: String = key.finalize().iter().map(|b| format!("{b:02x}")).collect();
        Some(CachedModule { dir, name })
    }

    /// The module's `Analysis`, which decides the engine's configuration.
    fn analysis(&self) -> std::path::PathBuf {
        self.dir.join(format!("{}.analysis", self.name))
    }

    /// The code compiled for `engine`'s configuration, as
    /// `Module::serialize` writes it: one file for each configuration.
    fn code(&self, engine: &Engine) -> std::path::PathBuf {
        use std::hash::{Hash, Hasher};
        let mut config = std::hash::DefaultHasher::new();
        engine.precompile_compatibility_hash().hash(&mut config);
        self.dir.join(format!("{}-{:016x}.cwasm", self.name, config.finish()))
    }

    /// The program, if the cache has it for an engine of these options
    /// (Wasmtime refuses code compiled with another configuration).
    fn load(&self, options: &Options) -> Option<Program> {
        let path = self.analysis();
        let bytes = std::fs::read(&path).ok()?;
        let (analysis, _) = Analysis::read(&bytes).ok()?;
        let options = &analysis.options(options);
        let mut tuning = options.tuning;
        let engine = engine(options, &mut tuning, None).ok()?;
        // SAFETY: greent wrote this file from `Module::serialize`, in the
        // user's own cache directory, as Wasmtime's cache does.
        let code = self.code(&engine);
        let module = unsafe { Module::deserialize_file(&engine, &code) }.ok()?;
        // The time of the last use, by which `trim` removes the oldest. On
        // the analysis: setting it on the mapped code doubled the start.
        let _ = std::fs::File::options().write(true).open(&path).and_then(|f| f.set_modified(std::time::SystemTime::now()));
        Program::finish(options, tuning, engine, module, analysis).ok()
    }

    /// As `load`, for a component.
    #[cfg(feature = "components")]
    fn load_component(&self, engine: &Engine) -> Option<wasmtime::component::Component> {
        // SAFETY: as in `load`. A component's bytes are never a module's, so
        // the key is not either.
        let component = unsafe { wasmtime::component::Component::deserialize_file(engine, &self.code(engine)) }.ok()?;
        // As in `load`. A component has no analysis: the file is empty.
        let _ = std::fs::File::options()
            .write(true)
            .open(self.analysis())
            .and_then(|f| f.set_modified(std::time::SystemTime::now()));
        Some(component)
    }

    /// Marks a module that `Program::tier_up` could not compile with LLVM.
    fn declined(&self) -> std::path::PathBuf {
        self.dir.join(format!("{}.notier", self.name))
    }

    /// Held while a process compiles the module with LLVM.
    fn tier_lock(&self) -> std::path::PathBuf {
        self.dir.join(format!("{}.tier", self.name))
    }

    /// Whether LLVM's code is still wanted: not declined, and no process
    /// compiling it (or one that has held the lock too long to be alive).
    fn tier_wanted(&self) -> bool {
        if self.declined().exists() {
            return false;
        }
        match std::fs::metadata(self.tier_lock()).and_then(|m| m.modified()) {
            Ok(at) => at.elapsed().is_ok_and(|age| age > TIER_LOCK_STALE),
            Err(_) => true,
        }
    }

    /// The lock of `tier_lock`, removed when dropped; `None` if another
    /// process holds it.
    fn lock_tier(&self) -> Option<TierLock> {
        let path = self.tier_lock();
        std::fs::create_dir_all(&self.dir).ok()?;
        let create = || std::fs::File::options().write(true).create_new(true).open(&path);
        match create() {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && self.tier_wanted() => {
                std::fs::remove_file(&path).ok()?;
                create().ok()?;
            }
            Err(_) => return None,
        }
        Some(TierLock(path))
    }

    /// Best effort: a run goes on without the cache.
    fn store(&self, analysis: &Analysis, module: &Module) {
        let Ok(code) = module.serialize() else { return };
        let mut meta = Vec::new();
        analysis.write(&mut meta);
        self.write(&meta, &self.code(module.engine()), &code);
    }

    fn write(&self, analysis: &[u8], path: &std::path::Path, code: &[u8]) {
        let write = |path: &std::path::Path, bytes: &[u8]| {
            // Another process may read the file meanwhile: rename a whole one in.
            let tmp = path.with_extension(format!("tmp{}", std::process::id()));
            std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, path))
        };
        let _ = std::fs::create_dir_all(&self.dir)
            .and_then(|()| write(&self.analysis(), analysis))
            .and_then(|()| write(path, code));
        self.trim();
    }

    /// Past `CACHE_SIZE_LIMIT`, removes the modules used longest ago (by
    /// their analysis's time, which `load` sets) down to three quarters of it.
    fn trim(&self) {
        trim_cache(&self.dir, CACHE_SIZE_LIMIT);
    }
}

/// `Component::new`, with greent's cache of compiled code as modules have
/// (`GREENT_CACHE=false` turns it off).
#[cfg(feature = "components")]
pub fn component(engine: &Engine, bytes: &[u8]) -> wasmtime::Result<wasmtime::component::Component> {
    #[cfg(feature = "cache")]
    if env_flag("GREENT_CACHE", true)? {
        return component_with_digest(engine, bytes, &digest(bytes));
    }
    wasmtime::component::Component::new(engine, bytes)
}

/// `component` with the cache, for a caller that has the digest of `bytes`.
#[cfg(all(feature = "components", feature = "cache"))]
pub fn component_with_digest(
    engine: &Engine,
    bytes: &[u8],
    digest: &Digest,
) -> wasmtime::Result<wasmtime::component::Component> {
    use wasmtime::component::Component;
    let Some(cached) = CachedModule::of_digest(digest, false) else { return Component::new(engine, bytes) };
    if let Some(component) = cached.load_component(engine) {
        return Ok(component);
    }
    let component = Component::new(engine, bytes)?;
    if let Ok(code) = component.serialize() {
        cached.write(&[], &cached.code(engine), &code);
    }
    Ok(component)
}

/// The component of a file that has not changed, if the cache has its code
/// for `engine`.
#[cfg(all(feature = "components", feature = "cache"))]
pub fn known_component(engine: &Engine, file: &KnownFile) -> Option<wasmtime::component::Component> {
    if !env_flag("GREENT_CACHE", true).ok()? {
        return None;
    }
    CachedModule::of_digest(&file.digest, false)?.load_component(engine)
}

#[cfg(feature = "cache")]
fn trim_cache(dir: &std::path::Path, limit: u64) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    // A module's key: its analysis is `<key>.analysis`, and its code for
    // each configuration `<key>-<configuration>.cwasm`.
    let mut modules: std::collections::HashMap<String, (std::time::SystemTime, u64, Vec<std::path::PathBuf>)> =
        std::collections::HashMap::new();
    let mut total = 0;
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        let path = entry.path();
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else { continue };
        let key = stem.split('-').next().unwrap_or(stem).to_string();
        let module = modules.entry(key).or_insert((std::time::UNIX_EPOCH, 0, Vec::new()));
        match path.extension().and_then(|e| e.to_str()) {
            // `tsc`: a module compiled from TypeScript (`typed_ts.rs`).
            Some("analysis" | "tsc" | "file") => module.0 = meta.modified().unwrap_or(std::time::UNIX_EPOCH),
            Some("cwasm" | "notier") => {}
            _ => continue,
        }
        total += meta.len();
        module.1 += meta.len();
        module.2.push(path);
    }
    if total <= limit {
        return;
    }
    let mut modules: Vec<_> = modules.into_values().collect();
    modules.sort_by_key(|m| m.0);
    for (_, len, paths) in modules {
        if total <= limit / 4 * 3 {
            break;
        }
        for path in paths {
            let _ = std::fs::remove_file(path);
        }
        total -= len;
    }
}

#[cfg(all(test, feature = "cache"))]
mod cache_tests {
    #[test]
    fn trimming_removes_the_code_used_longest_ago_and_its_analysis() {
        let dir = std::env::temp_dir().join(format!("greent-cache-trim-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let day = std::time::Duration::from_secs(86400);
        let now = std::time::SystemTime::now();
        // a: oldest, b: newer, c: newest; 400 bytes each against a limit of 1000.
        for (i, key) in ["a", "b", "c"].iter().enumerate() {
            std::fs::write(dir.join(format!("{key}-0.cwasm")), [0u8; 400]).unwrap();
            let analysis = dir.join(format!("{key}.analysis"));
            std::fs::write(&analysis, [0u8; 9]).unwrap();
            let f = std::fs::File::options().write(true).open(&analysis).unwrap();
            f.set_modified(now - day * (3 - i as u32)).unwrap();
        }
        super::trim_cache(&dir, 1000);
        let mut left: Vec<String> =
            std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        std::fs::remove_dir_all(&dir).unwrap();
        // 1227 > 1000: down to 750, so a and b go.
        assert_eq!(left, ["c-0.cwasm", "c.analysis"]);
    }
}

/// The least size of a module that starts on quickly compiled code
/// (`Options::quick_start`). Smaller ones compile in some tens of
/// milliseconds, which compiling twice does not make up for.
#[cfg(feature = "compiler")]
const QUICK_START_SIZE: usize = 64 << 10;

/// A compiled module with its Engine, ready to [`run`] (several times, also
/// at once). Holds the threads that tick preemption and, once a run needs
/// it, the M:N executor; the executor's worker threads are not stopped when
/// the `Program` is dropped (the ticker is).
///
/// Each run leaks its shared state, including the guest's memory and the
/// instances kept for reuse: run many times in one process, the memory the
/// guest touched adds up (docs/16, limitations).
pub struct Program {
    engine: Engine,
    module: Module,
    tuning: Tuning,
    options: Options,
    rewritten_atomics: usize,
    /// LLVM would compile most of the module (`Analysis::tierable`).
    #[cfg(feature = "cache")]
    tierable: bool,
    /// Running Cranelift's code while LLVM's is not cached (`Options::tier`).
    tier_pending: bool,
    /// Started on quickly compiled code (`Options::quick_start`).
    quick: Option<Arc<Vec<u8>>>,
    ticking: Arc<AtomicBool>,
    executor: OnceLock<Arc<Executor>>,
}

impl Program {
    /// Rewrites the module's atomics (`rewrite`), configures the Engine as
    /// the CLI does, compiles the module and installs signal preemption.
    /// `wasm` may also be WAT text.
    #[cfg(feature = "compiler")]
    pub fn new(options: &Options, wasm: &[u8]) -> wasmtime::Result<Program> {
        #[cfg(feature = "cache")]
        return Self::with_digest(options, wasm, options.cache.then(|| digest(wasm)).as_ref());
        #[cfg(not(feature = "cache"))]
        Self::compile(options, wasm, |_, _| ())
    }

    /// `new`, for a caller that has the digest of `wasm`; `None` does not
    /// use the cache.
    #[cfg(all(feature = "compiler", feature = "cache"))]
    pub fn with_digest(options: &Options, wasm: &[u8], digest: Option<&Digest>) -> wasmtime::Result<Program> {
        let digest = digest.filter(|_| options.cache);
        let tiered = if let Some(digest) = digest
            && options.tier
            && !options.llvm
        {
            let tiered = options.tiered();
            let cached = CachedModule::of_digest(digest, tiered.shared_structs);
            if let Some(program) = cached.as_ref().and_then(|c| c.load(&tiered)) {
                return Ok(program);
            }
            cached
        } else {
            None
        };
        let shared_structs = options.shared_structs && options.tuning.shared_instance;
        let cached = digest.and_then(|d| CachedModule::of_digest(d, shared_structs));
        let mut program = match cached.as_ref().and_then(|c| c.load(options)) {
            Some(program) => program,
            None => Self::compile(options, wasm, |analysis, module| {
                if let Some(c) = &cached {
                    c.store(analysis, module);
                }
            })?,
        };
        program.tier_pending = program.tierable && tiered.is_some_and(|c| c.tier_wanted());
        Ok(program)
    }

    #[cfg(feature = "compiler")]
    fn compile(
        options: &Options,
        wasm: &[u8],
        compiled: impl FnOnce(&Analysis, &Module),
    ) -> wasmtime::Result<Program> {
        let shared_structs = options.shared_structs && options.tuning.shared_instance;
        let rewritten = rewrite_input(wasm, shared_structs)?;
        let analysis = Analysis::of(&rewritten);
        let options = &analysis.options(options);
        let mut tuning = options.tuning;
        let engine = engine(options, &mut tuning, None)?;
        if options.quick_start
            && options.inlining_gc
            && options.async_preemption
            && analysis.defines_gc_types
            && !options.llvm
            && rewritten.wasm.len() >= QUICK_START_SIZE
            && cfg!(all(unix, any(target_arch = "aarch64", target_arch = "x86_64")))
        {
            let quick = Module::new_quick(&engine, &rewritten.wasm)?;
            let wasm = Arc::new(rewritten.wasm.to_vec());
            let mut program = Self::finish(options, tuning, engine, quick, analysis)?;
            program.quick = Some(wasm);
            return Ok(program);
        }
        let module = Module::new(&engine, &rewritten.wasm)?;
        compiled(&analysis, &module);
        Self::finish(options, tuning, engine, module, analysis)
    }

    /// The program of a file that has not changed, if the cache has its
    /// code. Otherwise `None`, and [`new`](Self::new) is the way.
    #[cfg(feature = "cache")]
    pub fn from_known(options: &Options, file: &KnownFile) -> Option<Program> {
        if !options.cache {
            return None;
        }
        let mut tiered = None;
        if options.tier && !options.llvm {
            let options = options.tiered();
            let cached = CachedModule::of_digest(&file.digest, options.shared_structs)?;
            if let Some(program) = cached.load(&options) {
                return Some(program);
            }
            tiered = Some(cached);
        }
        let shared_structs = options.shared_structs && options.tuning.shared_instance;
        let mut program = CachedModule::of_digest(&file.digest, shared_structs)?.load(options)?;
        program.tier_pending = program.tierable && tiered.is_some_and(|c| c.tier_wanted());
        Some(program)
    }

    /// Compiles `wasm` with LLVM into the cache, where [`new`](Self::new)
    /// with `Options::tier` finds it; the CLI runs this in a process of its
    /// own (`greent __tier`) while the program runs on Cranelift's code.
    /// Does nothing if another process is at it. A module LLVM cannot
    /// compile is marked, so that it is not tried again.
    #[cfg(feature = "cache")]
    pub fn tier_up(options: &Options, wasm: &[u8]) -> wasmtime::Result<()> {
        let tiered = options.tiered();
        let cached = CachedModule::find(wasm, tiered.shared_structs)
            .ok_or_else(|| wasmtime::format_err!("no cache directory"))?;
        let Some(_lock) = cached.lock_tier() else { return Ok(()) };
        // Compiled by another run's process since this one was started.
        if cached.load(&tiered).is_some() {
            return Ok(());
        }
        let compiled = (|| {
            let rewritten = rewrite_input(wasm, tiered.shared_structs)?;
            let analysis = Analysis::of(&rewritten);
            let options = &analysis.options(&tiered);
            if !options.llvm || !analysis.tierable() {
                wasmtime::bail!("LLVM would compile little of this module");
            }
            let mut tuning = options.tuning;
            let engine = engine(options, &mut tuning, None)?;
            let module = Module::new(&engine, &rewritten.wasm)?;
            Ok((analysis, module))
        })();
        match compiled {
            Ok((analysis, module)) => cached.store(&analysis, &module),
            Err(e) => {
                let _ = std::fs::write(cached.declined(), format!("{e:#}\n"));
                return Err(e);
            }
        }
        Ok(())
    }

    /// The program starts on quickly compiled code, and its usual code is not
    /// in the cache (`Options::quick_start`).
    pub fn started_quickly(&self) -> bool {
        self.quick.is_some()
    }

    /// Compiles `wasm` into the cache for the next run, if it is not there
    /// and no other process is doing so for any module: many programs run one
    /// after another would leave as many processes compiling.
    #[cfg(feature = "cache")]
    pub fn compile_for_next_run(options: &Options, wasm: &[u8]) -> wasmtime::Result<()> {
        let dir = cache_dir().ok_or_else(|| wasmtime::format_err!("no cache directory"))?;
        std::fs::create_dir_all(&dir)?;
        let lock = std::fs::File::options().create(true).append(true).open(dir.join("compile.lock"))?;
        if lock.try_lock().is_ok() {
            Self::new(&Options { quick_start: false, ..options.clone() }, wasm)?;
        }
        Ok(())
    }

    /// The module runs on Cranelift's code while LLVM's is not in the cache
    /// yet: start [`tier_up`](Self::tier_up) (`Options::tier`).
    pub fn tier_pending(&self) -> bool {
        self.tier_pending
    }

    /// Compiles `wasm` (rewritten as [`new`](Self::new) does) for
    /// [`from_precompiled`](Self::from_precompiled) with the same `options`,
    /// for instance in a build step that ships the result.
    #[cfg(feature = "compiler")]
    pub fn precompile(options: &Options, wasm: &[u8]) -> wasmtime::Result<Vec<u8>> {
        Self::precompile_inner(options, wasm, None)
    }

    /// [`precompile`](Self::precompile) for another machine: `target` is a
    /// target triple such as `x86_64-unknown-linux-gnu` or
    /// `aarch64-apple-darwin` (Cranelift; not with `Options::llvm`). Load the
    /// result there with the same `options`. Another architecture than the
    /// host's needs the `cross` feature. Only Apple Silicon targets assume a
    /// CPU feature (LSE atomics); others get the architecture's baseline.
    #[cfg(feature = "compiler")]
    pub fn precompile_for(options: &Options, wasm: &[u8], target: &str) -> wasmtime::Result<Vec<u8>> {
        Self::precompile_inner(options, wasm, Some(target))
    }

    #[cfg(feature = "compiler")]
    fn precompile_inner(options: &Options, wasm: &[u8], target: Option<&str>) -> wasmtime::Result<Vec<u8>> {
        let rewritten = rewrite_input(wasm, options.shared_structs && options.tuning.shared_instance)?;
        let analysis = Analysis::of(&rewritten);
        let mut options = analysis.options(options);
        // The code may run on another CPU than this one.
        if options.cpu == crate::cpu::Cpu::Host {
            options.cpu = crate::cpu::Cpu::Generic;
        }
        let options = &options;
        let mut tuning = options.tuning;
        let code = engine(options, &mut tuning, target)?.precompile_module(&rewritten.wasm)?;
        let mut out = PRECOMPILED_MAGIC.to_vec();
        analysis.write(&mut out);
        out.extend_from_slice(&code);
        Ok(out)
    }

    /// A program from [`precompile`](Self::precompile)'s output, without
    /// compiling (no `compiler` feature needed). Wasmtime refuses code built
    /// with an incompatible configuration.
    ///
    /// # Safety
    ///
    /// As [`Module::deserialize`]: `bytes` must come from `precompile` (with
    /// the same greent and options), not from an untrusted source, since the
    /// machine code in it runs as is.
    pub unsafe fn from_precompiled(options: &Options, bytes: &[u8]) -> wasmtime::Result<Program> {
        let rest = bytes
            .strip_prefix(PRECOMPILED_MAGIC)
            .ok_or_else(|| wasmtime::format_err!("not a module precompiled by this greent"))?;
        let (analysis, code) = Analysis::read(rest)?;
        let options = &analysis.options(options);
        let mut tuning = options.tuning;
        let engine = engine(options, &mut tuning, None)?;
        // SAFETY: per this function's contract.
        let module = unsafe { Module::deserialize(&engine, code)? };
        Self::finish(options, tuning, engine, module, analysis)
    }

    fn finish(
        options: &Options,
        mut tuning: Tuning,
        engine: Engine,
        module: Module,
        rewritten: Analysis,
    ) -> wasmtime::Result<Program> {
        #[cfg(unix)]
        if options.async_preemption {
            crate::preempt::install(module.function_body_ranges())?;
            // The signal handler keeps telling wasm code by these addresses.
            std::mem::forget(module.clone());
        }
        // A shared instance resets a reused thread's state (`reset_shared_module`);
        // an instance per thread cannot, so it is reused only when nothing carries over.
        let reuse_needs_reset = !rewritten.reusable_instances;
        // An exception object lives in a store's GC heap. With a shared
        // instance, every store of a run then shares one GC heap, collected by
        // stopping every thread at epoch checks instead of async preemption
        // (docs/17); only a module with shared state needs that.
        if tuning.shared_instance && rewritten.uses_exceptions && !rewritten.defines_shared_state {
            tuning.shared_instance = false;
        }
        // A memory the module defines is each instance's own (wasi-threads);
        // with one instance shared by every thread, the threads would share it.
        if tuning.shared_instance && rewritten.defines_memories {
            tuning.shared_instance = false;
        }
        if tuning.shared_instance
            && let Err(why) = module.check_shareable_instance()
        {
            eprintln!("greent: not sharing the instance between threads: {why}");
            tuning.shared_instance = false;
        }
        // docs/17: a shared global or table is one for every thread, which an
        // instance per thread would copy.
        if rewritten.defines_shared_state && !tuning.shared_instance {
            wasmtime::bail!(
                "the module defines shared globals or tables, which need one instance shared by every thread, \
                 and this module cannot share its instance (it defines a memory, \
                 or the shared instance is turned off)"
            );
        }
        // docs/17, stage 2b: collected by stopping every thread at an epoch
        // check or a GC safepoint site (or a call out of wasm), where frames
        // have stack maps.
        tuning.collect_shared_gc_heap = tuning.shared_instance
            && module.needs_gc_heap()
            && options.epoch
            && (!options.async_preemption || module.has_gc_safepoints())
            && !options.llvm;
        if reuse_needs_reset && !tuning.shared_instance {
            tuning.reuse_instances = false;
        }
        // The thread loop puts the per-thread globals back itself (`parks`).
        if !rewritten.parks || !tuning.reuse_instances {
            tuning.park_threads = false;
        }

        let ticking = Arc::new(AtomicBool::new(true));
        {
            let (engine, ticking, tick) = (engine.clone(), ticking.clone(), options.tick);
            std::thread::Builder::new().name("greent-epoch".into()).spawn(move || {
                while ticking.load(Ordering::Relaxed) {
                    std::thread::sleep(tick);
                    engine.increment_epoch();
                }
            })?;
        }
        Ok(Program {
            engine,
            module,
            tuning,
            options: options.clone(),
            rewritten_atomics: rewritten.replaced,
            #[cfg(feature = "cache")]
            tierable: rewritten.tierable(),
            tier_pending: false,
            quick: None,
            ticking,
            executor: OnceLock::new(),
        })
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    pub fn module(&self) -> &Module {
        &self.module
    }

    pub fn options(&self) -> &Options {
        &self.options
    }

    /// The scheduler knobs after `new` adjusted them to the module (no
    /// shared instance with exception tags, no instance reuse without a reset).
    pub fn tuning(&self) -> Tuning {
        self.tuning
    }

    /// The tuning a run on `executor` uses: releasing guest stacks needs
    /// the M:N executor with compaction.
    pub fn run_tuning(&self, executor: ExecutorKind) -> Tuning {
        let release = executor == ExecutorKind::Mn && self.tuning.release_guest_stacks && self.options.compact.is_some();
        Tuning { release_guest_stacks: release, ..self.tuning }
    }

    /// How many atomic instructions `rewrite` replaced with host calls.
    pub fn rewritten_atomics(&self) -> usize {
        self.rewritten_atomics
    }

    /// An executor for a run of this program. Its threads start with the
    /// guest's first thread, and with them the one that preempts green threads
    /// running wasm with signals, if the program uses that, until the
    /// `Program` is dropped.
    pub fn new_executor(&self) -> Arc<Executor> {
        let preempt = cfg!(unix) && self.options.async_preemption;
        let lazy_wake = self.options.lazy_wake;
        let (ticking, tick) = (self.ticking.clone(), self.options.tick);
        let on_start = move |ex: Arc<Executor>| {
            if lazy_wake {
                ex.defer_wakes();
            }
            let _ = std::thread::Builder::new().name("greent-preempt".into()).spawn(move || {
                while ticking.load(Ordering::Relaxed) {
                    std::thread::sleep(tick);
                    #[cfg(unix)]
                    if preempt {
                        ex.preempt_running();
                    }
                    ex.tick();
                }
            });
        };
        let on_start = (preempt || lazy_wake).then(|| Box::new(on_start) as OnStart);
        let ex = Executor::on_demand(self.options.workers, self.options.compact, on_start);
        #[cfg(all(unix, feature = "compiler"))]
        if let Some(wasm) = &self.quick {
            let (wasm, module, ticking) = (wasm.clone(), self.module.clone(), self.ticking.clone());
            let weak = Arc::downgrade(&ex);
            let follow = move || {
                // The program runs without the other code too, only slower.
                let _ = crate::hot::follow(&module, &wasm, &weak, &ticking);
            };
            let _ = std::thread::Builder::new().name("greent-compile".into()).spawn(follow);
        }
        ex
    }

    /// The M:N executor `run` uses, created with the first run.
    fn executor(&self) -> wasmtime::Result<&Arc<Executor>> {
        if self.options.executor != ExecutorKind::Mn {
            wasmtime::bail!("embed::run needs the mn executor");
        }
        Ok(self.executor.get_or_init(|| self.new_executor()))
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        self.ticking.store(false, Ordering::Relaxed);
        if let Some(ex) = self.executor.get() {
            ex.shutdown();
        }
    }
}

/// The embedder's side of a run: host functions and a state per thread.
pub trait Embedder: Send + Sync + 'static {
    /// The embedder's state for one guest thread, reached from host
    /// functions with [`Host::thread`].
    type Thread: Send + 'static;

    /// Defines the embedder's host functions. Called after greent's own
    /// (WASI, wasi-threads, `ayu:*`), which these may shadow.
    fn link(&self, linker: &mut Linker<Host>) -> wasmtime::Result<()>;

    /// Called once the run is set up, before the entry starts: the handle
    /// stops the run or calls into it from other OS threads.
    fn started(&self, _run: &RunHandle) {}

    /// Inside `parent`'s `wasi.thread-spawn` call: the new thread's state.
    /// `start_arg` is the guest's argument to `thread-spawn` (what
    /// `wasi_thread_start` gets). `None` makes the spawn fail (it returns -1
    /// to the guest).
    fn spawn(&self, parent: &mut Self::Thread, tid: i32, start_arg: i32) -> Option<Self::Thread>;

    /// A spawned thread trapped (not on `proc_exit` or a stop); `trap` has
    /// the error, the thread's `start_arg` and its instance's exported
    /// globals. `Exit` ends the run with the error, stopping the other
    /// threads; `Continue` ends only this thread.
    fn thread_trapped(&self, _thread: &mut Self::Thread, _trap: &Trapped<'_>) -> OnTrap {
        OnTrap::Exit
    }

    /// A new instance, before it runs anything: set its exported globals
    /// (for instance a mode chosen when the run starts). Called for the main
    /// thread, for aside calls, and for spawned threads with an instance of
    /// their own (also a reused one, after its globals were reset); not for
    /// threads on a shared instance. An error fails that thread.
    fn instantiated(&self, _thread: &mut Self::Thread, _globals: &mut InstanceGlobals<'_>) -> wasmtime::Result<()> {
        Ok(())
    }

    /// A spawned thread has ended (returned, trapped, or stopped).
    fn thread_done(&self, _thread: Self::Thread) {}
}

/// `Embedder` with its thread type erased.
struct Adapter<E>(Arc<E>);

fn state<T: 'static>(t: &mut (dyn std::any::Any + Send)) -> &mut T {
    t.downcast_mut::<T>().expect("a thread's state has the embedder's thread type")
}

impl<E: Embedder> ThreadHooks for Adapter<E> {
    fn link(&self, linker: &mut Linker<Host>) -> wasmtime::Result<()> {
        self.0.link(linker)
    }

    fn started(&self, run: RunHandle) {
        self.0.started(&run);
    }

    fn spawn(&self, parent: &mut (dyn std::any::Any + Send), tid: i32, start_arg: i32) -> Option<ThreadState> {
        let child = self.0.spawn(state::<E::Thread>(parent), tid, start_arg)?;
        Some(Box::new(child))
    }

    fn trapped(&self, thread: &mut (dyn std::any::Any + Send), trap: &Trapped<'_>) -> OnTrap {
        self.0.thread_trapped(state::<E::Thread>(thread), trap)
    }

    fn instantiated(&self, thread: &mut (dyn std::any::Any + Send), globals: &mut InstanceGlobals<'_>) -> wasmtime::Result<()> {
        self.0.instantiated(state::<E::Thread>(thread), globals)
    }

    fn done(&self, thread: ThreadState) {
        if let Ok(t) = thread.downcast::<E::Thread>() {
            self.0.thread_done(*t);
        }
    }
}

/// Why a run ended.
#[derive(Debug)]
pub enum End {
    /// The entry returned (other threads may still run; see [`run`]).
    Returned,
    /// A thread called `proc_exit` with this status.
    Exit(i32),
    /// The main thread trapped, or a spawned thread did and `thread_trapped`
    /// said `Exit`.
    Trap(wasmtime::Error),
    /// [`RunHandle::stop`] was called.
    Stopped,
}

pub struct Outcome<T> {
    /// The entry's results; empty unless it returned.
    pub results: Vec<Val>,
    /// The main thread's state, back from the run.
    pub main: T,
    pub end: End,
    /// With [`End::Trap`]: the exported globals of the instance that trapped
    /// (the main thread's, or the spawned thread's that ended the run).
    pub trap_globals: Globals,
    /// The run, for stopping threads still running after the entry returned.
    pub run: RunHandle,
}

/// Runs the export `entry` with `args` on a new instance, as the main thread
/// (tid 0) with the state `main`, and returns when:
/// - the entry returns ([`End::Returned`]); spawned threads that still run go
///   on until they end or `outcome.run.stop()` is called;
/// - a thread calls `proc_exit` ([`End::Exit`]) or traps with `Exit`
///   ([`End::Trap`]): the other threads are stopped;
/// - the run is stopped ([`End::Stopped`]).
///
/// In every case `run` returns only once the main thread has ended. Must not be
/// called from one of the program's own green threads.
pub fn run<E: Embedder>(
    program: &Program,
    embedder: Arc<E>,
    main: E::Thread,
    wasi: WasiCtxBuilder,
    entry: &str,
    args: &[Val],
) -> wasmtime::Result<Outcome<E::Thread>> {
    match program.module.get_export(entry) {
        Some(wasmtime::ExternType::Func(_)) => {}
        _ => wasmtime::bail!("the module exports no function `{entry}`"),
    }
    let ex = program.executor()?;
    let embedding = Embedding {
        hooks: Arc::new(Adapter(embedder)),
        main: Box::new(main),
        entry: entry.to_string(),
        args: args.to_vec(),
        async_preemption: program.options.async_preemption,
        tick: program.options.tick,
    };
    let backend = runtime::Backend::Mn(ex.clone());
    let tuning = program.run_tuning(ExecutorKind::Mn);
    let end = ex.block_on(runtime::run_embedded(
        program.engine.clone(),
        program.module.clone(),
        &wasi,
        tuning,
        program.options.max_memory_size,
        backend,
        embedding,
    ))?;
    let main = end
        .main
        .expect("the main thread's state comes back")
        .downcast::<E::Thread>()
        .map(|b| *b)
        .unwrap_or_else(|_| panic!("the main thread's state has the embedder's thread type"));
    let end_reason = match end.ending {
        Ending::Returned => End::Returned,
        Ending::Exit(code) => End::Exit(code),
        Ending::Stopped => End::Stopped,
        Ending::Trap => End::Trap(end.trap.unwrap_or_else(|| wasmtime::Error::msg("a guest thread trapped"))),
    };
    Ok(Outcome { results: end.results, main, end: end_reason, trap_globals: end.trap_globals, run: end.run })
}

/// Suspends only the calling green thread until `fut` completes; its worker
/// runs other green threads meanwhile. Fails with [`Stopped`] if the run is
/// stopped first.
pub fn block_on<F: Future + Send>(caller: &mut Caller<'_, Host>, fut: F) -> wasmtime::Result<F::Output> {
    runtime::block_on_stoppable(caller, fut)
}

/// Runs `f`, part of a host function, with the calling green thread counted
/// as stopped for collections of the shared GC heap, which then need not wait
/// for it (WASI calls already run so). `f` must not call into wasm or touch
/// GC objects; it may [`block_on`] and [`blocking`].
pub fn outside_wasm<R>(caller: &mut Caller<'_, Host>, f: impl FnOnce(&mut Caller<'_, Host>) -> R) -> R {
    runtime::outside_wasm(caller, f)
}

/// Suspends the calling green thread until `fd` may be ready to read (or,
/// with `write`, to write): true. False once `timeout` has passed. Make `fd`
/// non-blocking, try the operation first, and wait only on `WouldBlock`: true
/// can still be followed by `WouldBlock` (wait again). Call [`forget`] before
/// closing a descriptor that was waited on. If the run is stopped meanwhile,
/// the green thread traps with [`Stopped`].
pub fn wait_ready(
    caller: &mut Caller<'_, Host>,
    fd: std::os::fd::RawFd,
    write: bool,
    timeout: Option<Duration>,
) -> wasmtime::Result<bool> {
    let sleep = timeout.map(|d| crate::timer::sleep_until(Instant::now() + d));
    block_on(caller, WaitReady { ready: greent_wasi::reactor::ready(fd, write), sleep })
}

/// Drops the readiness registration of `fd`; call it before closing a
/// descriptor passed to [`wait_ready`].
pub fn forget(fd: std::os::fd::RawFd) {
    greent_wasi::reactor::forget(fd)
}

struct WaitReady {
    ready: greent_wasi::reactor::Ready,
    sleep: Option<crate::timer::Sleep>,
}

impl Future for WaitReady {
    type Output = bool;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<bool> {
        // The deadline first: `Ready` completes on any poll after it
        // registered, so a wake by the timer would otherwise read as ready.
        if let Some(sleep) = &mut self.sleep
            && Pin::new(sleep).poll(cx).is_ready()
        {
            return Poll::Ready(false);
        }
        Pin::new(&mut self.ready).poll(cx).map(|()| true)
    }
}

/// Runs `f` on a pool of OS threads and suspends the calling green thread
/// until it returns. If the run is stopped meanwhile, the green thread traps
/// with [`Stopped`] at once and `f` runs on to its end, its result dropped.
pub fn blocking<R: Send + 'static>(
    caller: &mut Caller<'_, Host>,
    f: impl FnOnce() -> R + Send + 'static,
) -> wasmtime::Result<R> {
    block_on(caller, greent_wasi::blocking::run(f))
}

/// [`blocking`] for an `f` that usually takes well under a millisecond, such as
/// a read of a regular file: runs it on the worker itself, which saves handing
/// it to another thread and the result back. Other green threads run on the
/// other workers meanwhile. Goes to the pool as [`blocking`] does when no other
/// worker would be left, and for the next calls after one that took a
/// millisecond or more. A stopped run traps only once an `f` on the worker has
/// returned.
pub fn blocking_briefly<R: Send + 'static>(
    caller: &mut Caller<'_, Host>,
    f: impl FnOnce() -> R + Send + 'static,
) -> wasmtime::Result<R> {
    match outside_wasm(caller, |_| crate::executor::in_place(f)) {
        Ok(r) => Ok(r),
        Err(f) => blocking(caller, f),
    }
}
