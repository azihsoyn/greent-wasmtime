<p align="center"><img src="assets/logo.svg" width="160" alt="greent logo: a cup of green tea whose steam rises as three intertwined threads"></p>

# greent-wasmtime

**greent** runs WebAssembly threads as green threads (and, yes, it reads a bit like green tea) on top of [Wasmtime](https://github.com/bytecodealliance/wasmtime).

It runs unmodified WASI preview 1 programs. For `wasm32-wasip1-threads` programs (Rust `std::thread`, C pthreads), it schedules the threads M:N: many Wasm threads on a few OS threads. Each Wasm thread runs on a Wasmtime async fiber. `memory.atomic.wait` parks only the fiber, not the OS thread, and threads that never block are preempted: by a signal on aarch64 and x86_64, by an epoch check elsewhere.

> **Status: research project.** This is not an official Bytecode Alliance or Wasmtime project and is not affiliated with them. It depends on a patched Wasmtime (a pinned commit of `main`), implements WASI preview 1 (TCP only through listening sockets handed in with `--tcplisten`, as preview 1 has no `connect`), and the direct fiber-to-fiber switch is implemented for aarch64 and x86_64 (other targets fall back to switching through the scheduler). The research notes are in [`docs/en/`](docs/en/README.md) (English) and `docs/` (Japanese, the originals).

## Results

The current numbers, natively against greent, are in [docs/benchmarks.md](docs/benchmarks.md) (`scripts/standing.py`). The tables below were measured at different times, some against Wasmtime 46.

All numbers below are guest-measured medians on an 18-core Apple Silicon machine. Every runtime runs the same C pthread program (`guests/cbench`). "wasmtime coop" is Wasmtime main running component-model cooperative threads (WASIp3), which run on one core.

| workload | native | wasmtime 46 (1:1 threads) | greent, 8 workers | wasmtime coop |
| --- | --- | --- | --- | --- |
| pingpong, 100 pairs x 1,000 round trips (mutex + condvar) | 507 ms | 628 ms | 5.0 ms | 89 ms |
| spawn + join 2,000 threads | 27.5 ms | 35.4 ms | 6.4 ms | 7.1 ms |
| spawn + join 10,000 threads | 333 ms | 158 ms | 29.9 ms | 33.8 ms |
| Mandelbrot 1600x1200, 8 threads | 198 ms | 199 ms | 202 ms | 1,575 ms |

The same benchmark on GitHub Actions runners (4 CPUs, so greent runs 4 workers; shared runners, so treat the numbers as rough; `.github/workflows/bench.yml`):

| workload | Linux x86_64: native | wasmtime 46 | greent | Linux aarch64: native | wasmtime 46 | greent |
| --- | --- | --- | --- | --- | --- | --- |
| pingpong, 100 pairs x 1,000 round trips | 169 ms | 634 ms | 26 ms | 156 ms | 648 ms | 24 ms |
| spawn + join 10,000 threads | 194 ms | 640 ms | 58 ms | 279 ms | 842 ms | 66 ms |
| Mandelbrot 1600x1200, 8 threads | 538 ms | 546 ms | 533 ms | 532 ms | 717 ms | 719 ms |

On the aarch64 runner, Wasmtime 46 is as far from native as greent on Mandelbrot, so the gap there is in the generated code, not in the scheduler. Without direct fiber handoff (`GREENT_HANDOFF=false`), greent's pingpong takes 34 ms on x86_64 and 29 ms on aarch64; the workflow measures both in the same run.

### Thread-per-connection servers (C10K)

`guests/cbench/echo.c` is an echo server written the plain blocking way: `accept`, then one pthread per connection doing `recv` / `send`. The client (`examples/echo_load.rs`) opens and holds every connection before any data flows, then each connection echoes 1,000 bytes at once. Linux aarch64 in Docker on the same machine (18 CPUs), `scripts/c10k.sh`, median of 3 runs:

| connections | native: open / echo / RSS | greent, 1 worker | greent, 18 workers |
| --- | --- | --- | --- |
| 10,000 | 1.17 s / 135 ms / 120 MB | 1.15 s / 164 ms / 214 MB | 1.18 s / 75 ms / 202 MB |
| 30,000 | 6.50 s / 384 ms / 360 MB | 4.96 s / 572 ms / 641 MB | 5.44 s / 251 ms / 682 MB |
| 50,000 | 10.9 s / 492 ms / 600 MB | 9.77 s / 1,130 ms / 969 MB | 9.61 s / 442 ms / 1,045 MB |

With 18 workers, greent echoes faster than the native thread-per-connection server at every size. When tens of thousands of threads exit at once, thousands of them queue on wasi-libc's thread list lock; greent's wait queues take the oldest waiter in constant time, which made the echo phase at 30,000 connections 2.2x faster (#20, with client and server on separate CPUs).

- One greent worker holds 50,000 connections in a blocking `recv` at once: a call that would block parks only its green thread, and a reactor thread (epoll / kqueue) wakes it.
- On macOS, the native server stops at 12,287 connections (`pthread_create` fails at the per-process thread limit); greent serves 15,000 on one worker (more needs more client source addresses than macOS loopback has).
- Wasmtime 46 cannot run this program: its `--tcplisten` socket returns `EAGAIN` from a blocking `accept`, so a server written this way exits at once.
- greent uses about 20-23 KB per connection against native's 12 KB while every connection is active (the RSS above is the peak, when all of them echo at once). A connection idle for more than 100-200 ms uses 14.4 KB against native's 12.0 KB (10,000 idle connections against 2,000): greent copies the 2-3 KB its parked fiber stack actually uses to the heap and returns the stack's pages to the OS, along with the guest stack pages below the thread's stack pointer. Most of the rest is the guest's own thread stack and TLS (one page) and the Store and instance (about 5 KB).
- With only threads waiting on a condition variable (no sockets), one waiting thread costs about 6.9 KB in greent (10.7 KB with an instance per thread) and 8.3 KB natively on Linux, with 64 KB guest stacks ([docs/en/11](docs/en/11-per-thread-memory.md)); in an earlier measurement Wasmtime 46 needed 52.0 KB ([docs/en/08](docs/en/08-memory-per-thread.md)).

### Existing threaded programs

- **zstd**: the zstd 1.5.7 command-line tool, built from unmodified source with pthreads (`guests/zstd/build.sh`; wasi-libc has no `chown`, which becomes a no-op). `zstd -T8` compresses on 8 threads under greent, and the output is byte-identical to the native zstd's. Compressing 143 MB of Rust source at level 12, median of 7 interleaved runs on the 18-core Apple Silicon machine:

  | threads | native | greent |
  | --- | --- | --- |
  | 1 (`-T1`) | 490 ms | 653 ms |
  | 4 (`-T4`) | 195 ms | 279 ms |
  | 8 (`-T8`) | 154 ms | 229 ms |

  With an epoch check in every loop (`GREENT_ASYNC_PREEMPTION=false`) the same run takes 745 / 322 / 240 ms: zstd's inner loops are only 15-20 instructions long. greent stops threads with a signal instead ([docs/en/10](docs/en/10-async-preemption-design.md)). In an earlier run Wasmtime 46, which does not preempt, took 702 / 291 / 233 ms.

  Built with `--features llvm` (LLVM 23), greent runs a program on Cranelift's code the first time and on LLVM's from the next run on, compiled in the background and cached (aarch64 and x86_64; `GREENT_LLVM=true` uses LLVM from the start, and `GREENT_TIER=false` keeps Cranelift, for modules you do not trust). With LLVM's code, in another session `-T1` went from 655 to 591 ms and `-T8` from 231 to 211 ms (native: 448 / 146 ms), with 21% fewer instructions. Most of what is left is wasm32 itself, such as 32-bit `size_t` ([docs/en/12](docs/en/12-llvm-backend.md)). With zstd's prefetches kept as calls to `greent.prefetch` (`guests/include/greent-prefetch.h`), LLVM's code takes 1.17 (arm64) and 1.38 (x86_64) times native's cycles on CI runners, down from 1.54 and 1.70; with Cranelift, `-T8` went from 1.54 to 1.29 times native's time on the Apple Silicon machine, using a Cranelift prefetch instruction of the kind requested upstream in [bytecodealliance/wasmtime#13075](https://github.com/bytecodealliance/wasmtime/issues/13075) ([docs/en/14](docs/en/14-prefetch.md)). On QuickJS running Octane, LLVM's code reaches 0.85 of native speed and Cranelift's 0.67, and LLVM runs 4% fewer instructions than the same wasm through wasm2c ([docs/en/13](docs/en/13-quickjs.md)).

  TypeScript runs on QuickJS with the Web Worker API (`guests/quickjs`): each Worker is a green thread with its own JS runtime, about 93 KB when idle (native qjs: about 250 KB). Starting 1,000 Workers takes about 40 ms (native qjs with OS threads: 847 ms), a message round trip about 0.7 µs (native: 8-28 µs), and six Workers running Octane benchmarks scale about like native. `node:worker_threads` works too, and `go()` from `qjs:tasks` runs exported functions on a pool of Workers at about 3.2 KB per waiting task, and channels (`qjs:channel`) pass values between them ([docs/en/15](docs/en/15-typescript-workers.md)).
- **Ayu**: threaded modules of the [Ayu](https://github.com/azihsoyn/ayu-lang) language run unchanged: tasks and channels built on `memory.atomic.wait` / `notify`, task failures carried by Wasm exceptions (which need Wasmtime's GC; a module with exception tags gets an instance per thread), and the host functions `ayu:stdio.print_str` and `ayu:clock.monotonic`. Ayu's concurrency benchmark on one worker, against `ayu run` (Wasmtime, a thread per task): pingpong 143 ms against 913 ms, spawning 10,000 tasks 135 ms against 212 ms, a pipeline 17 ms against 223 ms. With 18 workers the first two get slower than on one: the threads spin on the module's allocator lock, which a thread can hold while preemption stops it.
- **rayon**: parallel iterators, a parallel sort, `join`, `scope`, `broadcast` and nested thread pools run unchanged (`guests/rayon`). WASI cannot report the number of CPUs, so rayon starts one thread unless `RAYON_NUM_THREADS` is set (`greent --env RAYON_NUM_THREADS=8 ...`).

CI builds both and runs them in `scripts/check.sh`.

Mandelbrot runs at native speed with preemption enabled (on Wasmtime 51 this needed a backport of [wasmtime#15331](https://github.com/bytecodealliance/wasmtime/pull/15331); `main` already has it).

## How it works

- **Rewrite**: `memory.atomic.wait32/wait64/notify` are rewritten into host imports, so a wait becomes a fiber suspension (`src/rewrite.rs`). Each `throw` becomes a call to a small function that throws the same tag: Cranelift saves every callee-saved register in the prologue of any function containing `throw`, even when it never throws, which made Ayu's recursive `fib` with a checked add 5x slower (157 ms to 30 ms with the rewrite). Random modules from [wasm-smith](https://github.com/bytecodealliance/wasm-tools/tree/main/crates/wasm-smith) run as they are and rewritten must agree on every result, trap, memory and global (`tests/rewrite_fuzz.rs`; 300 modules per `cargo test`, 5,000 more in CI).
- **Parker**: waiters live in a sharded table keyed by address. The value comparison and the enqueue happen under the same shard lock, so no wakeup is lost (`src/parker.rs`).
- **Executor**: a work-stealing scheduler modeled on Go's (runnext slot, FIFO local queues, a global injector, spinning-worker rules) (`src/executor.rs`). Unlike Go, a thief leaves a worker's non-empty local queue alone for 10 µs, as it does the runnext slot: a notify that wakes several threads queues them on the waker's worker, and stealing them at once spread one channel's waiters over the cores, where each found nothing to do and waited again. Ayu's pipeline benchmark (one sender, four receivers) went from 44-47 ms to 10 ms on 2 to 18 workers (7.8 ms on one). A task that goes to an empty runnext slot does not wake a sleeping worker: the running thread usually blocks right away (a spawn followed by a join, a notify before the thread ends), and this worker then runs the task itself. If the running thread keeps going for more than 5 µs, the worker wakes at once for its next 64 such tasks, and the ticker wakes a sleeper for a task still waiting at the next tick (`GREENT_LAZY_WAKE=false` wakes every time). On 4 workers a spawn and join takes 405 ns instead of 600, and after a 50 µs sleep each round uses about 4 µs less CPU ([docs/en/05](docs/en/05-chasing-the-floor.md)).
- **Fiber handoff**: when a thread blocks and another is ready on the same worker, greent switches directly from one fiber to the next instead of going back through the scheduler (`patches/*handoff*`).
- **Instance and stack reuse** for wasi-threads instances (`src/runtime.rs`, `src/stack_cache.rs`). A finished thread's instance runs the next thread; mutable globals other than the stack pointer and TLS base (Ayu keeps per-task state in them) are exported by the rewrite and put back to their initial values first.
- **Stack compaction**: a green thread parked for 100-200 ms has the live part of its fiber stack (2-3 KB for a server blocked in `recv`) copied to the heap, and the stack's pages go back to the OS. Threads parked at the same place have nearly the same stack, so a saved stack is kept as its differences from a template (about 150 bytes instead of 2.2 KB). The worker that resumes it first copies the stack back to the same address, so pointers into it stay valid (`src/executor.rs`, `src/stack_cache.rs`; `GREENT_COMPACT_MS=0` turns it off). The same pass returns the pages of the thread's guest stack below its stack pointer, whose bounds greent reads and checks from wasi-libc's thread structures (`src/guest_stack.rs`; `GREENT_GUEST_STACK_RELEASE=false` turns it off).
- **Shared instance** (default on aarch64 and x86_64; `GREENT_SHARED_INSTANCE=false` gives each thread an instance of its own): spawned threads keep their own Store but run the main thread's Instance instead of instantiating the module. Generated code finds the running thread's store context, and the mutable globals kept in it, through a reserved register (x21 / r15). An idle thread costs about 6.9 KB instead of about 10.7 KB on Linux; the threads' stores also share the main store's module registry ([docs/en/11](docs/en/11-per-thread-memory.md)). A module that writes its tables gets them per thread ([docs/en/09](docs/en/09-shared-instance-design.md)).
- **Preemption by signal** (default on aarch64 and x86_64 Linux and macOS; `GREENT_ASYNC_PREEMPTION=false` brings back epoch checks): compiled code has no interruption checks. Every tick, greent sends `SIGURG` to workers running a thread while other tasks wait. If the signal lands in a wasm function body, the handler saves every register below the stack pointer and makes the thread yield; on resume a second signal puts every register back. zstd runs 5-13% faster ([docs/en/10](docs/en/10-async-preemption-design.md)).
- **WASI** (`crates/greent-wasi`): every thread has its own Store, but all of them share one WASI context, so there is one descriptor table for the whole program, as with POSIX threads. Paths are resolved with [cap-std](https://github.com/bytecodealliance/cap-std), so a guest cannot leave its preopened directories. greent passes all 72 WASI preview 1 tests of the official [wasi-testsuite](https://github.com/WebAssembly/wasi-testsuite) (`scripts/wasi-testsuite.sh`, run in CI), and its 15 wasi-threads proposal tests (`scripts/wasi-threads-testsuite.sh`, also in CI; the shared memory may be imported under any name). Calls that can block indefinitely (reading stdin, `poll_oneoff`, including `sleep`) park only the calling green thread; file and directory calls run on the calling worker. Sockets handed in with `--tcplisten` (and the connections accepted from them) are non-blocking on the host: a call that would block parks the green thread until a reactor thread (epoll / kqueue) reports readiness, so one worker can hold 1,000 connections in a blocking read at once (`guests/net-echo`).
- **shared-everything-threads**: globals and tables can be `shared` ([the proposal](https://github.com/WebAssembly/shared-everything-threads), Phase 1, which Wasmtime does not implement). On greent's shared instance a shared mutable global is one value for every thread, and the `global.atomic.*`, `table.atomic.*`, `struct.atomic.*` and `array.atomic.*` instructions compile (machine atomics for integers). Waiter queues (`waitqueue.new`, `waitqueue.notify`, and `struct`/`array`/`global`/`table`/`memory.wait`) park the green thread instead of its worker, and `thread_local` globals work. Shared GC objects move between threads through one GC heap for every store, collected by stopping every thread, and a component's `thread.spawn-ref`, `thread.spawn-indirect` and `thread.available-parallelism` work: with `shared`, each thread runs in parallel as a green thread on the M:N scheduler, in a store of its own, sharing the core instance and, for GC, one collected heap; without it, as cooperative threads of the component's store ([docs/en/17](docs/en/17-shared-everything-threads.md)).
- **JavaScript compiled while it runs** (`--features night`): a SpiderMonkey shell built for wasm with NightMonkey asks greent to compile its scripts to wasm (`env.night_compile`), and greent adds the functions to the calling thread's instance. Compiled after the top level ran, Octane runs 2.3 to 16 times faster than QuickJS ([docs/en/18](docs/en/18-javascript-compiled-at-run-time.md), [guests/nightmonkey](guests/nightmonkey/README.md)).
- **Prefetch hint (greent's own extension, not standard WebAssembly)**: WebAssembly has no prefetch instruction (a proposal, [WebAssembly/design#1364](https://github.com/WebAssembly/design/issues/1364), has been open since 2020), so clang drops `__builtin_prefetch` for wasm. A guest built with `-include guests/include/greent-prefetch.h` calls the import `greent.prefetch` (`(i32) -> ()`) instead, and greent compiles each direct call into one prefetch instruction, with Cranelift and with LLVM (zstd: 8-17% faster). Such a guest needs that import: other runtimes refuse to instantiate it unless the embedder defines `greent.prefetch` as a function that does nothing. Guests built without the header are standard wasm and run anywhere ([docs/en/14](docs/en/14-prefetch.md)).

## Patches to Wasmtime

`vendor/wasmtime-src` is a submodule: [greent-wasmtime-vendor](https://github.com/azihsoyn/greent-wasmtime-vendor) holds Wasmtime at a pinned commit of `main` with one commit per patch below, and `Cargo.toml` depends on that checkout, so a project can depend on greent through git. `patches/` stays the source: `scripts/vendor-wasmtime.sh` rebuilds the history from it (`VENDOR_COMMIT=1` gives the same commits every time), and CI checks the submodule against it (`scripts/check-vendor.sh`). After changing a patch, run `scripts/publish-vendor.sh` (it tags the previous `main` of greent-wasmtime-vendor, which older greent commits point at, before pushing the rebuilt history) and move the submodule.

| patch | what it does |
| --- | --- |
| `wasmtime-main-block-on-poll.patch` | `Caller::block_on_poll`: suspend the current fiber from a sync host function until a future is ready |
| `wasmtime-main-fiber-handoff.patch`, `wasmtime-fiber-main-handoff.patch` | Switch directly from one fiber to another (aarch64 and x86_64 assembly) |
| `wasmtime-store-memory.patch` | Less memory per Store: small internal tables (Cranelift's bforest node pools and Wasmtime's slabs) no longer reserve space for many entries up front. The rest of this patch is upstream now (bytecodealliance/wasmtime#15632) |
| `wasmtime-global-ptr.patch` | `Global::as_ptr`: where a global's value lives, so the compactor can read a waiting thread's stack pointer without its Store |
| `wasmtime-pinned-store-context.patch`, `wasmtime-main-pinned-reg.patch` | `Config::pinned_store_context`: generated code keeps the store context in the pinned register and the first four mutable globals in it; `Store::adopt_shared_module` lets a Store call into another Store's Instance, with its own copies of the tables and element segments of a module that writes them (`Instance::thread_template`); `GcStore` is boxed |
| `wasmtime-pinned-resume.patch` | The parts of the pinned store context in files the handoff patch also changes: resuming into a wasm exception handler sets the pinned register again, since the skipped Rust frames may have used it, and `ThreadTemplate` is exported |
| `wasmtime-wast-pinned.patch` | `GREENT_WAST_PINNED` runs Wasmtime's wast suite with the pinned store context (`scripts/wasmtime-wast.sh`, run in CI) |
| `wasmtime-external-compiler.patch` | `Config::external_function_compiler`: another compiler may compile defined, validated wasm functions, which then use the System V calling convention (tail calls and stack switching are turned off); a System V `try_call` treats every register as clobbered when unwinding ([docs/en/12](docs/en/12-llvm-backend.md)) |
| `wasmtime-cranelift-prefetch.patch` | A `prefetch` instruction in Cranelift's IR (`prfm pldl1keep` on aarch64, `prefetcht0` on x86_64, nothing elsewhere), which a direct call to `greent.prefetch` becomes ([docs/en/14](docs/en/14-prefetch.md)) |
| `wasmtime-shareable-thread-globals.patch` | `Module::check_shareable_instance` refuses modules whose per-thread globals a spawned thread cannot start from constants (a reference global, or a non-constant initializer), so they get an instance per thread instead of trapping when a thread starts |
| `wasmtime-cranelift-returns.patch` | Cranelift: after translating a Wasm function, a `jump` to a block that only returns (up to 4 jumps per block) becomes that `return`, so each path has its own epilogue instead of a jump and the moves into a shared one (`GREENT_CRANELIFT_DUP_RETURN=0` turns it off); x64's epilogue no longer adds to RSP before `mov %rbp, %rsp` (`GREENT_CRANELIFT_EPILOGUE_ADD=1` keeps it) |
| `wasmtime-cranelift-stack-check.patch` | Cranelift on aarch64: a frame of at most 4 KiB compares the stack pointer with the stack limit directly instead of adding its size first; the frame may then end up to 4 KiB past the limit, inside the stack Wasmtime keeps for host calls, and the next call traps (`GREENT_CRANELIFT_STACK_SLACK=0` turns it off; on x64 it made a recursive fib 13% slower, so x64 keeps the add). |
| `cranelift-jump-threading.patch` | Cranelift: a `jump` into a block that holds only constants, `i32.eqz` and a final `jump` or `brif` gets a copy of that branch. Wasm's `if (result i32)` for `&&` and `\|\|` makes such blocks, and a branch on a constant 0 or 1 left after them becomes a direct jump. A condition computed before the jump is lowered together with its compare instead of becoming a 0 or 1 that is tested again. Ayu's JSON reader runs 7.7% faster (`GREENT_CRANELIFT_JUMP_THREADING=0` turns it off) |
| `cranelift-jump-threading-test-values.patch` | Jump threading also copies the values that feed the branch's test (`i32.eqz`) when it copies a branch, since the branch may pass them to its targets. Without it, some functions made the compiler panic. |
| `wasmtime-threaded-dispatch.patch` | Cranelift, aarch64 and x86_64: a small block that ends in a jump table, such as an interpreter's dispatch, is copied into the blocks that jump to it as they are emitted, and the copies share its table. Each bytecode then takes one branch less (`GREENT_CRANELIFT_THREADED=0` turns it off) |
| `wasmtime-loop-rotate.patch` | Cranelift: a loop whose last block jumps back to its header has its blocks rotated as they are emitted, so that a block with a conditional exit comes last and each iteration takes one jump less. Loops with more than four jumps back, such as an interpreter's, stay as they are. libsodium's hash3 runs 9% faster on arm64 and about 5% on x86_64 (`GREENT_CRANELIFT_LOOP_ROTATE=0` turns it off) |
| `wasmtime-and-not.patch` | Cranelift: `(y & ~x) ^ z` keeps its and-not, which is one instruction (`bic`, `andn`), instead of being rewritten to `(x & y) ^ (z ^ y)`. Keccak takes 28% less time on x86_64 and 17% less on arm64 (`GREENT_CRANELIFT_AND_NOT=0` turns it off) |
| `cranelift-regalloc-frequency.patch` | The register allocator (regalloc2, vendored in `vendor/wasmtime-src/regalloc2`) scales a spill's weight by the square root of the share of its loop's iterations its block is estimated to run in, instead of going by loop depth only. In an interpreter's loop every handler has the same depth, so values the dispatch needs, such as the bytecode position, were spilled for values used in one handler. QuickJS's typescript and raytrace take 3.3% and 4.5% less time on an M5 Pro; the mean over Sightglass hardly changes (`GREENT_CRANELIFT_REGALLOC_FREQ=0` turns it off) |
| `cranelift-regalloc-many-uses.patch` | The register allocator multiplies the spill weight of a value with more than 50 uses by the square of (uses ÷ 50), at most 1,024. A weight is divided by the length of the live range, so in an interpreter's function the Wasm memory's base address lost its register and was reloaded at 1,527 places. On x86_64 QuickJS's typescript and raytrace take 15.5% and 10.6% less time; on arm64 0.6% and 1.4% less (`GREENT_CRANELIFT_REGALLOC_USES=0` turns it off) |
| `wasmtime-cranelift-inline-copy.patch` | Cranelift: a `memory.copy` whose length is known only at run time and is at most 16 bytes is done inline instead of through the `memory_copy` libcall. Each size class (8–16, 4–7, 2–3 and 1 bytes) loads a chunk at the start and a chunk at the end, possibly overlapping, before storing either, so overlapping ranges are copied correctly. serde_json's writer goes from 9.2 ms to 5.9 ms (`GREENT_CRANELIFT_INLINE_COPY=0` turns it off) |
| `wasmtime-thread-global-roots.patch` | GC: a collection traces a thread global (a mutable global kept in the store context under the pinned store context) once. `Instance::global_ptr` returns the same slot, so tracing it again as the instance's global forwarded its object twice, and the copying collector ran out of room in the active semi-space |
| `wasmtime-gc-steady-growth.patch` | GC: after two collections in a row at one heap size, an allocation that does not fit grows the heap first once the live bytes plus the request reach a third of it (upstream: a half). A shared heap, which cannot grow, keeps the upstream rule. With a large live set, the copying collector otherwise copied it again at every collection; flattening a 3.5 MB rope 100 times went from 370 ms to 199 ms |
| `wasmtime-external-srclocs.patch` | Code from the external compiler (`wasmtime-external-compiler.patch`) carries the wasm offset of each instruction, so traps and backtraces in LLVM's code report the same offsets as in Cranelift's ([docs/en/12](docs/en/12-llvm-backend.md)) |
| `wasmtime-bugpoint-pinned-reg.patch` | `clif-util` builds again: its `bugpoint` command handles the pinned-register global value of `wasmtime-pinned-store-context.patch` |
| `wasmtime-wast-llvm.patch` | `GREENT_WAST_LLVM` runs Wasmtime's wast suite with functions compiled by LLVM (`scripts/wasmtime-wast-llvm.sh`, needs LLVM 23; the `llvm` CI job) |
| `wasmtime-greent-prefetch.patch` | `Module::is_greent_prefetch`: whether an import is `greent.prefetch`, whose direct calls the compilers turn into a prefetch ([docs/en/14](docs/en/14-prefetch.md)) |
| `wasmtime-lazy-component-store.patch` | A Store of an engine with the component model turned off does not allocate the component bookkeeping (about 400 bytes); greent turns it off for modules |
| `wasmtime-shared-memory64-reservation.patch` | A 64-bit shared memory reserves address space up to its maximum (at most 1 TiB), so it can grow past 4 GiB: a shared memory cannot move |
| `wasmtime-shared-memory-limits.patch` | `memory.grow` on a shared memory asks the growing store's limiter (`Store::limiter`, `Store::limiter_async`) first, as for a memory the store owns, since greent shares every memory. A synchronous limiter decides under the memory's lock; an async one decides from the size before it, so growths racing with it can exceed its limit |
| `wasmtime-wasi-http-spawn.patch` | wasi-http's `ProxyHandler` starts each worker (a component instance and the requests it takes) through `HandlerState::spawn_worker`, so `greent serve` runs them on greent's executor; the default is still `tokio::spawn` |
| `wasmtime-shared-everything-threads.patch` | The [shared-everything-threads](https://github.com/WebAssembly/shared-everything-threads) proposal as a reference implementation: `Config::wasm_shared_everything_threads` again, shared types, globals and tables, the global, table, struct and array atomics, `pause` and `ref.i31_shared` in Cranelift, checks wasmparser lacks, and the proposal's tests ([docs/en/17](docs/en/17-shared-everything-threads.md)) |
| `wasm-tools-shared-everything-threads.patch` | wasmparser, wast, wasm-encoder, wasmprinter and the crates around them read and write the newer shared-everything-threads constructs (`waitqueue`, the waits, `thread_local` globals, shared element and data segments) and check that shared functions and shared constant expressions touch no unshared state; applied to the wasm-tools 0.264 crates vendored in `wasm-tools/`, which both workspaces use through `[patch.crates-io]` |
| `wasmtime-shared-everything-threads-2.patch` | The rest of shared-everything-threads in Wasmtime: waiter queues as i31-tagged keys, the waits in Cranelift (a trap on unshared locations) with a parker the embedder can replace (`Store::set_waitqueue_parker`), `thread_local` globals, and rejecting unshared data segments in shared functions ([docs/en/17](docs/en/17-shared-everything-threads.md)) |
| `wasmtime-component-spawn.patch` | The component model's shared-everything-threads builtins: `thread.spawn-ref` and `thread.spawn-indirect` as `thread.new` plus `thread.resume-later` on Wasmtime's cooperative component threads, `thread.available-parallelism` (1), their `shared` immediate in wasm-tools (binary byte, text keyword, types); `shared` spawns run in parallel in other stores through an embedder's `component::SharedThreadSpawner` (`Store::set_shared_thread_spawner`), sharing the core instance through the pinned store context; and wast reading the component model's `thread.available-parallelism` spelling ([docs/en/17](docs/en/17-shared-everything-threads.md)) |
| `wasmtime-parallel-gc.patch` | A shared GC heap's collection copies with several threads once one thread has scanned `GREENT_GC_ALONE` (4,096) objects without finishing: each copies into 64 KiB blocks of its own and shares work with idle threads, claiming an object by setting the low bit of its size (`GREENT_GC_THREADS`, default the CPUs up to 8) ([docs/en/17](docs/en/17-shared-everything-threads.md)) |
| `wasmtime-shared-table-writes.patch` | A module whose threads share one instance keeps its tables shared when it writes only `shared` tables: before, any `table.set`, `table.grow`, `table.fill`, `table.copy` or `table.init` made every table per thread, and a shared table cannot be ([docs/en/17](docs/en/17-shared-everything-threads.md)) |
| `wasmtime-shared-gc-heap.patch` | One GC heap shared by stores (`SharedGcHeap`, `Store::set_shared_gc_heap`, copying collector only): stores bump-allocate in 64 KiB chunks they take with a compare-and-swap, the allocator state Cranelift reads moves from the instance's vmctx to `VMStoreContext`, the funcref table is shared, reference atomics become machine atomics when the collector has no barriers, and exception tags thrown on an instance shared by stores name it as its own store does; the heap is collected (two semi-spaces) through an embedder's stop-the-world (`SharedGcHeap::set_stop_the_world`), tracing every attached store's roots, including parked fibers' frames and per-thread globals ([docs/en/17](docs/en/17-shared-everything-threads.md)) |
| `wasmtime-shared-gc-reserve-chunk.patch` | The store that collected a shared GC heap takes its next 64 KiB chunk before the other stores go on. They could fill the heap before it retried its allocation, which then failed with "GC heap out of memory" although another collection would have made room ([docs/en/17](docs/en/17-shared-everything-threads.md)) |

## HTTP: `greent serve`

`greent serve [OPTIONS] <component>` serves a wasi:http component on `--addr` (default `0.0.0.0:8080`). Components cannot share memory between threads, so it runs instances in parallel instead, with the defaults of `wasmtime serve`: a WASI 0.2 instance handles one request, a WASI 0.3 instance up to 128 (16 at a time), from the pooling allocator. All of WASI is given, as `wasmtime serve -Scli` does, since a guest built with Rust's std imports more than the `proxy` world.

The options follow `wasmtime serve` (`greent serve --help` lists them):

| Option | Default | `wasmtime serve` |
| --- | --- | --- |
| `--dir HOST[::GUEST]`, `--env KEY=VALUE` | none | same |
| `-H` / `--header 'NAME: VALUE'` (or `@FILE`) | none | same |
| `--timeout DUR`: a request without a response after DUR gets a 500 and its instance is dropped | no limit | `-W timeout=DUR` |
| `--post-return-timeout DUR`: an instance still running DUR after its last response is dropped | `--timeout` | same |
| `--idle-instance-timeout DUR` | 1s | same |
| `--max-instance-reuse-count N`, `--max-instance-concurrent-reuse-count N` | 1 (WASI 0.2) or 128 and 16 (WASI 0.3) | same |
| `--max-concurrent-requests N`, `--max-concurrent-connections N` | 1000 each | same |
| `--max-memory-size BYTES` (or with K, M, G) per instance | no limit | `-W max-memory-size=BYTES` |
| `--shutdown-addr ADDR`: a connection to ADDR shuts down gracefully | none | same |

ctrl-c or SIGTERM (and `--shutdown-addr`) shut down gracefully, as in `wasmtime serve`: no new connections are taken, idle keep-alive connections are closed, and the server exits once the requests in flight have been answered and their instances have finished. A second ctrl-c or SIGTERM quits at once.

Timeouts are checked when the guest yields. With signal preemption, a guest running while no other task waits gets no signal, so with a timeout set every worker running wasm also gets one every 50 ms (or at the smallest timeout if shorter). Not supported yet: `--idle-process-timeout`, inherited sockets (systemd), `--profile`, core dumps, the debugger, and the wasi-config and wasi-keyvalue interfaces.

The difference is the scheduling. The connections and instances run on greent's executor, which runs tasks that I/O woke before tasks that used up their time slice, and every 1 ms the workers running wasm while other tasks wait get a signal that makes the wasm yield, as for modules ([docs/en/10](docs/en/10-async-preemption-design.md)): the compiled code has no epoch checks. Under `wasmtime serve`, a request that computes for a while keeps its thread until it finishes (it yields only with a timeout, and then it traps), and short requests queued behind it wait. `guests/http-spin` answers `GET /fib/34` after about 25 ms of computing (a recursive Fibonacci number) and any other path at once. 36 connections sending `/fib/34` fill the 18 cores, and short requests at 1,000 per second were measured with oha (medians of 3 runs, the `wasmtime serve` built from the same vendored source):

| Short requests | `wasmtime serve` | `greent serve` |
| --- | --- | --- |
| alone: p50 / p99 | 0.14 ms / 0.58 ms | 0.11 ms / 0.33 ms |
| with the long ones: p50 / p99 | 0.87 ms / 67 ms | 0.41 ms / 4.3 ms |
| long requests per second | 588 | 610 |

`GREENT_SERVE_ASYNC_PREEMPTION=false` yields through epoch checks compiled into the wasm instead (2.1 ms / 10 ms, and 542 long requests per second), `GREENT_SERVE_EXECUTOR=tokio` runs everything on tokio (with epoch checks), and `GREENT_SERVE_PREEMPT=false` turns the yields off. With short requests only, `greent serve` and `wasmtime serve` serve the same: about 23,000 WASI 0.2 requests per second (an instance per request) and 90,000 WASI 0.3 ones with keep-alive on 64 connections.

## Install

Prebuilt binaries for Linux x86_64 and aarch64 (glibc 2.35 or later) and macOS aarch64 are on the [releases page](https://github.com/azihsoyn/greent-wasmtime/releases).

```sh
# pick one: x86_64-linux, aarch64-linux, aarch64-macos
curl -LO https://github.com/azihsoyn/greent-wasmtime/releases/latest/download/greent-x86_64-linux.tar.gz
tar -xzf greent-x86_64-linux.tar.gz
cd greent-x86_64-linux
./greent examples/stress.wasm spawn 10000     # 10,000 threads
./greent --help
```

Each archive has prebuilt example programs in `examples/` (thread stress tests, a Mandelbrot renderer, WASI file system checks, a TCP echo server, rayon); `examples/README.md` explains them.

The macOS binary is not signed. If macOS refuses to run it after a browser download, remove the quarantine attribute with `xattr -d com.apple.quarantine greent`.

Guests are ordinary `wasm32-wasip1` or `wasm32-wasip1-threads` programs. greent turns the memory of a program without threads into a shared memory when it loads it, so both kinds run the same way. A module may have several memories (multi-memory): memory 0 is the one greent shares between threads, and each thread's instance has its own copy of the other memories it defines, as in wasi-threads. Memories may be 64-bit (memory64); a 64-bit memory 0 can grow up to 1 TiB, the address space greent reserves for it, since a shared memory cannot move. WASI 0.1 has no 64-bit version, so a module with a 64-bit memory 0 cannot call WASI. Components (WASI 0.2 and 0.3, for example `cargo build --target wasm32-wasip2`) also run: on one thread, with Wasmtime's own WASI implementation, since components cannot share memory between threads. A component that exports WASI 0.3's `wasi:cli/run` runs through it, as on the Wasmtime CLI, and otherwise through WASI 0.2's. A component gets no network unless `--inherit-network` (TCP and UDP to any address) and `--allow-ip-name-lookup` (name resolution) are given, the Wasmtime CLI's `-S inherit-network` and `-S allow-ip-name-lookup`; `--max-resources N` caps the resources it may hold at once, as `-S max-resources` does. greent passes 56 of Wasmtime's WASI 0.2 test programs and CLI checks and 34 of its WASI 0.3 ones, the sockets tests included: all that need no setup beyond the command line (`scripts/wasi-component-tests.sh`, run in CI). `greent serve` serves a wasi:http component (a WASI 0.2 `proxy` or a WASI 0.3 `service`) over HTTP, as `wasmtime serve` does (see below). To build your own: `cargo build --target wasm32-wasip1-threads` for Rust or wasi-sdk's `--target=wasm32-wasip1-threads -pthread` for C (C needs `-Wl,--import-memory,--export-memory,--max-memory=<bytes>`).

## Build from source

Requires Rust 1.98+ (the MSRV of Wasmtime `main`) with the `wasm32-wasip1-threads` and `wasm32-wasip1` targets.

```sh
git submodule update --init --depth 1 vendor/wasmtime-src   # patched wasmtime
cargo build --release   # the binary uses mimalloc; --no-default-features --features cli for the system allocator
(cd guests/threads-basic && cargo build --release --target wasm32-wasip1-threads)
./target/release/greent --workers 4 guests/threads-basic/target/wasm32-wasip1-threads/release/threads_basic.wasm
```

`greent [OPTIONS] <guest.wasm|guest.wat> [guest args...]`; `greent --help` lists the options. `--dir` and `--env` take the same syntax as the Wasmtime CLI, and `--max-memory-size BYTES` (or with K, M, G) caps the guest's memory, as the Wasmtime CLI's `-W max-memory-size` does: `memory.grow` past it returns -1, from any thread. `--max-threads N` (or `GREENT_MAX_THREADS`) caps the green threads alive at once: `thread-spawn` past it fails. Neither has a limit by default, as in the Wasmtime CLI; for a guest you do not trust, set both, since each parked thread costs about 18 KiB of host memory outside the guest's. Like the Wasmtime CLI, greent caches compiled code on disk (in Wasmtime's cache directory), so later runs of the same program start without compiling it; `GREENT_CACHE=false` turns this off. Environment variables named `GREENT_*` (see `Options::from_env` in `src/embed.rs`, and `src/main.rs`) toggle individual mechanisms for experiments.

| script | purpose |
| --- | --- |
| `cargo test --release` | the embedding API (`tests/embed.rs`, including the threads proposal's results and traps for the rewritten `wait` / `notify`); differential fuzzing of the rewrite (`tests/rewrite_fuzz.rs`; `GREENT_FUZZ_ITERS` sets the number of modules, `GREENT_FUZZ_SEED` reruns a failure); stress tests for the parker and the executor (`tests/parker.rs`, `tests/executor.rs`): lost wakeups, wait/notify accounting with racing timeouts, cancellation, wakes from outside threads, a task woken by a busy one; and [shuttle](https://github.com/awslabs/shuttle) checks of the lock-free protocols (`tests/shuttle.rs`: `src/idle.rs`, `runnext.rs`, `task_state.rs`, `waiter.rs`) under 40,000 random and PCT schedules each |
| `scripts/check.sh` | correctness battery across worker counts (needs `guests/stress`, `guests/threads-basic`, `guests/wasi-fs`, `guests/net-echo` and `guests/rayon` built for `wasm32-wasip1-threads`, and `guests/wasi-fs` and `guests/net-echo` also for `wasm32-wasip1`; the zstd round trip runs when `guests/zstd/build.sh` has been run, and the QuickJS checks when `guests/quickjs/build.sh` has; CI runs it on Linux x86_64, Linux aarch64 and macOS aarch64) |
| `guests/zstd/build.sh` | builds zstd 1.5.7 from unmodified source for `wasm32-wasip1-threads` (needs wasi-sdk 34+) |
| `scripts/c10k.sh` | the thread-per-connection server comparison above (needs `guests/cbench/build.sh` output) |
| `scripts/wasi-testsuite.sh` | runs the WASI preview 1 tests of wasi-testsuite (pinned commit) against greent; needs `python3` |
| `scripts/demo-mandelbrot.sh` | renders Mandelbrot natively and on greent, and checks that the images are byte-identical |
| `guests/cbench/build.sh`, `scripts/compare-coop.py` | the runtime comparison above (needs wasi-sdk 34+) |

## Embedding

Other programs can run wasi-threads modules on greent as a library (`greent_wasmtime::embed`): `Program::new` compiles a module with the same Engine setup as the CLI (`Program::precompile` / `precompile_for` and `from_precompiled` compile ahead of time, for this or another architecture), and `run` calls an export with the embedder's host functions and a state per thread (`Embedder`, `Host::thread`), with hooks for spawns, new instances (`Embedder::instantiated`, to set globals before a thread starts) and traps in spawned threads. `RunHandle` stops every thread (`stop`), notifies an address or wakes every waiter (`notify`, `wake_all`) and calls an export on another instance over the same memory (`call_aside`); `block_on` / `blocking` wait in a host function without blocking the worker. Dropping a `Program` ends its worker threads. The library sets no global allocator. The crate re-exports its patched Wasmtime as `greent_wasmtime::wasmtime` ([docs/en/16](docs/en/16-embedding.md)).

## License

Apache-2.0 WITH LLVM-exception, the same license as Wasmtime (see `LICENSE`). The files in `patches/` are modifications of Wasmtime and Cranelift source code.
