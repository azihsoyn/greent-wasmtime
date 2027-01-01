# Decisions

Decisions about greent's direction, newest first, with their reasons and where the details are.

## 2027-01-01 Untyped JavaScript moves to a common base

- **Decision**: stop adding passes for each way of writing. Every way becomes one form that follows the specification, and only classes that are certain stay on today's fast path
- **Reason**: the passes depend on each other's order, and the number of new packages that work does not rise. In a trial with no fix for any program, 92% of a sample of the tests and 11 of 20 packages worked
- **Details**: `20-javascript-base.md`

## 2026-12-30 When greent-tsc is complete

- **Decision**: greent-tsc is complete when all five of these hold:
  1. The main npm packages give the same results as in Node.
  2. Of 20 packages tried for the first time, 16 work without a change to the compiler.
  3. It never gives a different result silently. What it does not support is an error.
  4. TypeScript runs in parallel on several cores, also in practical programs.
  5. Its speed holds up against Node.
- **Why**: There was no end line. The number of packages that work after fixes for them does not tell how many programs that nobody has tried yet work.
- **Not required**: All of TypeScript and JavaScript, all of test262, and features with few uses (decorators, `Intl` for languages other than English and Japanese). A JIT is built only if measurements show that it is needed.
- **Details**: [19](19-typescript-compiler.md)

## 2026-12-23 greent-tsc makes every object shared in programs that use threads

- **Decision**: A TypeScript program that uses threads gets shared types for all its structs and arrays, and runs on the shared GC heap. A program without threads keeps unshared types, as today.
- **Why**: Shared types themselves had no measurable cost. With everything shared, there is no split between objects that can be passed to another thread and objects that cannot, and nothing to convert when passing one.
- **What is lost**: On the shared GC heap, Richards takes about 30% longer on one thread, because the code writes references to the stack and reads them back at each place where a collection can stop the thread. Reducing that is separate work. (Later the same day: about 4%, with `wasmtime-cold-safepoints.patch`, docs/en/17.)
- **Details**: [19](19-typescript-compiler.md)

## 2026-12-18 Builds with LLVM use its code from the second run on

- **Decision**: A greent built with `--features llvm` runs a module on Cranelift's code first, then compiles it with LLVM into the cache for the next runs. `GREENT_TIER=false` turns it off. Builds without LLVM stay on Cranelift. For builds with LLVM, this replaces the opt-in of 2026-12-08.
- **Why**: QuickJS and zstd take 7–17% less time, and no benchmark got slower. Cranelift's gap is spread over many functions, so no single fix to Cranelift closes it.
- **What is lost**: LLVM's code is less verified than Cranelift's, and its NaN bit patterns can differ from the specification. Turn it off for modules you do not trust.
- **Details**: [12](12-llvm-backend.md)

## 2026-12-15 greent caches compiled code itself

- **Decision**: Stop using Wasmtime's cache, and use greent's own cache, keyed by the module before the rewrite. A hit skips the rewrite and the compile, and maps the code from the file. Past 512 MiB, the modules used longest ago are removed.
- **Why**: Wasmtime's cache is keyed by the rewritten module, so every start ran the rewrite, and reading from the cache spent time decompressing. A 2.7 MB Go module started in 56 ms on greent and 21 ms on the Wasmtime CLI. It now starts in 16.5 ms.
- **Details**: #187

## 2026-12-15 Modules that define GC types get Wasmtime's GC heap and inlining

- **Decision**: A module that defines struct or array types itself gets Wasmtime's default GC heap (4 GiB reserved, a guard, never moving) and is compiled with Cranelift's inlining. Other modules are unchanged.
- **Why**: In greent-tsc's Richards, every field read checked the GC heap's bounds. With the change it went from 84–91 µs to 42 µs, level with Node (43.3 µs). The small GC heap keeps modules that use exceptions (Ayu) from reserving 4 GiB for every thread, so they keep it.
- **Details**: [19](19-typescript-compiler.md), #186

## 2026-12-14 Make untyped JS fast with the same compiler

- **Decision**: greent-tsc's milestones gain three steps for JS without type annotations: inferring types over the whole program, guards and a way back where an inference is wrong, and, after measuring what those leave, compiling at run time inside greent (a JIT).
- **Why**: JS without type annotations does not get faster through the typed-TypeScript path alone. With inferred types it compiles the same way.
- **Details**: [19](19-typescript-compiler.md)

## 2026-12-14 Build our own TypeScript compiler (greent-tsc)

- **Decision**: Write a compiler, in Rust with swc, that compiles typed TypeScript ahead of time to wasm with WasmGC.
- **Why**: Hand-written wasm showed Richards can reach Node and Bun. Of the existing tools, js2 needs Node, Wasmnizer-ts has stopped, and Static Hermes does not emit wasm.
- **Details**: [19](19-typescript-compiler.md)

## 2026-12-13 Aim to be fastest in every use

- **Decision**: Pick what to compare against for wasm computation, single-threaded JS, coordination between threads, and I/O, and close the largest gap first.
- **Compared against**: Wasmtime, Wasmer, WAMR and V8 for wasm computation; Node and Bun for single-threaded JS; Go for coordination between threads; Go's net/http and Bun for I/O.

## 2026-12-13 Two JS engines: QuickJS and NightMonkey

- **Decision**: Use QuickJS for many light threads, and NightMonkey (SpiderMonkey compiling to wasm while it runs) for a single heavy computation.
- **Why**: A QuickJS Worker costs about 145 KB and 35 µs; a NightMonkey instance about 11.7 MB and 0.9 ms. On Octane, NightMonkey is 2.3 to 16 times as fast as QuickJS. Embedding V8 was rejected because it would give up running inside wasm, which greent is built on.
- **Details**: [18](18-javascript-compiled-at-run-time.md)

## 2026-12-09 Components run in parallel as separate instances

- **Decision**: `greent serve` creates a component instance per request and spreads them over all cores with greent's M:N scheduler.
- **Why**: The Component Model specification allows only cooperative threads inside one instance and expects parallelism from independent instances on separate threads. Rejected: running the cooperative threads on greent (still one core), and implementing shared-everything-threads ahead of time (no compiler support).
- **Details**: [16](16-embedding.md)

## 2026-12-08 Cranelift by default, the whole specification supported

- **Decision**: Cranelift is the default. LLVM (`GREENT_LLVM=true`) stays as an opt-in for trusted code and as a reference that shows where Cranelift's code differs. greent supports all of the wasm and WASI specifications without losing speed: modules that use newer features take a separate path, and the machine code of today's fast path does not change.
- **Why**: Cranelift's safety rests on Wasmtime's fuzzing and verification. The LLVM path does not handle SIMD, GC, exceptions or tail calls, among others.
- **Order**: running wast through greent's path, then multi-memory, then WASI 0.2 and 0.3, then memory64. memory64 came last because few use it and its bounds checks make it slow.
- **Details**: [12](12-llvm-backend.md)

## 2026-12-08 Ayu's performance first

- **Decision**: Performance work puts Ayu's modules running fast on greent first.
- **Why**: Ayu makes greent its default runtime. Whether TypeScript would finally run on QuickJS was not decided at the time.

## 2026-12-06 Ayu embeds greent as a library

- **Decision**: The `ayu` command embeds greent as a library, and `ayu run` runs on greent's M:N scheduler. A distributed program packs the compiled wasm and greent's runtime into one file. No native code is generated.
- **Why**: Ayu's spawn, channels and join are built on `atomic.wait` and `notify`, so greent's M:N scheduler applies as is. Capabilities, the data-race guarantees, and recording and replay rest on wasm.
- **Details**: [16](16-embedding.md)

## 2026-12-02 The end goal is multithreaded TypeScript

- **Decision**: What greent is for is running TypeScript code in parallel on several cores; the M:N runtime for wasi-threads is the means. Performance comes first, then the TypeScript and WASI work.
- **How**: This is a research project, so ideas are not dropped because they would be hard to upstream, are large patches, or change the design. The fastest option wins, but every unsafe assumption is argued in the design and checked by tests.
