# shared-everything-threads (2026-12-10)

## Goal

[shared-everything-threads](https://github.com/WebAssembly/shared-everything-threads) (SET below) is a Phase 1 proposal that lets more than memories be `shared` between threads: globals, tables, functions, and GC structs and arrays. greent runs it as a reference implementation, so that Ayu can emit SET experimentally.

Wasmtime removed its SET flags on 2026-11-13 (PR #15265), and none of the instructions had code generation. greent implements them in a Wasmtime patch (`patches/wasmtime-shared-everything-threads.patch`).

## Stages

| Stage | What | Status |
| --- | --- | --- |
| 1 | The parts without GC: shared types, globals and tables, the global and table atomics, `pause`, `ref.i31_shared` | This note |
| 1 | The struct and array atomics (on each store's own GC heap) | This note |
| 2a | One GC heap shared by every store of a shared instance (no collection) | This note |
| 2b | Collecting the shared heap by stopping every thread through greent's scheduler | Not started |
| 3 | The newer spec (`thread_local` globals, `waitqueue`), which needs patches to wasmparser and wast | This note (component builtins not started) |

## Types

Shared and unshared types are separate hierarchies with the same runtime representation.

- An abstract type is `WasmHeapType::Shared(WasmAbstractHeapType)`. `unshared()` gives the type without `shared`.
- Code that decides representation (whether a type is a GC reference, its top and bottom) looks at the `unshared()` type.
- Subtyping first checks that both types are shared or both are not, then compares the `unshared()` types.
- Whether a concrete type (`(type (shared (struct ...)))`) is shared comes from its registered `composite_type.shared`.
- `Global` and `Table` have a `shared` field. The public API gains `GlobalType::is_shared()`, `TableType::is_shared()`, `HeapType::Shared` and `HeapType::is_shared()`.

## Code generation (Cranelift)

| Instruction | Code |
| --- | --- |
| `global.atomic.get` / `set` (mutable `i32` and `i64` globals) | `atomic_load` / `atomic_store` |
| `global.atomic.rmw.*` (`i32`, `i64`) | `atomic_rmw` / `atomic_cas` |
| `global.atomic.*` on a reference global, `get` on an immutable one | Plain accesses between `fence`s. `cmpxchg` compares the raw references and writes if they are equal |
| `table.atomic.*` | Plain `table.get` / `table.set` between `fence`s (`cmpxchg` likewise) |
| `struct.atomic.*` / `array.atomic.*` on `i8`, `i16`, `i32` and `i64` fields | `atomic_load` / `atomic_store` / `atomic_rmw` / `atomic_cas` at the field's address, narrowed and sign- or zero-extended for `i8` and `i16` |
| `struct.atomic.*` / `array.atomic.*` on reference fields | Plain accesses (with the GC barriers) between `fence`s |
| `pause` | Nothing (a spin-wait hint, so doing nothing is correct) |
| `ref.i31_shared` | The same as `ref.i31` |

GC objects align every field to its size (`field` in `crates/environ/src/gc.rs`), so integer fields can use machine atomics directly.

`acqrel` instructions get the same code as `seqcst`; a stronger ordering is still correct.

### Why references are not atomic

With a collector that has barriers, such as DRC's reference counts, reading or writing a reference cannot be one atomic instruction. Stage 2a moved greent to the copying collector, which has none, so the reference atomics use machine atomics too (see the stage 2a section).

## Stage 2a: a shared GC heap (no collection)

The threads of a shared instance each run in their own store (docs/09). With a GC heap per store, a struct one thread puts in a shared global points at nothing in another thread's heap. Stage 2a gives every store of a run one GC heap.

### The copying collector

greent had only Wasmtime's `gc-drc` (reference counting) enabled. DRC rewrites reference counts with non-atomic instructions on every read and write and allocates from free lists, so stores cannot share it. The copying (semi-space) collector, Wasmtime's default, has no barriers and allocates by bumping a pointer, so it works on a shared heap as it is.

Ayu's modules manage their linear memory with their own reference counts and keep only exception objects in the GC heap. On a benchmark that throws and catches 10 million times (M5 Pro, five alternating runs each), DRC took 1.29 s and copying 1.04 s.

### How the shared heap works

- `wasmtime::SharedGcHeap::new(&engine, size)` maps the space once (1 GiB in greent). It never moves or grows; pages nobody touched take no memory.
- `Store::set_shared_gc_heap` makes it the store's GC heap. Each store takes 64 KiB chunks of it and bump-allocates inside them; taking a chunk is one atomic compare-and-swap.
- The allocation state that Cranelift's inline allocation reads (`gc_heap_data`) was in the instance's vmctx, which a shared instance has one of for every thread. It moved to `VMStoreContext` (read through the pinned register), in the place of an 8-byte pad (`thread_globals_pad`), so `VMStoreContext` keeps its size.
- GC objects hold function references as indices into a table of their store (`FuncRefTable`); a shared heap has one table.
- The shared heap is not collected. Once it is full, allocation traps as when a GC heap runs out.
- With the copying or null collector (no barriers), atomics on GC references in globals, tables, structs and arrays are machine atomics on the raw 32-bit value instead of fences around plain accesses. References they read go in stack maps. Function references (`funcref`) are pointers and stay as they were.

### In greent

- A module that runs on a shared instance and needs a GC heap (it uses GC types or exceptions) gets one shared heap per run, given to every store.
- A module that uses exceptions shares its instance only when it has shared state (globals or tables). One without (Ayu today) keeps an instance per thread, with a heap per store that is collected.
- When a thread's store threw on a shared instance, the exception's tag got the stand-in instance id builtins see (`u32::MAX - 1`), while `catch` resolves the real id from the frame's vmctx, so the exception escaped. `get_instance_id` now returns the real id from the running vmctx for the stand-in, and the tag of a pending exception is validated against the running instance.
- When the per-thread table template cannot be made for a module with shared globals or tables, the run fails instead of quietly falling back to an instance per thread. The template is only made for modules that write tables.

## Stage 3: waitqueue and thread_local globals

wasm-tools 0.264 cannot read the newer spec, so the wasm-tools crates are vendored in `vendor/wasmtime-src/wasm-tools/` with a patch (`patches/wasm-tools-shared-everything-threads.patch`), and both Wasmtime and greent use them through `[patch.crates-io]`.

### How a waitqueue is represented

A waitqueue has no GC object. `waitqueue.new` returns a process-wide unique key (1 to 2³¹−1) as an i31-shaped reference (`VMGcRef::from_i31`).

- Reads and writes need no barriers: a field, global or table holding one is a plain `i32` load and store.
- It is a separate type hierarchy (top `waitqueue`, bottom `nowaitqueue`). It is not a subtype of `eq`, so `ref.eq` does not apply.
- The host sees it as an i31 `anyref` (`Ref::Any`).
- `waitqueue.new` traps once the keys run out.

### wait and notify

| Instruction | Operands (bottom first) |
| --- | --- |
| `struct.wait` | object, queue, expected, timeout |
| `array.wait` | array, queue, index, expected, timeout |
| `global.wait` | queue, expected, timeout |
| `table.wait` | queue, index, expected, timeout |
| `memory.wait32` / `memory.wait64` | queue, address, expected, timeout |
| `waitqueue.notify` | queue, count |

A wait returns 0 (notified), 1 (the value was not the expected one) or 2 (timed out). A negative timeout waits forever. A location of reference type (such as an `eqref` field) compares the raw reference.

- Cranelift computes the location's address, checks bounds and null, then reads the location once, so that an out-of-bounds access left to a guard page faults here as a wasm trap. It then calls the libcall `waitqueue_wait32` / `waitqueue_wait64`.
- A wait on an unshared location (the type, global, table or memory is always known statically) traps with `atomic wait on non-shared memory`.
- By default the OS thread blocks on a process-wide `ParkingSpot` keyed by the queue. Given a `WaitqueueParker` through `Store::set_waitqueue_parker`, the libcall waits on its future with `block_on!` instead.

### In greent

greent keeps a second `Parker` per run (its keys are apart from memory waits) and hands it to every store with `set_waitqueue_parker`.

- A green thread waiting on a waitqueue gives up its worker instead of blocking the OS thread.
- greent runs every memory shared, so the rewrite (`src/rewrite.rs`) turns `memory.wait32` / `memory.wait64` on a memory that was not declared shared into Wasmtime's trap, as it does for `memory.atomic.wait`.
- `stop` wakes every waitqueue waiter too. The wait condition includes `stopped`, so a waiter cannot go to sleep just after `stop`. A wait in a stopped run ends with `stopped_error`.

### thread_local globals

A `(global thread_local ...)` is a per-thread global that shared functions can read and write. greent already keeps the mutable unshared globals of a module whose memories are all shared per thread (the thread globals in `VMStoreContext`), so greent needs no change. Wasmtime gains `GlobalType::is_thread_local()`, and an import links only if `thread_local` matches.

### New checks

- A shared function cannot refer to the concrete type of an unshared struct, array, function or type (wasmparser).
- A shared constant expression cannot read an unshared global (wasmparser; before, only Wasmtime's `check_shared_const_expr` did).
- A shared function cannot use an unshared data segment with `memory.init`, `data.drop`, `array.new_data` or `array.init_data` (rejected in Wasmtime's code generation).
- `global.atomic.*` now works on shared reference globals (wasmparser 0.264 accepted only subtypes of unshared `anyref`).

## Validation

wasmparser 0.264 does not check that a constant expression initializing shared state reads only shared globals. Wasmtime's module translation (`check_shared_const_expr` in `module_environ.rs`) now rejects:

- a shared global whose initializer reads an unshared global with `global.get`
- an active element segment into a shared table whose offset reads an unshared global
- an element segment of a shared element type (such as `(ref null $f)` with a shared `$f`) whose expressions read an unshared global

## In greent

greent shares one instance between every thread by default (docs/09); each thread's mutable globals live in its `VMStoreContext`, read through the pinned register.

- A shared mutable global is not a per-thread global. It stays in the instance's vmctx, so every thread reads and writes the same value.
- The analysis (`src/rewrite.rs`) does not count shared globals as per-thread state either, so a reused instance does not reset them.
- A module that defines a shared global or table does not run when its instance cannot be shared (it defines a memory, or sharing is turned off): with an instance per thread, each thread would have its own value.
- The engine always has `wasm_shared_everything_threads(true)`.
- The patch changes how Wasmtime serializes a module (the fields of `Global` and `Table`). The version Wasmtime checks (`53.0.0-dev`) does not change with patches, so loading a module precompiled by the previous greent panicked. greent now stamps compiled code with a version made from the contents of `patches/` (`GREENT_PATCHES_HASH` from `build.rs`); code from a greent with other patches is refused with an error instead of read (the disk cache recompiles).

A module that uses exceptions runs on a shared instance with a shared GC heap when it has shared state (stage 2a).

## Tests

- The proposal repository's 11 tests are in `tests/misc_testsuite/shared-everything-threads/proposal/`, with `acq_rel` spelled `acqrel` as wast 264 wants.
  - 10 of them pass, with and without the pinned register.
  - `shared-builtins.wast` uses the old component syntax (`canon thread.spawn`) that the current wast cannot parse, so it is left out.
- The tests import globals, tables and functions (some shared) that the spectest module lacks. wasmtime-wast gains `default_spectest_imports`, which for SET tests defines each import as a fresh item of exactly the imported type holding its default value. A module importing a type with no default (a non-null reference) is only validated.
- `tests/misc_testsuite/shared-everything-threads/atomic-values.wast` (added by greent): the values the global, table, struct and array atomics return and leave, sign and zero extension of `i8` and `i16`, and the out-of-bounds and null traps. The proposal's tests only check that modules compile.
  - It also covers `xchg`, `cmpxchg` and `get` on a shared reference (`eqref`) global.
- `waitqueue.wast`: the three results of waits on globals, tables, memories (32 and 64 bit, alignment and bounds), structs and arrays; the null and out-of-bounds traps; the trap on an unshared location; waitqueues made in an element segment; shared data segments; and rejecting a shared function that uses an unshared data segment.
- `thread-local.wast`: shared functions read and write `thread_local` globals, and an import with a different `thread_local` does not link.
- greent's `tests/embed.rs`:
  - Eight threads each add 1 to a shared global 10,000 times with `global.atomic.rmw.add`; the result is 80,000, while an unshared global stays at 10,000 in each thread.
  - `Program::new` refuses a module that uses exceptions and defines a shared global.
  - Three green threads wait on a waitqueue in a shared global; when main calls `waitqueue.notify`, all wake with 0 (notified), on one worker.
  - With nobody notifying, main returning ends the run and leaves no green thread waiting, on one worker and on two.
- Wasmtime's whole wast suite (1,674 tests) and greent's spec_wast (592) pass.

## What is left

- Stage 2b: collecting the shared heap: stop every thread through greent's scheduler and copy from the stacks of every store as roots. Until then, a shared-instance module that keeps throwing stops at 1 GiB.
- The table of host data behind `externref`s stays per store, so an `externref` the host created reads as something else on another thread (greent gives the guest no `externref`s).
- Component builtins (`thread.spawn-ref`, `thread.spawn-indirect`, `thread.available-parallelism`).
- Waitqueue keys are limited to 2³¹−1 per process and never reused (making them GC objects would let them be collected, but needs the collection of stage 2b).
- The text form of a shared element segment is a bare keyword (`(elem shared ...)`); the proposal has not settled the syntax yet.
