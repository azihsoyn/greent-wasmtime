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
| 2b | Collecting the shared heap by stopping every thread | This note |
| 3 | The newer spec (`thread_local` globals, `waitqueue`), which needs patches to wasmparser and wast | This note |
| 4 | Component builtins (`thread.spawn-ref`, `thread.spawn-indirect`, `thread.available-parallelism`) | This note (`shared` spawns run in parallel) |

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

### The GC heap of an exceptions-only module is allocated by its first allocation

Wasmtime allocates the GC heap (an mmap'd reservation) when it instantiates a module, and unmaps it when the store is dropped. Ayu uses exceptions, but its threads rarely throw, so every new thread instance mapped and unmapped a GC heap it never used. That was about 60% of instantiation and most of dropping the store.

- `Module::gc_heap_allocated_lazily`: for a module that defines no struct or array types (`defines_gc_aggregates` is false, so it allocates only exception objects), with the copying collector and a GC heap whose base may move (`memory_may_move`), instantiation does not allocate the GC heap. The first allocation (`retry_after_gc_async`) does.
- Until then, `VMStoreContext::gc_heap_data` points at a static, zero-filled placeholder. Inline allocation's check (bump + size <= end, which is 0) always fails, so it falls back to the libcall, which allocates the heap.
- Such a module's code reloads `gc_heap_data` before each allocation (without `readonly` and `can_move`), so a function that began before the heap existed goes back to inline allocation once it does.
- Other modules are unchanged. With a heap whose base cannot move, code keeps the base it loaded at the function's entry, so the heap must exist first (`ghsa-43j2-gcp4-m22g-dangling-gc-heap-base-pointer.wast` and `active-space-end-readonly.wast` fail without the condition).
- Ayu's `spawn_join(10000)` without instance reuse went from about 16.5 ms to 12.7 ms a round (median of 200 rounds, three alternating runs each). With reuse it is unchanged, and so is the 10-million-throw benchmark (about 1.0 s).
- With `gc_heap_data` left at 0, `exceptions-threads.wat` segfaults in 6 of 6 runs.

### How the shared heap works

- `wasmtime::SharedGcHeap::new(&engine, size)` maps the space once (1 GiB in greent). It never moves or grows; pages nobody touched take no memory.
- `Store::set_shared_gc_heap` makes it the store's GC heap. Each store takes 64 KiB chunks of it and bump-allocates inside them; taking a chunk is one atomic compare-and-swap.
- The allocation state that Cranelift's inline allocation reads (`gc_heap_data`) was in the instance's vmctx, which a shared instance has one of for every thread. It moved to `VMStoreContext` (read through the pinned register), in the place of an 8-byte pad (`thread_globals_pad`), so `VMStoreContext` keeps its size.
- GC objects hold function references as indices into a table of their store (`FuncRefTable`); a shared heap has one table.
- The space is split into two semi-spaces; chunks come from the active one.
- With the copying or null collector (no barriers), atomics on GC references in globals, tables, structs and arrays are machine atomics on the raw 32-bit value instead of fences around plain accesses. References they read go in stack maps. Function references (`funcref`) are pointers and stay as they were.

### In greent

- A module that runs on a shared instance and needs a GC heap (it uses GC types or exceptions) gets one shared heap per run, given to every store.
- A module that uses exceptions shares its instance only when it has shared state (globals or tables). One without (Ayu today) keeps an instance per thread, with a heap per store that is collected.
- When a thread's store threw on a shared instance, the exception's tag got the stand-in instance id builtins see (`u32::MAX - 1`), while `catch` resolves the real id from the frame's vmctx, so the exception escaped. `get_instance_id` now returns the real id from the running vmctx for the stand-in, and the tag of a pending exception is validated against the running instance.
- When the per-thread table template cannot be made for a module with shared globals or tables, the run fails instead of quietly falling back to an instance per thread. The template is only made for modules that write tables.

## Stage 2b: collecting the shared heap

A store that cannot take a chunk from the active semi-space stops every thread and copies the live objects into the other semi-space.

### In Wasmtime (`wasmtime-shared-gc-heap.patch`)

- `SharedGcHeap::set_stop_the_world(f)`: the embedder passes a function that stops every other store, runs the collection it is given, and lets them go on. Without it the heap is not collected, as in stage 2a.
- The shared heap keeps a list of the stores attached to it (removed when a `Store` is dropped); a collection gathers the roots of all of them:
  - Wasm stacks. A suspended green thread's store keeps its activations (one per entry into wasm) and the position where it last left wasm on its fiber's stack. `Backtrace::trace` does not look there, so a collection also walks what a parked fiber (`parked_fiber`) saved.
  - Per-thread mutable globals. They live in `VMStoreContext`, where no instance's globals point, so their slots holding GC references are added as roots. Per-store heaps had the same gap, but there a per-thread global could not hold a reference.
  - Instance globals and tables (shared ones included) are traced by the main store, which owns the instance.
- The collection reuses the copying heap of the requesting store: it runs `gc` with the whole active semi-space as from-space and the other as to-space, then drops every store's chunk (the next allocation takes a new one).
- Two stores may hold the same reference as a root, so roots already in to-space are skipped.
- `externref`s the host creates are not allowed in a shared heap: their host data table is per store, and the collecting store cannot sweep another's.
- Per-thread mutable globals may now hold GC references (function references are still refused); a `ref.null` initializer counts as the constant null (0).

### In greent: stopping every thread

Threads must stop where frames have stack maps (tables of the slots holding GC references). greent's async preemption (docs/10) interrupts wasm functions anywhere with a signal, where there is none.

- With async preemption (the default), a GC safepoint site goes where an epoch check would be (function entries and loop headers). A site is normally NOPs (4 bytes on aarch64, 5 on x86_64). Only during a collection is it patched into a call to the libcall `gc_safepoint`, whose return address has a stack map.
  - A site passes no argument: its trampoline reads the vmctx from the store context in the pinned register (`VMStoreContext::safepoint_vmctx`). Sites used to pass vmctx, putting it in the argument register at each one, which cost 7.7% more instructions in QuickJS's fib(32).
  - A function that calls nothing has no site at its entry. Such a function runs each instruction at most once per pass of its loops, so the sites at its loop headers alone bound the time until it stops. A site at the entry made leaf functions, which have no frame, build one, which cost 9% more cycles in fib(32).
  - It uses Cranelift's instruction for breakpoints (`patchable_call`). The callee saves every register, so register allocation is the same while the site is NOPs.
  - A collection may move the objects whose references are used after a site, so these references have to be put on the stack and read back. They used to be written where they were defined and read where they were used, even while the site was NOPs. Now the site is a branch that is taken only during a collection. It goes to a rarely run block that writes the references to the stack, calls `gc_safepoint`, reads them back and returns. Only the NOP is left on the usual path (`patches/wasmtime-cold-safepoints.patch`, `GREENT_CRANELIFT_COLD_SITES=0` turns it off).
    - It covers references that are live across sites only. A reference that is also live across an ordinary call has to be on the stack anyway, so it is handled as before.
    - Why no reference is missed: every reference live across the site is written in that block and is in its call's stack map. SSA form is then rebuilt, so that uses after the site take the merge (phi) of the original value and the one read back.
    - Effect (Apple M5 Pro, median time of one run of Richards compiled by greent-tsc, off and on alternately, 9 runs each): with shared types on the shared heap, 40.5 → 31.8 µs on 1 thread and 45.3 → 34.5 µs on 8. With a heap per thread it stays at 30.5 µs.
    - What is lost: each site adds a block out of line. A module with 60 copies of Richards' functions has 5.7% more machine code. Modules without GC have the same machine code as before.
  - The patched call and the NOPs are kept in a `.wasmtime.gcsafepoints` section. `Module::set_gc_safepoints` patches the code while other threads run it.
  - While it patches, the code is writable and not executable. A thread that runs it faults. Wasmtime's trap handler (signal or Mach exception) waits for the patch to end and makes the thread retry the instruction, so no thread runs a half-written instruction.
  - The handler may run after the patch has ended. So it asks whether the code has ever been patched, not whether a patch is in progress.
  - `gc_safepoint` runs the epoch callback. greent's callback yields there, so the thread stops where its frames have stack maps.
- With `GREENT_ASYNC_PREEMPTION=false`, epoch checks stop the threads, as before. Code from LLVM (docs/12), or runs without epochs, are not collected.
- `GcGate` counts the stores that are not stopped. A store counts as stopped when:
  - The thread's task is not being polled. Its fiber has finished suspending, and its wasm activations are saved on the fiber (`trace_parked_fiber_roots` walks them). It suspended outside wasm (a host call, a libcall, an epoch check or a safepoint site), so its frames have stack maps.
  - A task that a signal stopped inside a wasm function (`Park::Unsafe`) counts as not stopped, though. Even while a collection waits, that task is polled and runs until it stops at a safepoint site.
  - While a collection waits, other tasks are not polled (`try_enter` wakes them after it).
- No OS thread blocks while waiting for a collection. The store that collects, and stores waiting for another store's collection, suspend their fibers inside Wasmtime (`StopTheWorld` returns futures).
  - If every worker were blocked waiting, no worker would be left to run the tasks that signals stopped, and the collection would never end. So the workers stay free.
- While a fiber suspends or resumes, Wasmtime moves the activation between the store context and the fiber, so a store doing either counts as not stopped.
  - The previous design left the count at the entry to host calls (call hooks), before the suspension, so a collection could read the move halfway. Under load this lost reference updates (wrong sums) and tripped an assert on a frame with fp 0.
  - A waitqueue wait left the count both in the call hook and at the wait's entry, so each waiter made the count one too low. A collection needed before waking the waiter never ended.
- A store inside a host function counts as stopped too: WASI functions, and the parts an embedder wraps in `embed::outside_wasm`. The trampoline out of wasm writes the last frame to the store context, so a collection walks the frames from there.
  - Before a host function suspends its fiber (`block_on` and the like), the store counts itself again, before the move. If a collection is running, the OS thread blocks until it ends. A running collection waits for no other thread, so it ends even when every worker is blocked.
  - Going back from a host function into wasm, the store counts itself again too. If a collection is running, it waits for its end. If one is only waiting for other threads, the store goes back into wasm and stops at its next safepoint site.
  - A wrapped part runs no wasm and touches no GC objects. WASI functions use only linear memory and host files.
  - Unlike the previous design (call hooks), the store counts itself again before its fiber suspends, so a collection never reads a move halfway.
- Fiber handoff (docs/06) runs other stores' fibers inside one poll. Those stores run within that poll's count (one per OS thread).
  - How each store parked (out of wasm, inside wasm by a signal, collecting) goes in that store's own record (`park_as`). There used to be one per OS thread, so after handoffs the state of the store that parked last was taken for the polled task's. A collection then walked the frames of a store a signal had stopped and crashed, or the count never went back and the collection never ended.
  - A handoff goes only to a store parked out of wasm, and none happens while a collection is waiting.
  - Runs that collect used to turn handoff off. Making QuickJS a GC module took a channel round trip from 0.93 µs to 1.4 µs; now there is no difference (1.0 µs either way).
- The requesting store:
  1. sets `pending`,
  2. patches the safepoint sites in (or, with epoch checks, moves the epoch on),
  3. collects once the count is 0,
  4. patches the sites back to NOPs.
- A thread that a signal reaches while a collection waits does not yield there; it goes on to its next safepoint site.
- If two stores ask at once, the second waits for the first's collection and retries its allocation.

### Checked

Four threads each allocate and drop 20 million structs (several times a 512 MiB semi-space). Meanwhile each keeps:
- a list of 1,000 nodes in a local,
- one node in a per-thread global,
- one node in a shared table.

At the end the test sums them all. With 1 and 4 workers, each run collects 4 times and the sums are right. About 128 KB survives each collection, the size of the lists.

- Running the same test 6 at a time in a loop (competing for CPUs), the previous design failed in 4 of the 6 loops within 25 runs; the current one passes all 150.
- A new test has main allocate enough to need collections while a thread waits on a waitqueue, and wakes it afterwards. The previous design never finished it.
- A new test has main allocate enough to need collections while a thread is stuck opening a FIFO in WASI's `path_open`. `open` returns only once a writer opens the FIFO, which the test does after main's collections. With WASI functions not wrapped, the collections wait for the thread and the test fails after 30 seconds.
- Another has 3 threads sleep 1 µs at a time in `poll_oneoff` (suspending and resuming fibers inside WASI functions) while main, keeping a list of 2 million nodes, collects again and again. With the recount before the suspension removed, it still passed 12 times out of 12. A move is unsafe only during the first few µs of a collection, while it reads the roots; a resume after that is held by `try_enter` until the collection ends. The window is too narrow to hit.
- The test runs with async preemption (safepoint sites) and with epoch checks, on 1 and 4 workers. On 1 worker, signals stop threads inside wasm functions, and the collections wait for those threads to reach a safepoint site. Without that wait, the test failed 3 times out of 3 (an assert where the collection walks frames).
- The vendor test `tests/all/gc_safepoints.rs`:
  - Safepoint sites are not called until patched. Once patched, the callback runs at each function entry and loop iteration; patched back to NOPs, it no longer runs.
  - Patching 400 times while 3 threads run the same code leaves their results right.
  - The first version had the trap handler ask whether a patch was in progress. When the patch ended before the handler ran, the handler treated the fault as an ordinary one and the process died of SIGBUS.

Stopping at safepoint sites against stopping at epoch checks (Apple M5 Pro, 4 threads, medians of alternating runs):

| Workload | Epoch checks | Safepoint sites |
| --- | --- | --- |
| Sum a shared GC array of 1M elements 300 times (a short loop, 9 runs) | 304.3ms | 284.0ms |
| Collatz, reading and writing a shared struct (9 runs) | 577.8ms | 567.3ms |
| Allocate and drop 20 million structs (with collections, 7 runs) | 74.4ms | 77.2ms |

- The shorter the loop, the larger the difference. The collatz loop's time is set by its dependency chain, so the difference is small.
- With many collections, the difference is within the noise. Each collection changes the code's protection twice and flushes the instruction cache.

## Stage 3: waitqueue and thread_local globals

wasm-tools 0.264 cannot read the newer spec, so the wasm-tools crates are vendored in `vendor/wasmtime-src/wasm-tools/` with a patch (`patches/wasm-tools-shared-everything-threads.patch`), and both Wasmtime and greent use them through `[patch.crates-io]`.

### How a waitqueue is represented

A waitqueue is an object in the GC heap (`VMGcKind::WaitqueueRef`) that holds one process-wide unique key (1 to 2³¹−1). `waitqueue.new` takes a key and allocates the object in a libcall (collecting first if there is no room). Waits and notifies read the key from the object.

- It is handled like any other GC reference: reads and writes of fields, globals and tables get the collector's barriers, and it goes in stack maps.
- It is a separate type hierarchy (top `waitqueue`, bottom `nowaitqueue`). It is not a subtype of `eq`, so `ref.eq` does not apply.
- The host sees it as an `anyref` (`Ref::Any`) of type `(shared waitqueue)`.
- Keys are reused. The heap holding the object records its key in `WaitqueueKeys` and returns it to the process-wide free keys:
  - copying: after a collection, the keys of the waitqueues it did not copy (every store's, for the shared heap)
  - DRC: when the reference count drops to 0 and the object is freed
  - null: never
  - with every collector, all of them when the heap is detached (the store is dropped). The shared heap's keys stay until the shared heap itself goes.
- During a wait, the waiting frame does not keep the queue alive. If a collection finds it dead meanwhile, its key is not reused until the wait ends (`waitqueue::Waiting`). Reusing it would let a `notify` on a new queue wake a thread waiting on the old one.
- `waitqueue.new` traps when more than 2³¹−1 queues are alive at once.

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

## Stage 4: component builtins

The component model defines three builtins that make SET threads (🧵② in CanonicalABI.md):

- `thread.spawn-ref $ft` takes a shared function `(ref null $ft)` and an i32, calls the function on a new thread, and returns the new thread's index.
- `thread.spawn-indirect $ft $tbl` takes the function as an index into a shared table; otherwise as `spawn-ref`.
- `thread.available-parallelism` returns how many threads can be expected to run in parallel; it does not change during a component instance's life.

The spec defines a spawn as `thread.new` (make a suspended thread) and `thread.resume-later` (make it ready) in one step. A spawn without `shared` makes a cooperative thread (switching only at set points); with `shared`, a preemptive one that runs in parallel.

### Implementation (`wasmtime-component-spawn.patch`)

Wasmtime implements the component model's cooperative threads (`thread.new-indirect` and friends, part of WASI 0.3) and refused the three SET builtins as "unsupported intrinsic". The spawns are built on those cooperative threads:

- `thread.spawn-indirect`: the `thread.new-indirect` trampoline gained a `spawn` flag; its libcall calls `thread_new_indirect`, then `thread_resume_later`.
- `thread.spawn-ref`: a new libcall takes the function reference (a `VMFuncRef` pointer). Validation fixed its type, so the type check `thread.new-indirect` does is not needed. A null reference traps as an empty `thread.new-indirect` entry does.
- `thread.available-parallelism` returns 1: spawned threads run one at a time in the caller's store.
- wast only parsed `thread.available_parallelism` (underscore); it now also parses the component model's spelling, `thread.available-parallelism`.
- The spec's `shared?` is now read. The binary format has one byte (0x00 or 0x01) right after the opcode; wasmparser 0.264 did not read it and always made the types shared, so it misread binaries that follow the spec.
  - Only with `shared` are the builtin's type and the spawned function `$ft` shared; without it neither is.
  - The table of `thread.spawn-indirect` follows `shared` too. The spec's text says the table is always shared, but a shared table cannot hold functions that are not shared.

### Running `shared` spawns in parallel (`wasmtime-component-spawn.patch`)

The function a `shared` spawn runs is shared, so it can reach only shared state: shared memories, globals and tables, `thread_local` globals, and the `shared` builtins. Handing its core instance to another store as a shared instance (docs/09, `Config::pinned_store_context`) therefore lets it run on another OS thread without touching the component instance's store.

- The trampolines carry `shared`, and the three `shared` builtins have libcalls of their own (`thread_spawn_ref_shared`, `thread_spawn_indirect_shared`, `thread_available_parallelism_shared`).
- These three may be called from another store's thread. The other libcalls enter through `enter_host_from_wasm`, which takes the component instance's store as `&mut`, so they have their own entry, `enter_host_shared`. It uses the running store (found through the pinned register) and takes the component instance only when that store is the component's.
- `thread.spawn-indirect shared` only reads its table (with the pinned store context, tables are not lazily initialized, so reading is enough). The type check is the one `thread.new-indirect` does.
- A component's core modules keep only `thread_local` globals per thread (`Module::component_core`). Only shared functions run on other threads, and validation keeps shared functions off unshared functions, globals, memories and tables, so unshared mutable globals and tables are used only by the component store's thread and need no per-thread copies. An instance can be shared whatever its memories.
  - Core modules run on their own are unchanged: with wasi-threads, unshared functions run on every thread, so mutable globals of a module with a shared memory are per thread.
- The `thread_local` globals of a component's core modules take slots that do not overlap within the component (`Module::thread_global_base`, assigned in module order at the end of the component's translation), so core instances of different modules fit in one store context.
  - A store makes room for the whole component with its first instance, and traces the component's GC reference slots as roots (`Module::component_thread_globals`).
  - A parallel thread's store makes room for the whole component too, since the thread's function may call shared functions of other core instances.
  - A module the component instantiates more than once (`Module::thread_global_copies`) takes one run of slots per instance, after the inline slots, so all of them are in `thread_globals_overflow`. When an instance is created, the store writes where its run starts (bytes into the overflow) into the instance's own `VMGlobalDefinition` of its first `thread_local` global, which holds nothing else since the value lives in the store context (`Module::thread_global_copy_offset`). The module's code adds that offset to the overflow pointer at each access: one more load than a module instantiated once, whose slots the code names directly.
- When a component's instantiation creates a core instance, and the pinned store context is on and the instance can be shared (`Module::check_shareable_instance`; one that needs a GC heap only when the store's GC heap is shared), what other stores need to run it (the module and a `ThreadTemplate`) is kept on the core instance.
- Public API:
  - `component::SharedThreadSpawner`, which the embedder implements: `spawn(SharedThread)` runs the thread in parallel and returns its index; `available_parallelism()` is what `thread.available-parallelism shared` returns.
  - `Store::set_shared_thread_spawner` runs the `shared` spawns of wasm running in that store through the spawner.
  - `SharedThread::prepare(store)` makes a new store adopt the core instance (`Store::adopt_shared_module`) and returns the function to call (`TypedFunc<i32, ()>`) and its argument.
- Without a spawner, or when the core instance cannot be shared, the spawn makes a cooperative thread of the component's store as before. Such a spawn from another store's thread traps.
- `memory.atomic.wait32`, `wait64` and `notify` called from another store's thread find the shared memory through the calling instance's vmctx instead of the store's list of instances (as `memory.grow` does). Before, they looked the stand-in id up in that list and panicked.
- With the pinned store context, a shared table grows without moving its elements, and its new elements are in place before other threads can see them.
  - When it is created, it takes room for its maximum, or for `SHARED_TABLE_ROOM` (2^24) elements if that is smaller or it has none. The room is zeroed memory from the global allocator, which the OS maps as it is touched. The room is as far as the table grows: past it, `table.grow` fails (returns -1, which `table.grow` may).
  - `table.grow` calls `table_grow_shared` instead of `table_grow`. It passes the initial value, so the host fills in the new elements before it stores the new size in the `VMTableDefinition` (with release ordering). Before, compiled code filled them after the libcall returned: a thread could read null from a table whose type has no null.
  - One shared table grows at a time, in any store (a lock in the libcall). As for shared memories, the store's resource limiter is not asked, since it could suspend the thread while it holds the lock.
  - A reader loads the size, then the element. The Spectre guard on table accesses (on by default) makes the element's address depend on the size, so the loads stay in order on weakly ordered CPUs. Without it, a fence follows the bounds check of a growable shared table, except on x86.
  - Tables of continuations take no room and still fail to grow.
  - Before this, `table.grow` on a shared table failed with the pinned store context. Before that, growing it from another store's thread panicked, and growing it from the owning store could leave readers on the old elements.
- Validation allows `call_indirect` and `return_call_indirect` through a shared table of functions: the table's element type is compared with the shared `funcref` (as upstream wasm-tools does). Before, it was compared with the unshared `funcref` and refused, so such a table could only be called through `table.get`, `ref.cast` and `call_ref`. The type and bounds checks are those of unshared tables; `tests/misc_testsuite/shared-everything-threads/call-indirect.wast` checks them from shared and unshared functions.
- In a store with a `WaitqueueParker`, `memory.atomic.wait32` and `wait64` on a shared memory wait on the parker too (`block_on!`), keyed by the atomic's host address with the top bit set, which no waitqueue key (31 bits) has; `notify` goes to the parker as well. Every store using the memory must have the same parker.
- `Store::set_blocking_hook` (`BlockingHook`) is called before the store's wasm blocks its OS thread in a wait (`memory.atomic.wait*`, or a waitqueue wait without a `WaitqueueParker`) and before it goes on. Meanwhile the store runs no wasm and its wasm frames do not change, so a collection of the shared heap may trace them.

### In greent

- Running a component (`src/component.rs`) enables component threading and SET (and the threads, shared memory, function references and GC features it needs).
- Only when the component has a `shared` spawn does greent turn on the pinned store context and give the store a spawner. The spawner runs each thread as a green thread on greent's M:N executor (one worker per CPU). When the thread first runs it gets a new store, and that store gets the spawner too (for spawns from spawned threads).
  - Waits (`memory.atomic.wait*` and waitqueue waits) give up the worker. The component's store and every thread's store have one `Parker` as their `WaitqueueParker`, so a `notify` from any store wakes waits of the others. Timeouts wait on greent's timers.
  - Preemption is asynchronous, as for modules (docs/10): the first spawn starts a ticker thread that every 1 ms signals the workers while tasks wait for one, and a thread's store gives up its worker there (`yield_global`). The component's store does not (it runs on a tokio thread, which gets no signals).
  - With `GREENT_ASYNC_PREEMPTION=false`, or on a target without async preemption, it is by epoch as before: the ticker moves the epoch on every 1 ms, and a thread's store gives up its worker at epoch checks.
  - Fiber stacks come from the same cache as core's (`stack_cache`): with a store per thread, Wasmtime's reuse within a store never applies.
  - 10,000 spawns and joins take about 9 ms (startup excluded; about 140 ms with an OS thread each).
  - Thread indices start at 2^30, so they do not collide with the indices of the component store's cooperative threads.
  - `thread.available-parallelism shared` returns the number of CPUs.
  - When the pinned store context refuses the component (a target without the pinned register), greent builds it again without the pinned store context and runs it with cooperative threads. The refusal comes before `wasi:cli/run` (creating the engine and the component, and instantiating), but when it comes partway through instantiation, the start functions of core instances created before it run again.
  - A parallel thread's trap stops the whole component instance, as the spec says: greent prints the error and ends the process with exit status 1, as for a trap of the main thread.
  - Threads still running when `wasi:cli/run` returns end with the process, as native threads do when main returns, so the component's store is not freed.
- A component whose core modules use GC (struct or array types, or exception tags) gets one shared GC heap per run (stage 2a), given to the component's store and to every parallel thread's store, with the copying collector and GC safepoint sites (stage 2b; with async preemption).
  - A collection (stage 2b) stops every store with the same `GcGate` as modules (`src/runtime.rs`). `Component::set_gc_safepoints` patches the safepoint sites of the component's core modules.
  - A parallel thread's store is counted as a green thread's task (`gated_task`). As for a module's threads, waiting for a collection blocks no worker, and a task a signal stopped inside a wasm function stays counted until it reaches a safepoint site.
  - The component's store runs on a tokio thread and blocks it for collections (`gated_blocking`). Its future runs other fibers of the same store (cooperative threads), so it must not suspend for a collection. In the callback of a safepoint site (or epoch check) and in allocations, it leaves the count and blocks its OS thread.
  - While the component's store is not polled, its cooperative threads' frames are on suspended fibers, which Wasmtime's collection traces too.
  - The previous design had every store block its OS thread for collections. With async preemption, workers blocked waiting would leave no worker to run signal-stopped threads to a safepoint site, so components stopped at epoch checks.
  - A store that blocks its OS thread and turns out to be the collector is counted again after its collection. Counting again before it, it waited for its own collection to end and hung.
- Cooperative threads (spawns without `shared`, or of a core instance that cannot be shared) run when their parent stops, for example in `thread.yield`. A parent that waits without stopping makes no progress.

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
- `ref-test-i31.wast`: `ref.test`, `ref.cast` and `br_on_cast` of a shared `i31`. Until 2026-12-24, tests against `(shared eq)` failed.
- `func-fields.wast`: reading struct fields and array elements of type `(shared func)` and `(shared nofunc)`. Until 2026-12-24, compiling such a read panicked.
- greent's `tests/embed.rs`:
  - Eight threads each add 1 to a shared global 10,000 times with `global.atomic.rmw.add`; the result is 80,000, while an unshared global stays at 10,000 in each thread.
  - `Program::new` refuses a module that uses exceptions and defines a shared global.
  - Three green threads wait on a waitqueue in a shared global; when main calls `waitqueue.notify`, all wake with 0 (notified), on one worker.
  - With nobody notifying, main returning ends the run and leaves no green thread waiting, on one worker and on two.
  - A thread waits (10 s at most) on a queue nothing else refers to. Meanwhile main causes a collection of the shared heap, then makes 1,000 queues and notifies them. The thread's wait ends by timing out (2). Without keeping the key during the wait, a notify on the reused key wakes it with 0 and the test fails.
- `tests/all/waitqueue.rs` (in the vendored Wasmtime, added by greent): with the copying, DRC and null collectors, making and dropping 10,000 waitqueues and collecting leaves only the one kept in a global with a key in use (the null collector gives none back until the store is dropped). The kept queue can still be notified after a collection moved it. Dropping the store gives every key back.
- `tests/misc_testsuite/component-model-threading/spawn.wast`: three threads each from `spawn-indirect` and `spawn-ref` all run while the parent calls `thread.yield`; `available-parallelism` is 1; spawning a null reference traps.
- `guests/wat/component-spawn.wat` (`scripts/check.sh`): through greent's CLI, `wasi:cli/run` spawns 8 threads and checks their sum. Its spawns are `shared`, but the parent calls `thread.yield` while it waits, so it ends with parallel or cooperative threads.
- `guests/wat/component-spawn-parallel.wat` (`scripts/check.sh`): 8 threads of `shared` spawns wait, without calling `thread.yield`, until all 8 have started. Cooperative threads never get past that, so it ends only if they run in parallel. Thread 1 spawns one more from its own thread. Each thread keeps its context in a `thread_local` global across the wait and adds it afterwards (without per-thread copies the sum is wrong; planting that bug makes it fail). The core instance has no memory, and another core instance and `run` have mutable globals.
- `guests/wat/component-spawn-gc.wat` (`scripts/check.sh`): 4 threads of `shared` spawns each allocate and drop 20 million structs (6 collections of the shared heap). Meanwhile each keeps a list of 1,000 nodes in a local and one node in a `thread_local` global, thread 1 puts one in a shared global, and `run` allocates while it waits. At the end everything is summed and checked. Another core instance with a `thread_local` global comes first, so the node global is not in slot 0 (it fails when GC reference slots leave out the base).
- `guests/wat/component-spawn-gc-many.wat` (`scripts/check.sh`): the same with 40 threads, with async preemption and with epoch checks. There are more threads than CPUs, so collections wait while signals have threads stopped inside wasm functions.
- `guests/wat/component-spawn-gc-live.wat` (`scripts/check.sh`): 40 threads keep 50,000 objects each (2 million in all) while making garbage, so every collection copies them all; run with `GREENT_GC_THREADS` 1 and 4 and `GREENT_GC_ALONE=0` (helpers from the start). gc-many runs with `GREENT_GC_ALONE=0` too. Wasmtime's GC, waitqueue and shared tests and the wast suite also pass with `GREENT_GC_ALONE=0`.
  - With signal-stopped tasks not kept counted during collections, it fails 20 times out of 20 (an assert where the collection walks frames).
  - At first both modes failed about once in 20 runs with "GC heap out of memory": a thread woken after another store's collection found the semi-space filled again by the other 39 before it retried, and Wasmtime retries an allocation only once after a collection. Now a store that only waited for another store's collection (`GcStore::waited_for_shared_collection`) asks for a collection again before retrying (modules benefit too); only when its own collection leaves too little does it report running out. After the fix, 40 runs of each pass.
  - On 2026-12-18 the same turned out to happen, rarely, to the thread that did the collection (once on CI's macOS runner, 2 in 930 runs on an M5 Pro): between letting the others go on and retrying its allocation, the others filled the semi-space. The store that collected now takes its own chunk (64 KiB) before they go on (`wasmtime-shared-gc-reserve-chunk.patch`). With a delay of 20 ms put between the two, all 30 runs failed before and all 30 pass now. Allocating an object larger than 64 KiB can still hit it.
  - Run 4 at a time, 25 times each, with no failure. Not counting the parallel threads' stores in `GcGate` makes 10 of 10 runs fail.
- `guests/wat/component-spawn-libcalls.wat` (`scripts/check.sh`): a parallel thread uses the libcalls of the instance the component's store owns: shared memory waits and notifies (both ways), `memory.fill`, `copy`, `init` and `grow`, `set`, `get`, `fill`, `copy`, `size` and `grow` on a shared table.
- `guests/wat/component-spawn-preempt.wat` (`scripts/check.sh`): four times as many threads as CPUs spin, never yielding, until all have arrived. They finish only if spinning threads give up their worker.
- `guests/wat/component-spawn-park.wat` (`scripts/check.sh`): four times as many threads as CPUs wait on shared memory until run notifies them all. A wait that blocked its worker would leave the remaining threads unable to start.
- `guests/wat/component-spawn-instances.wat` (`scripts/check.sh`): core instances of two modules with `thread_local` globals. Eight threads run in parallel (indices 2^30 and up); in each, both globals start at 0 and hold the thread's own values, and `run`'s stay as it set them. It fails when the slots leave out the module's base.
- `guests/wat/component-spawn-copies.wat` (`scripts/check.sh`): one module with two `thread_local` globals instantiated three times. Eight threads run in parallel (indices 2^30 and up); in each, every global starts at 0, and each instance holds the thread's own values; `run`'s stay as it set them. It fails when every instance takes the first run of slots, and when the code leaves out the instance's offset.
- `guests/wat/component-spawn-table-grow.wat` (`scripts/check.sh`): eight threads grow one shared table of non-nullable function references 500 times each by one element, at the same time, and call its newest element and the one their growth added. Every growth returns an old size no other returned, and the table ends 4,000 elements larger. The threads also call through `call_indirect`. It fails 5 of 5 runs when the size is published before the fill (a segfault: a thread reads null; with the `call_ref` calls taken out, `call_indirect` alone traps with `uninitialized element` in 5 of 5 runs), and when the table takes no room up front (elements move).
- `guests/wat/component-spawn-trap.wat` (`scripts/check.sh`): a thread of a `shared` spawn traps while `wasi:cli/run` waits forever. The run ends at once with exit status 1.
- Wasmtime's whole wast suite (1,678 tests) and greent's spec_wast (592) pass.

## Collecting in parallel (2026-12-13, `wasmtime-parallel-gc.patch`)

A collection's time was split into patching in the safepoint sites, waiting for every thread to stop, copying, and patching them out. With many live objects, copying is nearly all of it (40 threads keeping 50,000 objects each: 17–32 ms of copying per collection, under 1 ms for the rest). So a shared heap is now copied by several threads.

- The thread that collects copies the roots and scans 4,096 objects (`GREENT_GC_ALONE`) alone. If that finishes the work, no thread is started; otherwise helpers start in a `std::thread::scope`: `GREENT_GC_THREADS` of them, or the number of CPUs (at most 8).
- Each thread copies into 64 KiB blocks of the new semi-space it takes (a big object takes just its size) and scans what it copied from a stack of its own. With a thread waiting and two or more objects on its stack, it hands half over. A linked list only advances one object at a time, so the threshold is low (at 64, 40 lists were never split).
- Two threads never copy one object: they race to set the low bit of its size atomically (sizes are multiples of `ALIGN`); the header's 26 reserved bits are taken by the copied bit and trace info. The winner copies, writes the forwarding reference, then sets the copied bit, which losers wait for.
- Taking 64 KiB at a time leaves gaps in the new semi-space. Nothing walks a shared heap's semi-space linearly after a collection, so that is fine; but live objects that nearly fill a semi-space may not fit with the gaps (up to threads × 64 KiB), and the collection then fails with an error.
- Each thread collects its externrefs and waitqueue keys; one thread links them at the end.
- A heap that is not shared (a module without threads) still uses Wasmtime's single-threaded copying.

Measured on a guest shaped like `guests/wat/component-spawn-gc-live.wat` with 8 million live objects (M5, total over 20-some collections):

| | copying, total |
| --- | ---: |
| Wasmtime's single-threaded copying | 2,498 ms |
| this patch, 1 thread | 1,218 ms |
| 2 threads | 764 ms |
| 4 threads | 381 ms |
| 6 threads | 301 ms |
| 8 threads | 273 ms |

One thread is faster too: headers and sizes are read through raw pointers, with fewer `Result`s and bounds checks per object. gc-many, with few live objects, still takes 0.1–1 ms per collection.

## Collecting the young objects alone (2027-01-01, `wasmtime-generational-gc.patch`)

Every collection copied all live objects, so with a large live set a program that makes garbage spent half its time copying. Most objects die young, so a shared heap now has a young part, and most collections copy only what lives in it.

- The young part is 128 MiB (`copying::YOUNG_MAX`) in front of the two semi-spaces, which are now the old part. Stores take their 64 KiB chunks from it. An object larger than 32 KiB goes to the old part directly.
- When the young part is full, the threads stop as before. The roots and what old objects refer to are copied to the end of the active semi-space, and the young part is empty again. The whole heap is copied to the other semi-space only when the old part has little room left, or none for a large object.
- **References from old objects to young ones** are found through a card table, one byte per 512 bytes of heap, mapped in front of the heap with a table of where the object covering each card starts. After storing a reference in an object that exists already, compiled code compares the field's and the value's address with the young part's end, and marks the card if the field is old and the value young. Initializing a new object needs no mark. The host marks the cards of every object it gets to write.
- Copying threads leave gaps in the old part, which are filled with an object without references, so that a card's objects can be walked.
- How much of the young part is used follows how much survives: a quarter of it when less than 1/32 survived (at least 8 MiB per thread, for 2 to 8 threads), which keeps it in the caches, and twice as much when more than 1/8 did. It starts with 4 MiB. In a nearly full heap it is a third of the free room.
- When more than half survived, copying it costs more than it saves. Stores then take their chunks from the old part, as without a young part, for the next 64 MiB. After that 1 MiB of the young part is tried; each time in a row that fails, twice as much is allocated in the old part before the next try, up to 512 MiB (`wasmtime-generational-gc-survival.patch`, `wasmtime-generational-gc-retry.patch`). Without this, a program whose objects nearly all survive took 1.5 to 1.6 times as long.
- For such a chunk in the old part only its start is recorded, and what is left of it is filled when the store leaves it. A collection that finds a marked card there walks the chunk from its start. That is slow (4 us per card in splay on an M5 Pro), so a try uses only 1 MiB, before many cards are marked. The walk records where each object starts, once per object (`wasmtime-generational-gc-large-array.patch`); doing it again for every marked card made filling one array with 6 million new objects take 1.5 s instead of 0.1 s.
- **Stopping the threads** patched every safepoint site in and out, about 0.6 ms per collection. Threads that allocate stop by themselves when they need a chunk, so the collecting thread now waits up to 50 us for that, and patches only if one has not stopped.
- `GREENT_GENERATIONAL_GC=false` turns it off. `GREENT_GC_YOUNG=<bytes>` fixes how much of the young part is used, for tests.

### The stopped threads share the collection (2027-01-02, `wasmtime-gc-together.patch`)

A TypeScript program that makes garbage while 2 million objects stay live ran only 1.8 times as fast on 4 threads of a Neoverse N2 as on one. The same work in 4 processes ran 2.7 times as fast. There were two causes.

- **The other threads only waited during a collection.** When the collecting thread has scanned the roots and 256 objects without finishing, it now offers the work in `GcHelpers`. A thread stopped for the collection scans cards and objects instead of sleeping, and then goes straight on with its own store. It waits at most 100 us for the collection to start, or to end. It gives way when other tasks wait for a worker, or when a signal has stopped a store inside wasm. A collection that nobody helps with, and one of the whole heap, still start helper threads.
- **Chunks of the young part went to another thread after every collection.** What is in a chunk is still in the caches of the CPU that used it last. Fetching it from there made the program take 1.45 times the CPU time on N2. Each chunk now remembers the OS thread that had it last and goes back to it after a collection. A thread with none left takes another thread's.
- The last 256 KiB of the young part are given out 8 KiB at a time, if 2 MiB or more of it is used. That shortens the wait for a thread that has just taken a whole chunk.

Time on 4 threads relative to before, on GitHub runners (x86: 2 cores, 4 threads):

| | Neoverse N2 | Xeon 6973P-C | Xeon Platinum |
| --- | ---: | ---: | ---: |
| garbage, 2 million objects live | 0.61–0.62 | 0.85 | 1.03 |
| the same, about 10 times as long | 0.58 | 0.90 | 1.01 |
| the same with 64 threads | 0.69–0.70 | 0.90 | 0.98 |
| garbage only | 0.68 | 0.99 | 1.01 |
| building trees | 0.93–0.94 | 1.01 | 1.00 |

With one thread and 2 million objects live it takes 1 to 2% longer.

### Programs without threads (2027-01-01, `wasmtime-generational-gc-one-store.patch`)

A module that uses exceptions and no shared globals or tables does not share its instance, so its store has a GC heap of its own. TypeScript programs without `go` are like that. They used Wasmtime's collector, which copies every live object each time. Now such a store makes a generational heap for itself.

- It is the heap described above with one store in it: a collection has no other threads to stop, and the code needs no safepoint sites.
- The heap spans nearly all that 32-bit references reach, two semi-spaces of about 1.9 GiB, so that as much can be live as before. Untouched pages take no memory. `--max-memory-size` limits it too, to no less than about 40 MiB.
- In so large a heap the old part would hardly ever fill up. It is therefore also collected as a whole once it reaches 128 MiB or 4 times what the last such collection left, whichever is more. Peak memory is then less than before for programs with much live data, and more for those that keep objects just long enough to reach the old part.
- Not for modules that import `thread-spawn`, where each thread would map such a heap, nor for those whose function types, globals or imported tables mention `externref`: the heap cannot free what the host put there. They keep Wasmtime's collector.
- A module with GC types and without exceptions still uses a shared heap, without threads too. Giving it a heap of its own made splay take 1.23 to 1.33 times as long, since that collected the whole heap once and the shared one does not.

Time relative to Wasmtime's collector, and peak memory, on 24 GitHub runners (Xeon 6975P-C, 6973P-C and 8370C, EPYC 7763, 9V45 and 9V74, Neoverse N2; the median of each CPU model):

| | time | peak RSS |
| --- | ---: | ---: |
| garbage only | 0.59–0.76 | 32 → 54 MB |
| garbage, 4 million objects live | 0.32–0.62 | 2,080 → 634 MB |
| building trees | 0.41–0.64 | 160 → 150 MB |
| 6 million new objects in one array | 0.48–0.89 | 290 → 468 MB |
| filtering and sorting records | 0.83–0.98 | 96 → 332 MB |
| strings | 0.92–1.03 | 160 → 167 MB |
| hello | 0.87–1.00 | 26 → 26 MB |

## Modules that write shared tables (2026-12-13, `wasmtime-shared-table-writes.patch`)

A C program (QuickJS) cannot keep a GC reference in linear memory, so it holds a shared struct by the index of a shared table's element (a handle). Making a handle writes the table with `table.grow` or `table.set`.

On the shared instance, a module that writes its tables keeps them per thread (docs/09, `per_thread_tables`). That decision did not look at which table was written, so a module writing only a shared table got per-thread tables, and since a shared table cannot be one, greent refused to run it. Now only writes to an unshared table the module defines make its tables per thread. Every thread reads and writes the same shared table.

`guests/wat/shared-struct-handles.wat` (`scripts/check.sh`): the main thread makes a counter struct and puts its handle in memory. 8 threads add to the counter 100,000 times each through the handle, push a node of their own onto the counter's list with a compare-and-swap, and take a handle for the node. Each then allocates 8 million garbage structs so that the shared heap is collected. Finally the counter, the list's length and contents, and that every thread's handle still finds its node are checked. Without the patch greent refuses to run it. With more garbage the peak RSS stays at 1.1 GB (about 7.6 GB without collection).

## Shared structs from C programs (`greent.ss_*`, 2026-12-13)

A C program cannot write GC instructions. When a module imports `greent.ss_*`, the rewrite (`src/rewrite.rs`) adds the functions, types and shared table of `src/shared_struct.wat` to it, and its calls to those imports call the added functions instead. The imports stay, defined by greent as functions that trap, so no function index moves.

It is on by default; `GREENT_SHARED_STRUCTS=false` turns it off. Without the shared instance, without epochs or with `GREENT_LLVM=true`, the shared GC heap cannot be collected, so it is off by default (and without the shared instance it is not added even when asked for). Off, `ss_available` returns 0 and the other `ss_*` trap.

The added code makes the module a GC module, which gets safepoint sites at function entries and loop heads, so it runs the sites' NOPs even when no shared struct is used. It used to cost more, so it was off by default. With the four changes below, there is little difference left (Apple M5 Pro, QuickJS).

| Measured | Off | On, before | On, now |
| --- | --- | --- | --- |
| fib(32) instructions | 4.03 G | 4.35 G (+7.7%) | 4.14 G (+2.7%) |
| fib(32) cycles | 0.63 G | — | 0.63 G (under 1% apart) |
| Channel round trip | 1.0 µs | 1.4 µs | 1.0 µs |
| Starting 1,000 Workers, instructions | 2.92 G | 3.44 G (+17%) | 3.00 G (+3%) |
| Starting 1,000 Workers, max RSS | 173 MB | 191 MB | 175 MB |
| `Atomics.load` on a typed array | 28 ns | 40 ns | 29 ns |

- Safepoint sites pass no vmctx, and a function that calls nothing has none at its entry ("In greent: stopping every thread").
- Collections no longer turn fiber handoff off (the same section).
- A Worker does not create `Atomics` at start: creating it creates every typed array too. `Mutex` and `Condition` are added when it is first read (`JS_GetLazyAtomics`).
- `Atomics`' functions are not wrapped. QuickJS's `Atomics` calls a hook (`JS_SetAtomicsHook`) only when the first argument is an object but not a typed array, and the hook handles shared structs.


Even with `GREENT_LLVM=true`, a module whose shared GC heap is collected is compiled with Cranelift: LLVM's code has neither safepoint sites nor stack maps, so the heap would fill up uncollected.

- The program holds a struct by a handle, an element of the shared table. It gets handles with `ss_grow` and empties one with `ss_clear` when done.
- `ss_new(id, layout, field count, handle)` makes a struct. `id` and `layout` are numbers the program chooses; `ss_id`, `ss_layout` and `ss_len` read them.
- A field is one reference, so another thread reads a written value whole.
  - undefined is null.
  - An integer of 30 bits is an `i31`; any other number is a struct holding the f64.
  - null, false and true are odd `i31`s.
  - A string is a UTF-16 array that is never changed after it is made (`ss_str_new`, `ss_str_len`, `ss_str_read`).
  - A struct is referenced as it is.
- `ss_get` returns the kind (undefined, null, false, true, number, string, struct). It writes a number to `out` as an f64. It puts a string or struct in handle `dst` and writes its length or id to `out`.

`guests/wat/shared-struct-imports.wat` (`scripts/check.sh`) uses only i32 and f64. Each of 8 threads:

1. writes numbers (the edges of the `i31` form, -0 and NaN among them) and the special values to its field of a root struct, and reads them back;
2. makes a child struct, puts it in that field, and empties its own handle, so only the root keeps the child;
3. allocates 1 million garbage structs so that the shared heap is collected;
4. reads the child again through the root.

The main thread then checks a string. With 5 times the garbage the peak RSS stays at 1.1 GB.

### QuickJS's `SharedStructType` (`guests/quickjs/shared-struct.patch`)

```js
const Point = new SharedStructType(["x", "y"]);
const p = new Point();   // fields are undefined
p.x = 1;
worker.postMessage(p);   // the worker reads and writes the same p
```

- The fields are accessors on the prototype, and a struct is not extensible. Storing a symbol, a BigInt or a plain object throws a TypeError.
- Each thread keeps one JS object per struct (a table by the struct's id), so the same struct is `===` whether it was read from a field or received in a message.
- A JS object holds a handle, kept in a reference-counted block like a channel's, and messages carry the block the way they carry channels. When its last reference goes, the handle is emptied and goes back to a free list that all threads share.
- Layouts (lists of field names) are registered in a table all threads share. A thread makes a layout's prototype the first time it needs it.

Speed (Apple M5 Pro, one thread, mean of 1 million):

| Operation | Time |
| --- | --- |
| writing a field (`p.x = i`) | 33 ns |
| reading a field | 35 ns |
| `new P()` | 65 ns |
| writing a plain object's property (for comparison) | 9 ns |

8 Workers doing 1 million `new P()` each take 82–104 ms (one takes 66 ms). The first version took 4,406 ms, because threads fought over three shared things in the guest:

1. It took a global lock on every `new` to read the field count. The count and the prototype are now kept by the constructor.
2. It allocated the reference blocks with wasi-libc's `malloc`, whose lock all threads share. Freed blocks are now reused by each thread.
3. It took handles and ids one at a time from a shared place. Each thread now takes them 64 and 1,024 at a time.

Waking threads that had stopped on those locks kept the scheduler busy (59 s of CPU with 8 threads). After the fixes `shared-struct.js 8 1000000` takes 0.28 s instead of 5.3 s.

In `guests/quickjs/js/shared-struct.js` (`scripts/check.sh`), 8 Workers each write a node of their own into one root struct, with a link back to the root. Each then allocates 1 million garbage structs. Finally the main thread checks every value they wrote (a string, 2^40, 0.5, -0, null, true) and the identities.

### `Atomics`, `Atomics.Mutex` and `Atomics.Condition`

The API is V8's experimental one (the TC39 shared structs proposal).

```js
Atomics.compareExchange(p, "x", 1, 2);   // a field, by name
const m = new Atomics.Mutex(), c = new Atomics.Condition();
Atomics.Mutex.lock(m, () => { while (!ready) Atomics.Condition.wait(c, m); });
Atomics.Condition.notify(c);
```

- `Atomics.load`, `store`, `exchange` and `compareExchange` work on a field when their first argument is a shared struct. QuickJS handles other arguments as usual. With shared structs off, `Atomics` is left as it is.
- `compareExchange` compares as JS `===` does: numbers and strings by value, the rest by identity. If another thread writes between the comparison and the write, it reads again (`ss_cas`).
- `Atomics.Mutex` has the static functions `lock(m, f)`, `tryLock(m, f)`, `lockWithTimeout(m, f, ms)` and `isMutex(x)`.
  - `tryLock` and `lockWithTimeout` return `{ value, success }`.
  - `lock` throws a TypeError in the thread that holds the mutex. `tryLock` and `lockWithTimeout` fail instead.
  - The mutex is unlocked even when `f` throws.
- `Atomics.Condition` has the static functions `wait(c, m, ms)`, `notify(c, count)` and `isCondition(x)`.
  - `wait` returns false if it timed out, and throws a TypeError if the thread does not hold the mutex.
  - `notify` returns how many it woke.
- Mutexes and conditions live in the shared GC heap as structs do. Fields can hold them, and messages carry them.
- A mutex works as a futex does. Its state is 0 (free), 1 (locked) or 2 (locked, maybe waited for). It waits with `struct.wait` and wakes with `waitqueue.notify`.
  - A thread that has waited takes the mutex only as 2. Otherwise its unlock would not wake the next waiter.
  - A waiting green thread gives up its worker, so other Workers go on even on one OS thread.
- `Condition.wait` reads the notification count, unlocks the mutex and waits only while the count is unchanged. A notification between the unlock and the wait is not lost.

Speed (one thread, mean of 1 million):

| Operation | Time |
| --- | --- |
| `Atomics.load(p, "x")`, `Atomics.store` | 71 ns |
| `Atomics.compareExchange(p, "x", ...)` | 85 ns |
| `Atomics.Mutex.lock(m, f)` (free) | 42 ns |
| `Atomics.load` on a typed array | 29 ns (28 ns with shared structs off) |

In `guests/quickjs/js/shared-struct-atomics.js` (`scripts/check.sh`), 8 Workers repeat 50,000 times:

- adding 1 to one number in the mutex, and every 1,000 times lengthening a string;
- adding 1 to another number with `compareExchange`;
- making garbage, so that the heap is collected.

The main thread waits for all of them on a condition and checks that no update was lost. Without the locks, 250,000 of 400,000 updates were lost.

### Collections and stack compaction

greent compacts the fiber stack of a thread that has been parked for a while: it copies the live part to the heap and returns the pages to the OS (`GREENT_COMPACT_MS`). A collection reads the frames on parked threads' stacks and updates their references. On a compacted stack it read the returned pages (zeros) and crashed: every time a collection ran while QuickJS Workers waited.

Now, once a collection has stopped every thread, it first copies every compacted stack back, then traces the roots (`Executor::pause_compaction`). Nothing is compacted until the collection ends. A lock per stack keeps the compactor, a worker restoring a stack before running it, and the collection apart.

## What is left

- Patching the safepoint sites changes the protection of the whole code and flushes the instruction cache, so a collection costs more the larger the code.
- One large array is scanned entirely by one thread.
- The component's store stays counted while its host functions (wasmtime-wasi) run; while one runs long, collections wait.
- A stopped store in the middle of nested activations (host → wasm → host → wasm) whose fiber is not suspended (it waits on another worker) has only its youngest activation traced. greent's threads do not nest.
- The table of host data behind `externref`s stays per store, so an `externref` the host created reads as something else on another thread (greent gives the guest no `externref`s).
- With the pinned store context a shared table grows no further than 2^24 elements, and a shared table of continuations does not grow.
- Of an embedder's host functions, only the parts wrapped in `embed::outside_wasm` count as stopped. While a thread stays long in an unwrapped host function, collections wait.
- At most 2³¹−1 waitqueues can be alive at once per process (keys are reused).
- The text form of a shared element segment is a bare keyword (`(elem shared ...)`); the proposal has not settled the syntax yet.
