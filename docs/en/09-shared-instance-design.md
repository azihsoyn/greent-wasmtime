# Design: one Instance shared by every thread (2026-12-02)

## Goal

The same shape as Go's goroutines: one runtime (Store and Instance) per process, which any OS thread can run at the same time. Each thread keeps only a small execution context and its stacks.

Today greent creates a Store and an Instance for every wasm thread. On Linux an idle connection in the C10K echo costs 14.4 KB, and about 5 KB of that is the Store and the Instance (Store 1.3 KB, Instance and VMContext 1.8 KB, module registry 0.7 KB, the Instance that imports the shared memory 0.7 KB). The plan is to replace them with an execution context of a few hundred bytes per thread.

Expected:

- About 9 KB per idle connection on Linux instead of 14.4 KB (native: 12.0 KB)
- Faster spawns, since a new thread does not instantiate the module
- Parallelism as today: any thread may run on any worker

## What stands in the way (investigation)

We read the Wasmtime source in three parts: code generation, the runtime, and host calls and fibers.

1. **Generated code reaches all per-thread state through the vmctx.**
   - Each function prologue reads the stack limit through `vmctx → store_context → stack_limit`.
   - Calls into host functions and builtins write `last_wasm_exit_*` and `last_wasm_entry_*`.
   - The epoch deadline is read from `store_context`.
   - Mutable globals such as `__stack_pointer` are plain loads and stores at fixed offsets in the vmctx.
   - There is one vmctx per Instance and one `store_context` per Store.
2. **The runtime creates a `&mut` to the whole Store on every host call and builtin call.** `Instance::enter_host_from_wasm` turns the raw pointer reached from the vmctx into `&mut dyn VMStore`, and `Caller` is built from it.
3. **Fiber switches multiplex one slot per Store over time.** The stack limit, the trap return points and the suspended fiber's state (`AsyncState`) are swapped in on every resume. Component-model threads also take turns inside one Store; they never run at the same time.
4. **Shared state that is written while running is rare.**
   - Growing and writing tables (`table.grow`, `table.set`, `table.fill`)
   - `data.drop` and `elem.drop`
   - Lazy initialisation of function references (`VMFuncRef`)
   - Fuel, GC and component state (greent uses none of them)

## The new design

### A per-thread execution context (ThreadCtx)

Each thread gets one structure holding:

- The execution state that lives in `VMStoreContext` today: `stack_limit`, `epoch_deadline`, `last_wasm_exit_trampoline_fp`, `last_wasm_exit_pc`, `last_wasm_entry_fp`, `last_wasm_entry_sp`, `last_wasm_entry_trap_handler`, `stack_chain`, `async_guard_range`
- The mutable globals (`__stack_pointer` and `__tls_base` in wasi-threads modules)
- The suspended fiber's state (today's `AsyncState`)
- greent's per-thread data (`Waiter`, `LocalStats`)

A **pinned register** (x21 on aarch64, r15 on x86_64; Cranelift's `enable_pinned_reg`) points at the ThreadCtx, the way Go keeps the current goroutine in a dedicated register.

### Code generation (Cranelift and wasmtime-cranelift)

1. Read and write the stack limit, the epoch deadline and `last_wasm_*` through the pinned register (the ThreadCtx) instead of `vmctx → store_context`.
2. Point `global.get` and `global.set` of mutable globals into the ThreadCtx. Immutable globals stay in the (shared) vmctx.
3. Initialise every function reference (`VMFuncRef`) at instantiation, so nothing writes them while running.
4. Make `data.drop` and `elem.drop` write their shared state atomically, or go through a builtin that takes a lock.
5. The entry trampoline (host to wasm) loads the ThreadCtx into the pinned register. The trampolines into host functions and builtins pass the ThreadCtx along.

### Runtime (Wasmtime)

1. **No `&mut` to the Store or the Instance while running.** Shared parts are touched through `&`, and what gets written (growing a table, for example) is protected by a lock. Per-thread parts live in the ThreadCtx and only the fiber running it touches them.
2. Host functions receive the ThreadCtx and `&` to the shared parts instead of `Caller` (a `&mut` to the Store). greent's host functions already use only `&'static Shared`, the per-thread `Waiter` and statistics, so they fit.
3. Traps: the TLS `CallThreadState` points at the ThreadCtx. The signal handler and unwinding read the return points from it.
4. Fiber switches: resuming a fiber sets the pinned register to that fiber's ThreadCtx. Swapping state in and out of the Store (`install_rest` and so on) goes away.
5. The epoch deadline lives in the ThreadCtx, so each thread keeps its own time slice (as today).

### greent

- Create one Store and one Instance at startup.
- `thread-spawn` only creates a ThreadCtx and a fiber; no instantiation.
- The executor, parker, compactor and handoff keep their shape; handoff works per ThreadCtx instead of per Store.

## What changes in meaning, and what is out of scope

With wasi-threads today every thread has its own Instance, so tables, globals and `data.drop` state are per thread. The new design makes only mutable globals per thread and shares the rest, which is also the approach of the shared-everything-threads proposal.

- Modules with `table.set`, `table.grow` or `table.fill` would see each other's tables. They fall back to today's design (an Instance per thread). C and Rust modules fill the function table from element segments and never write it, so they normally run in the new design.
- wasi-libc uses `data.drop` to initialise memory once, on the first thread. Sharing it does not change its meaning.
- Modules that use GC, exceptions, stack switching, components or fuel are not accepted by the new design and run as today.

## Why it is memory safe (invariants)

1. No `&mut` to the Store or the Instance while running. Shared parts are written only under a lock or with atomic instructions.
2. A ThreadCtx is touched only by the one fiber running it. When the fiber changes hands (migration between workers, handoff, compaction), the executor's state transitions (`task_state`) provide the happens-before edge, as they already do for fiber stacks.
3. Generated code writes shared memory only with atomic instructions or through builtins that take a lock. Plain loads and stores never race.
4. Every mutable global lives in the ThreadCtx. The shared vmctx holds only immutable ones.
5. Inside wasm code the pinned register always points at the running fiber's ThreadCtx. It is set only on entry from the host and when a fiber is resumed.

## How to check it

- Run Wasmtime's spec tests with the new code generation, to show that single-threaded semantics did not change.
- Run greent's `check.sh` and the stress guest under ThreadSanitizer (`-Zsanitizer=thread`) to find races on shared parts.
- Model handing the ThreadCtx over, and the builtins that take locks, with shuttle.
- `check.sh`, `cargo test`, wasi-testsuite, C10K, zstd and rayon keep passing.
- Plant bugs and make sure the tests catch them (for example: make a global shared, forget to switch the pinned register).

## Stage 2 revised: a Store per thread, one shared Instance (2026-12-03)

After building stage 1 we changed stage 2 from "one Store" to "each thread keeps its own Store, and only the Instance is shared".

Why:

- Each thread still holds the only `&mut` to its own Store, so most of the Wasmtime runtime (host calls, builtins, traps, fiber switches) stays as it is. The safety argument stays the one it has today: "a Store is touched only by the thread running it".
- Only the Instance (vmctx) is shared. Few places write the Instance while running; with those gone, the shared part is read-only while running.
- Since stage 1, generated code reaches the store context (`VMStoreContext`) and the mutable globals through the pinned register, so it finds the thread's own Store without going through the shared vmctx.

Expected memory: no Instance and VMContext (1.8 KB) and no memory-import Instance (0.7 KB) per thread; about 11.5 KB instead of 14.4 KB per connection on Linux, with room to shrink the Store itself (1.3 KB) afterwards.

### What changes

1. **How host calls and builtins find the Store.** Today they go from the vmctx to the Instance and use the Store the Instance remembers (the one that created it). With a shared Instance that is another thread's Store. Instead, they take the `VMStoreContext` of this thread's innermost wasm activation (the TLS `CallThreadState`) and find the Store that holds it (`StoreOpaque::running_pinned_store`).
2. **How builtins find the Instance.** Today `store.instance_mut(id)` takes `&mut Instance` from the Store's list of instances. A shared Instance is not in the thread's Store, and no `&mut` to it may be made. Another Store's Instance is passed as id `u32::MAX`, so a lookup in the list stops on an out-of-bounds index. The one builtin called while running that needs the Instance, `memory.grow` on a shared memory, grows it through a `&Instance` taken from the vmctx. Epoch and trap builtins do not use the Instance.
3. **No writes to the Instance while running:**
   - Lazy table initialisation is turned off (`table_lazy_init(false)`).
   - Function references (`VMFuncRef`) are all written at instantiation, and `ref.func` no longer writes them.
   - `data.drop` is an atomic store (wasi-libc uses it once, after the first thread initialised memory).
   - Modules with `table.set`, `table.grow`, `table.fill`, `table.copy`, `table.init` or `elem.drop` keep their tables and passive element segments per thread (see "Per-thread globals and tables" below).
   - Modules with a memory that is not shared are not shared. Wasmtime's `Module::check_shareable_instance` decides, and `Store::adopt_shared_module` refuses them too.
4. **Spawning.** `thread-spawn` creates a new Store (as today) but does not instantiate the module; it calls the shared Instance's function from the new Store.
5. **Traps and backtraces.** Mapping a program counter to a module uses the Store's module registry, so the thread's Store registers the shared Instance's module (without instantiating it).

### Why it is safe (stage 2)

1. A Store is touched only by the fiber of the thread running it (as today).
2. A `&mut` to the shared Instance exists only while it is instantiated, before any other thread exists. After that there is only `&`.
3. The only write to the shared Instance while running is an atomic one (`data.drop`). Every other write is turned off by configuration, or the module is not shared.
4. While wasm runs, the pinned register points at the `VMStoreContext` of the running thread's Store (the stage 1 invariant), and builtins and host calls find their Store from it.
5. The shared Instance outlives every thread's Store.

## Plan

Every stage passes all tests and is measured for speed and memory.

1. **ThreadCtx and the pinned register**: keep a Store and an Instance per thread and move only the execution state and the mutable globals into the ThreadCtx. Check that speed does not drop (the pinned register leaves generated code one register fewer) and that the spec tests pass.
2. **Sharing the Instance** (the revised stage 2 above): keep a Store per thread and use one Instance. Host calls and builtins find their Store from the pinned register. Modules with a memory that is not shared fall back to today's design.
3. **A smaller Store**: keep only what a thread's Store actually uses. Boxing `GcStore` saved 160 bytes; the rest is in the table under Results.
4. **Measurement**: memory, spawn, pingpong, C10K and zstd against today's design.
5. **Combining with other Wasmtime features**: the pinned store context also works in builds with the component model. Pulley, Winch and architectures other than aarch64 and x86_64 are refused. Lazy table initialisation is turned off with the pinned store context (so nothing writes a shared instance's tables while running).

### Per-thread globals and tables (added 2026-12-03)

- **Globals**: in a module whose memories are all shared, every mutable global is per thread (any number, any type, v128 too). The first four live in the `VMStoreContext`, the rest in memory the store allocates (`thread_globals_overflow`). Modules without a shared memory keep them in the vmctx as before, so a store can hold any number of them.
- **Tables**: a module whose memories are all shared and whose code writes tables is `per_thread_tables` (Wasmtime decides while reading the module).
  - Generated code reaches its defined tables through the `VMStoreContext`'s `thread_tables` (a load chain that starts at the pinned register).
  - The store that created the instance points `thread_tables` at the instance's own table definitions, so it runs as before.
  - Other stores build their own tables and passive element segments from a snapshot taken right after instantiation (`Instance::thread_template`) in `adopt_shared_module`: the same starting state as a new wasi-threads instance. Only funcref tables are handled (greent refuses GC types, so no others arrive).
  - The `table.grow`, passive-segment length and base, and `elem.drop` builtins use the calling store's copies when given another store's instance.

## Results (2026-12-03)

Stages 1 and 2 are implemented, behind `GREENT_PINNED_REG=true` (stage 1 only) and `GREENT_SHARED_INSTANCE=true` (stages 1 and 2). After #22 the shared instance became the default on aarch64 and x86_64 (`GREENT_SHARED_INSTANCE=false` gives each thread an instance).

- Tests: `scripts/check.sh` (163 runs) and `cargo test` pass in all three settings: default, stage 1 only, stages 1 and 2. The CI bench runs on Linux x86_64, Linux aarch64 and macOS.
- Memory (Linux in Docker, 64 KB guest stacks, per idle thread, measured as in 08):

  | | per thread |
  | --- | --- |
  | native | 8.3 KB |
  | greent on main | 7.9 KB |
  | this branch, default | 8.2-8.4 KB (3 runs) |
  | this branch, shared instance | 5.2-5.5 KB (4 runs) |

  The default matches main within the noise (±0.3 KB). The shared instance saves 2.4-3.2 KB per thread. The README's 12.8 KB for greent did not reproduce in today's Docker environment, not even on main (cause not checked).
- Speed: spawn, pingpong, mandel and zstd are within noise in all three settings. Losing one register to the pinned register made no difference to mandel or zstd on aarch64 or x86_64.
- Modules that write tables and modules with five or more mutable globals run with a shared instance. `scripts/check.sh` checks them with `writes-table.wat`, `five-mutable-globals.wat`, `thread-globals.wat` and `thread-tables.wat` in `guests/wat/`, and CI also runs the battery with a shared instance.
- The main store is dropped once no thread's store runs its instance (reference counting). At the end of a run, pooled thread stores are dropped too.

### How it was checked

- **Wasmtime's wast suite** (spec, Wasmtime's own, component model): 1624 of 1626 tests pass with the pinned store context (`scripts/wasmtime-wast.sh`, in CI on Linux x86_64 and aarch64). The two skipped `fuel/costs.wast` tests also fail without the pinned register once lazy table initialisation is off (the test assumes it on); the script checks that every time. The suite found these bugs, now fixed:
  - Entering wasm from a component read the store context from the caller's vmctx as a core vmctx, though a component's has another layout. Now only a core caller's vmctx is used.
  - Catching an exception in wasm jumps straight to the handler, so the pinned register stayed whatever the skipped Rust frames left (`throw_ref.wast` never ended). The jump (aarch64 and x86_64 assembly) now sets it again; other architectures refuse the pinned store context.
  - A store could not hold two instances with mutable globals. Only modules with a shared memory keep per-thread globals now.
- **Reuse**: reusing a finished thread's store (and instance) for the next thread carried its tables, passive element segments and mutable globals over, in the default mode too. It showed when `thread-tables.wat` failed in CI on Linux aarch64 after a thread finished before the last one was spawned. With a shared instance, `Store::reset_shared_module` now puts a reused store back to a new thread's state. With an instance per thread, which cannot be reset, instances are reused only for modules that write no tables and whose only mutable globals are `__stack_pointer` and `__tls_base`. `thread-tables.wat` starts its threads in two waves, so the second always runs on reused stores.
- **Planted bugs**: keeping the globals past the fourth in the shared vmctx, and reading tables from the shared instance, each make `thread-globals.wat` and `thread-tables.wat` fail (the real code passes).
- **Trap reports**: `check.sh` compares the report of a trap on a spawned thread (backtrace with function names, exit code) with and without a shared instance.
- **ThreadSanitizer**: fiber switches are announced to TSan (`--cfg greent_tsan`, `patches/wasmtime-fiber-tsan.patch`), but with threads TSan still crashes in the default mode too (macOS at fiber start, Docker's Linux aarch64 at TSan's own startup, GitHub's Linux x86_64 with a segfault), also with handoff, compaction and the stack cache off; single-threaded modules pass. TSan only sees the host's Rust code anyway, so this stopped here. The CI step (`scripts/tsan.sh`) stays for investigation and does not fail CI.
- **A shuttle model**: these changes add no synchronisation protocol (no lock-and-atomic sequence). The only write to a shared instance is one atomic store (`data.drop`); everything else is per-store state, so there is nothing to model.

What the implementation taught us:

- `VMStoreContext` was only 8-aligned. With 16-aligned `VMGlobalDefinition`s at its end, host code faulted on x86_64 in a `movaps` (aarch64 allows unaligned stores, so it did not). The struct is now 16-aligned, and the offset is checked at compile time.
- The trampoline from the host into wasm takes the store context from the caller (`caller_vmctx`, the calling Store's default caller), not from the callee's vmctx, because a shared Instance's vmctx points at the context of the Store that created it.
- Builtins receive another Store's Instance as id `u32::MAX`. An unexpected builtin that looks it up in its Store's list stops on the out-of-bounds index. That is how we found that lazy table initialisation was still on.

### What is left per idle thread (stage 3 investigation)

With the shared instance we counted live heap allocations by size (macOS; the difference between 1,000 and 5,000 idle threads). 5.4 KB in total. Stage 3's results are in docs/11, which also found that memory values like those in the table above come out 3-4 KB per thread lower when measured with an empty compilation cache; the table above was probably affected.

| What | bytes |
| --- | --- |
| The saved part of the host stack while parked (`stack_cache::compact`) | 2384 |
| The Store (after boxing `GcStore`) | 1088 |
| The spawned thread's future | 408 |
| greent's task (`Arc<Task>`, with a 112-byte gap from its 128-byte alignment) | 384 |
| Module registry, `WaiterHandle` and others | about 1 KB |

The saved stack holds 736 bytes of wasm frames and about 1.6 KB of host frames (the fiber switch's register save 160, Wasmtime's suspend path 224, greent's `wait_on` 272, Wasmtime's host-call entry 192, Wasmtime's entry into wasm 784). Each remaining item is worth 100-300 bytes; all of them together come to about 0.3-0.5 KB per thread. The module registry stays: without it, a backtrace from a trap on a spawned thread loses the wasm function names.

## Risks

- The pinned register leaves generated code one register fewer. On aarch64 (31 general-purpose registers) we expected little effect; on x86_64 (16) heavy compute might slow down a little. Stage 1 measures it.
- Many of Wasmtime's runtime `unsafe` blocks justify themselves by "only one thread touches a Store". Stage 2 has to find every place that relies on that and replace it with the ThreadCtx or with synchronisation.
- Every update from upstream Wasmtime makes carrying these changes more work.
