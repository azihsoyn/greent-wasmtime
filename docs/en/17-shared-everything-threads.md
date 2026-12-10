# shared-everything-threads (2026-12-10)

## Goal

[shared-everything-threads](https://github.com/WebAssembly/shared-everything-threads) (SET below) is a Phase 1 proposal that lets more than memories be `shared` between threads: globals, tables, functions, and GC structs and arrays. greent runs it as a reference implementation, so that Ayu can emit SET experimentally.

Wasmtime removed its SET flags on 2026-11-13 (PR #15265), and none of the instructions had code generation. greent implements them in a Wasmtime patch (`patches/wasmtime-shared-everything-threads.patch`).

## Stages

| Stage | What | Status |
| --- | --- | --- |
| 1 | The parts without GC: shared types, globals and tables, the global and table atomics, `pause`, `ref.i31_shared` | This note |
| 1 | The struct and array atomics (on each store's own GC heap) | This note |
| 2 | One GC heap shared by every thread's store (first without collection, then a collector that stops every thread through greent's scheduler) | Not started |
| 3 | The newer spec (`thread_local` globals, `waitqueue`), which needs patches to wasmparser and wast | Not started |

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

Reading and writing a reference goes through GC barriers (DRC's reference counts, for example), which cannot be one atomic instruction. For now each store has its own GC heap, so no two threads touch the same GC object. Stage 2 shares the GC heap, starting with a collector that does not collect (and has no barriers); machine atomics replace the fences there.

## Validation

wasmparser 0.264 does not check that a constant expression initializing shared state reads only shared globals. Wasmtime's module translation (`check_shared_const_expr` in `module_environ.rs`) now rejects:

- a shared global whose initializer reads an unshared global with `global.get`
- an active element segment into a shared table whose offset reads an unshared global
- an element segment of a shared element type (such as `(ref null $f)` with a shared `$f`) whose expressions read an unshared global

## In greent

greent shares one instance between every thread by default (docs/09); each thread's mutable globals live in its `VMStoreContext`, read through the pinned register.

- A shared mutable global is not a per-thread global. It stays in the instance's vmctx, so every thread reads and writes the same value.
- The analysis (`src/rewrite.rs`) does not count shared globals as per-thread state either, so a reused instance does not reset them.
- A module that defines a shared global or table does not run when its instance cannot be shared (it uses exceptions, defines a memory, or sharing is turned off): with an instance per thread, each thread would have its own value.
- The engine always has `wasm_shared_everything_threads(true)`.
- The patch changes how Wasmtime serializes a module (the fields of `Global` and `Table`). The version Wasmtime checks (`53.0.0-dev`) does not change with patches, so loading a module precompiled by the previous greent panicked. greent now stamps compiled code with a version made from the contents of `patches/` (`GREENT_PATCHES_HASH` from `build.rs`); code from a greent with other patches is refused with an error instead of read (the disk cache recompiles).

A module that uses exceptions cannot share its instance, since exception objects live in a store's GC heap. Ayu uses exceptions, so shared globals in Ayu's modules need stage 2.

## Tests

- The proposal repository's 11 tests are in `tests/misc_testsuite/shared-everything-threads/proposal/`, with `acq_rel` spelled `acqrel` as wast 264 wants.
  - 10 of them pass, with and without the pinned register.
  - `shared-builtins.wast` uses the old component syntax (`canon thread.spawn`) that the current wast cannot parse, so it is left out.
- The tests import globals, tables and functions (some shared) that the spectest module lacks. wasmtime-wast gains `default_spectest_imports`, which for SET tests defines each import as a fresh item of exactly the imported type holding its default value. A module importing a type with no default (a non-null reference) is only validated.
- `tests/misc_testsuite/shared-everything-threads/atomic-values.wast` (added by greent): the values the global, table, struct and array atomics return and leave, sign and zero extension of `i8` and `i16`, and the out-of-bounds and null traps. The proposal's tests only check that modules compile.
  - wasmparser 0.264 accepts only subtypes of unshared `anyref` in the global atomics on references (and only shared ones for tables). A shared global can only have a shared type, so no atomic works on a shared reference global. The test leaves reference globals out until wasmparser is fixed.
- greent's `tests/embed.rs`:
  - Eight threads each add 1 to a shared global 10,000 times with `global.atomic.rmw.add`; the result is 80,000, while an unshared global stays at 10,000 in each thread.
  - `Program::new` refuses a module that uses exceptions and defines a shared global.
- Wasmtime's whole wast suite (1,670 tests) and greent's spec_wast (589) pass.

## What is left

- Stage 2: a shared GC heap, so shared structs and arrays can pass between threads and Ayu's modules can share their instance.
- Stage 3: `thread_local` globals, `waitqueue`, and component builtins such as `thread.spawn-ref`.
- Shared functions (`(func shared)`) are accepted as types, but checking that a shared function touches no unshared state is wasmparser's job and is not looked at yet.
