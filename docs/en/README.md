# Research notes

English translations of the notes in `docs/` (the Japanese originals). They are in the order they were written, and later notes sometimes correct earlier ones.

| note | what it covers |
| --- | --- |
| [01 Status of Wasmtime features](01-wasmtime-status.md) | Async fibers, epoch interruption and shared memory in Wasmtime 51, checked against the source and a preemption probe |
| [02 wasi-threads as the base for green threads](02-wasi-threads-as-green-threads.md) | Running each wasi-threads thread as a Store on a fiber, and rewriting `memory.atomic.wait` into a host import, and first measurements |
| [03 Why pingpong gets slower with more workers](03-pingpong-slowdown.md) | Isolating the cause; the main one was an RwLock in `SharedMemory::data_size()` that every core wrote to |
| [04 The plateau at 6 workers and the cost of one park](04-plateau-and-park-cost.md) | Collisions in the park table, and a layer-by-layer breakdown of one park |
| [05 Making it as fast as possible](05-chasing-the-floor.md) | `block_on_poll`, the Go-style executor and the other changes, with measurements |
| [06 Direct fiber handoff](06-fiber-handoff.md) | Switching from one fiber to the next without going back through the scheduler |
| [07 Comparison with other runtimes](07-runtime-comparison.md) | Native, Wasmtime 46, component-model cooperative threads, and why the epoch check looked expensive (Cranelift register allocation) |
| [08 Memory per blocked thread](08-memory-per-thread.md) | Native, wasmtime 46 and greent with thousands of waiting threads; the breakdown, and the extra page per thread that wasi-libc's `malloc` writes |
| [09 One Instance shared by every thread](09-shared-instance-design.md) | The design, the pinned register that holds the store context, sharing the main thread's Instance with every thread's Store, and what is left per idle thread |
| [10 Preemption by signal](10-async-preemption-design.md) | What the epoch check costs in short loops, stopping wasm with SIGURG and restoring every register, why that is safe, and the results |
| [11 Less memory per waiting thread](11-per-thread-memory.md) | What a waiting thread still costs, saved stacks as differences from a template, a module registry shared between stores, and a flaw in the earlier memory measurements |
| [12 Compiling wasm functions with LLVM](12-llvm-backend.md) | How much of the gap to native is wasm32 and how much Cranelift, why tuning Cranelift did not help, and an LLVM back end for defined functions plugged into Wasmtime |
| [13 Running JavaScript with QuickJS](13-quickjs.md) | Octane on QuickJS natively and on greent, where the gap comes from (dispatch, spills, wasm32 addressing), a comparison with wasm2c, and LLVM's compile time |
| [14 Where zstd's gap comes from, and prefetching](14-prefetch.md) | Profiling zstd per function on CI runners, the missing prefetches as most of the gap to native, and `greent.prefetch`, which LLVM compiles as a prefetch instruction |
| [15 Running TypeScript in parallel with Workers](15-typescript-workers.md) | QuickJS Workers as green threads, TypeScript through `greent.strip_types`, memory per Worker from 194 to 118 KB (arenas, intrinsics created when used, why atoms are not shared), scaling, the Web Worker API and `node:worker_threads`, tasks with `go()` (about 3.2 KB per waiting task), channels between them, and the per-thread gap to native |
| [16 Embedding greent as a library](16-embedding.md) | The `embed` API for Ayu's CLI: `Program` / `Options` shared with the CLI, an `Embedder` with type-erased state per thread, traps in spawned threads, stopping a run (waking parked threads, freezing threads under signal preemption), `call_aside`, `blocking`, and the limits |
| [17 shared-everything-threads](17-shared-everything-threads.md) | A reference implementation of the proposal: shared types, globals and tables, the global, table, struct and array atomics in Cranelift, validation wasmparser lacks, and shared globals on greent's shared instance |
| [18 javascript-compiled-at-run-time](18-javascript-compiled-at-run-time.md) | NightMonkey's in-process compile as greent host calls (`--features night`): SpiderMonkey in wasm asks greent to compile its scripts after the top level ran, 2.3 to 16 times QuickJS on Octane |
| [19 Compiling typed TypeScript ahead of time](19-typescript-compiler.md) | `crates/greent-tsc`: why a compiler of our own (hand-written wasm reaching Node on Richards, the existing tools), integer versions with a fall back to f64, classes as WasmGC structs, and the milestones |
| [20 A common base for JavaScript](20-javascript-base.md) | `base.rs`: classes and constructor functions of untyped JavaScript as functions with ordinary prototype objects, which classes stay on the fast path, shapes, and what packages and tests give |

The decisions about greent's direction, with their reasons, are in [decisions.md](decisions.md).
