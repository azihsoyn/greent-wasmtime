# Embedding greent as a library (2026-12-06)

## Goal

Let the Ayu CLI (`ayu run`) run Ayu's threaded modules on greent. For that, greent got an API that other programs call as a library (`greent_wasmtime::embed`, `src/embed.rs`).

Ayu's modules (ayu-lang SPEC §8.4) use:
- the shared memory import `env.memory`, `wasi.thread-spawn` and the export `wasi_thread_start`
- mutable globals per thread (so every thread gets an instance of its own)
- Wasm exceptions
- host imports `ayu:*` defined by the embedder
- the entry export `main`, and other exports that take arguments (tests, for example)

The CLI (`src/main.rs`) now uses the same `Program` / `Options`. There is one path that configures the Engine, and the CLI's behaviour and environment variables are unchanged.

## API

```rust
use greent_wasmtime::{Embedder, End, Host, OnTrap, Options, Program, RunHandle, run, block_on, blocking};
use greent_wasmtime::wasmtime;            // the patched Wasmtime (embedders use this one too)
use greent_wasmtime::greent_wasi::WasiCtxBuilder;

let program = Program::new(&Options::default(), &wasm)?;   // wasm may also be WAT
let out = run(&program, Arc::new(MyEmbedder), main_state, WasiCtxBuilder::new(), "main", &[])?;
```

| name | what it does |
| --- | --- |
| `Options` | workers, tick, LLVM, cache, `Tuning` and so on. `Default` gives the CLI's defaults (workers = the number of CPUs); `Options::from_env()` reads the same `GREENT_*` environment variables as the CLI |
| `Program::new(&options, wasm)` | rewrites the atomics (`rewrite`), configures the Engine as the CLI does, compiles the `Module` and registers it for signal preemption. `engine()` and `module()` give access to them. One `Program` can `run` any number of times, also at once |
| `trait Embedder` | the embedder's host functions and its state per thread (`type Thread`) |
| `run(&program, embedder, main, wasi, entry, args)` | calls the export `entry` on a new instance as the main thread (tid 0); returns `Outcome { results, main, end, run }` |
| `Host::thread::<T>()` / `tid()` / `memory()` / `run_handle()` | from a host function: the thread's state, its tid, the shared memory, a handle on the run |
| `block_on(&mut caller, fut)` | waits for `fut`, suspending only that green thread; its worker runs other threads meanwhile |
| `blocking(&mut caller, f)` | runs `f` on a pool of OS threads (greent-wasi's) and suspends only that green thread until it returns |
| `blocking_briefly(&mut caller, f)` | Runs an `f` that usually takes well under 1 ms, such as a file read, on the worker itself. Does the same as `blocking` when no other worker would be left (so always with one worker), and for 64 calls after one that took 1 ms or more. On an M5 Pro a cached read of 4 KiB went from 11 µs to 0.5 µs, one of 256 KiB from 28 µs to 14 µs |
| `RunHandle::stop()` | stops every thread of the run (below) |
| `RunHandle::call_aside(state, entry, args)` | calls an export on a new instance of the same module, against the same shared memory; `call_aside_async` returns a future |

The `Embedder` functions:

| function | called |
| --- | --- |
| `link(&mut Linker<Host>)` | after greent's own definitions (WASI, wasi-threads, `ayu:*`), with `allow_shadowing` on, so it can replace them |
| `started(&RunHandle)` | when the run is set up, before the entry is called. Keeping the handle lets other OS threads stop the run or `call_aside` |
| `spawn(&mut parent, tid) -> Option<Thread>` | inside the parent's `wasi.thread-spawn`: the child's state. `None` makes the spawn return -1 |
| `thread_trapped(&mut thread, &SharedMemory, &Error) -> OnTrap` | when a spawned thread traps (not on `proc_exit` or a stop). The default is `OnTrap::Exit` |
| `thread_done(thread)` | when a spawned thread has ended (returned, trapped or stopped) |

## Depending on greent from git (2026-12-13)

greent relies on wasm-tools as Wasmtime patched it (wasmparser's `WaitqueueNew`, `GlobalType.thread_local` and more). greent's `Cargo.toml` swaps them in with `[patch.crates-io]`, but `[patch]` does not apply to crates that depend on greent: an embedder writes the same patch in its own `Cargo.toml`.

Point it at the vendor repository (greent-wasmtime-vendor), not at greent's. Looking for packages in a git dependency, cargo does not enter submodules (`vendor/wasmtime-src`), so pointing at greent's repository fails with "no package named wasm-encoder".

`<G>` is the greent commit to use and `<V>` the vendor commit it pins (the third column of `git ls-tree <G> vendor/wasmtime-src`). Move the two together.

```toml
[dependencies]
greent-wasmtime = { git = "https://github.com/azihsoyn/greent-wasmtime", rev = "<G>", default-features = false }

[patch.crates-io]
json-from-wast = { git = "https://github.com/azihsoyn/greent-wasmtime-vendor", rev = "<V>" }
wasm-encoder = { git = "https://github.com/azihsoyn/greent-wasmtime-vendor", rev = "<V>" }
wasm-smith = { git = "https://github.com/azihsoyn/greent-wasmtime-vendor", rev = "<V>" }
wasmparser = { git = "https://github.com/azihsoyn/greent-wasmtime-vendor", rev = "<V>" }
wasmprinter = { git = "https://github.com/azihsoyn/greent-wasmtime-vendor", rev = "<V>" }
wast = { git = "https://github.com/azihsoyn/greent-wasmtime-vendor", rev = "<V>" }
wit-component = { git = "https://github.com/azihsoyn/greent-wasmtime-vendor", rev = "<V>" }
regalloc2 = { git = "https://github.com/azihsoyn/greent-wasmtime-vendor", rev = "<V>" }
```

`regalloc2` only affects how fast the compiled code is: without that line everything works, with the allocator from crates.io ([12](12-llvm-backend.md)).

Crates the embedder does not use get a "patch was not used in the crate graph" warning, which is harmless. Checked with greent 4733192 and vendor 998c072: `cargo check` passes with `default-features = false` and with `features = ["compiler", "perf-map"]`.

## The thread state is type-erased

`Host` keeps the embedder's state as a `Box<dyn Any + Send>`; `Host::thread::<T>()` downcasts it to `T` and panics, naming the type, if it is another one. The `Embedder`'s associated type is wrapped in an internal adapter (an object-safe trait), so greent's `Linker<Host>` and greent-wasi stay non-generic, and the CLI's path is unchanged.

The main thread's state goes in as an argument of `run` and comes back in `Outcome::main`. A spawned thread's state is made by `spawn` and handed to `thread_done`.

## How a run ends

`run` returns on one of these, and in every case only after the main thread has ended.

| `End` | when | other threads |
| --- | --- | --- |
| `Returned` | the entry returned; `results` holds its results | keep running; `outcome.run.stop()` stops them |
| `Exit(code)` | a thread called `proc_exit` | stopped |
| `Trap(error)` | the main thread trapped, or a spawned thread trapped and `thread_trapped` returned `Exit` | stopped |
| `Stopped` | `RunHandle::stop()` was called | stopped |

The first reason wins. When another thread calls `proc_exit`, or traps with `Exit`, after the entry has returned, the remaining threads are stopped too. The CLI exits the process when the entry returns, so none of this shows there; a trap in a spawned thread still ends the program as before (the CLI has no `thread_trapped`).

## Stopping

`stop()` sets a flag and wakes every waiting thread.

- Threads in `memory.atomic.wait` are taken out of every parker shard and woken (`Parker::wake_all`); they see the flag and trap with `Stopped`. A waiter checks the flag together with the value, under its shard's lock, so a thread that starts waiting while `stop()` runs is not missed.
- Threads suspended in `block_on` (including WASI's `poll_oneoff`, `fd_read` and so on) are woken through a `tokio::sync::Notify`. Only embedded runs do this, not the CLI, so waiting for I/O does not take the Notify's lock.
- A thread running wasm traps at its next preemption: the epoch callback returns `Stopped`. With epoch checks in the code (`async_preemption: false`) it traps at the check. With signal preemption (the default) greent resumes the thread into a wasm trap where it stopped, the way Wasmtime handles a fault in wasm: the wasm frames are skipped back to the entry into wasm (docs/10). Either way the call into wasm returns `Stopped` and the thread ends like any other (`thread_done`, its Store and fiber stack freed).
- After a stop, greent signals every worker each tick while threads that may run wasm remain, because the normal ticker signals only when other tasks wait.
- `wasi.thread-spawn`, `sched_yield` and the return from a wait also check the flag and trap with `Stopped`.

`stop()` may be called any number of times, from any OS thread, also inside a host function.

## call_aside

For functions such as `ayu_ready`, called separately while `main` runs. A new instance of the same module is created and the export is called against the same shared memory; the new instance's globals start at their initial values.

- It runs on a green thread of its own. `call_aside` blocks the calling OS thread until the result is there. Inside a host function, use `block_on(&mut caller, run.call_aside_async(...))` (`call_aside` would block the worker).
- The state passed in is that green thread's `Host::thread`, and comes back with the result.
- A trap becomes the result's error and does not end the run (`thread_trapped` is not called).
- Once the run is stopped it fails with `Stopped`. After `run` returned it still works unless the run was stopped.

## Precompiling, and a small embedding (2026-12-07)

- `Program::precompile(&options, wasm)` compiles the rewritten module and returns bytes; `Program::from_precompiled(&options, bytes)` (unsafe) loads them without compiling. The bytes are greent's magic, what the rewrite found (how many atomics it replaced, whether instances can be reused, whether the module uses exceptions), then Wasmtime's serialized module. Wasmtime refuses code built with an incompatible configuration. Never pass untrusted bytes: their machine code runs as is.
- Features (the default, `cli`, has all of them):

| feature | what |
| --- | --- |
| `compiler` | Cranelift: `Program::new` and `Program::precompile` |
| `cache` | Wasmtime's on-disk cache of compiled code (`Options::cache`) |
| `wat` | WAT text as well as wasm |
| `typescript` | `greent.strip_types` (swc) |
| `tokio-executor` | `GREENT_EXECUTOR=tokio` |
| `cli` | all of the above; the `greent` command needs it |

- With `default-features = false` an embedding only runs precompiled modules. A minimal one (`from_precompiled` and `run`) is 2.7 MB stripped with thin LTO, against 16.8 MB with all features and `Program::new`.

## Added for Ayu (2026-12-07)

- `Embedder::spawn(parent, tid, start_arg)` also gets the argument given to `thread-spawn`.
- `Embedder::thread_trapped(thread, &Trapped)`: `Trapped` has the memory, the error, `start_arg`, and the trapped instance's exported globals (names and values, greent's own `__greent*` left out). Ayu keeps the site of a failure in globals. A thread on a shared instance keeps its globals in its store, where they are not exports, so the list is empty then (modules with exceptions never share).
- `Outcome::trap_globals`: with `End::Trap`, the globals of the instance whose trap ended the run.
- `RunHandle::call_aside` returns `Aside { result, thread, trap_globals }`.
- `RunHandle::notify(addr, count)` wakes guest waiters from the host; greent parks waiters itself, so `SharedMemory::atomic_notify` does not reach them.
- `RunHandle::memory()`, `RunHandle::wait_for_threads(timeout)` (wait for spawned threads to end, after a stop for instance), `RunHandle::live_stores()` (how many Stores are alive; for tests and diagnostics), `Host::thread_ref::<T>()`.
- `Options::configure`: a function run last on the Engine's `Config` (`wasm_backtrace_max_frames`, ...).
- `RunHandle::wake_all()` (from the guest, the import `greent.wake_all: () -> i32`) wakes every green thread waiting in `memory.atomic.wait` (each wait returns 0, as if notified; nothing is stopped) and leaves every other thread a permit: its next wait returns 0 at once. The generation goes up before the parker's shards are woken, and a wait checks it under the same lock as the value, so a thread about to wait is not missed. Ayu sets its cancellation flag and calls it, instead of a 10 ms timeout on every wait. Cost: about a dozen instructions per ordinary wait (+1% instructions on a wait/notify-only benchmark).
- `Program::precompile_for(&options, wasm, target)` precompiles for another machine (`target` is a triple such as `x86_64-unknown-linux-gnu`; Cranelift, not LLVM). Another architecture than the host's needs the `cross` feature (all of Cranelift's backends). The other machine loads it with `from_precompiled` and the same `Options`. Only the host's CPU features are detected, so code for another machine uses the architecture's baseline, except on Apple Silicon (`aarch64-apple-*`), where every CPU has LSE atomics.
- `Embedder::instantiated(thread, &mut InstanceGlobals)` reads and writes a new instance's exported globals (`get` / `set`) before it runs anything; Ayu sets a mode chosen at run time this way. It is called for the main thread, aside calls, and spawned threads with an instance of their own (after a reused instance's globals were reset); not for threads on a shared instance. An error fails that thread.
  - `InstanceGlobals::index(name)` gives a `GlobalIndex`, and `get_at` / `set_at` use it. An index holds for every instance and every run of a program, so look the name up once and keep the index. A module with other exported globals refuses it (`get_at` gives `None`, `set_at` an error). Setting two globals on each spawn took 150–190 ns by name (`get` to check, then `set`) and 65–70 ns by index (`cargo run --release --example probe_instantiated`, one worker, 20,000 spawns).
- Dropping a `Program` ends the executor's workers once they find no task (queued tasks still run); green threads waiting for good stay where they are.

## Globals for per-worker caches (2026-12-12)

Ayu keeps its allocation caches per worker (OS thread): kept per task, the memory they hold grows with the number of tasks. For that, greent handles two globals, both `mut i32`, when a module exports them:

- `greent:worker`: the M:N executor writes the index (from 0) of the worker about to run the task there, at every poll and when a fiber handoff (docs/06) takes the task. Wasm reads it with one `global.get`. With a shared instance it is the store context's slot, otherwise the instance's global. Where to write is registered with `executor::set_worker_slot` when the thread starts (for main and aside calls, after instantiation). Outside greent (the tokio executor, plain Wasmtime) nothing writes it, so Ayu starts it at -1 and uses per-task caches while it is -1.
- `greent:no_preempt`: while it is not 0, neither a signal nor an epoch check makes the thread yield (the epoch callback returns `Continue`). The yield waits for the next tick after it is back to 0. Ayu sets it to 1 on entering allocation and freeing and to 0 on leaving; those neither block nor yield nor call the host. So the thread stays on its worker meanwhile, and the cache of the worker it read can be used without a lock. It does not yield for a pending shared GC heap collection either, so the collection waits for it to leave the section and stop at its next safepoint.

A new test sets `greent:no_preempt`, reads `greent:worker` and compares it with the worker the host reports (`tests/embed.rs`, 9 threads on 2 workers, with async preemption and with epoch checks).
- With the thread made to yield inside the section anyway, they differ 71 times.
- Without the write at every poll, they differ 95,802 times.

## Waiting for a socket (2026-12-13)

`embed::wait_ready(caller, fd, write, timeout)` suspends only the calling green thread until `fd` can be read (written, with `write`) and returns true, or returns false once `timeout` has passed; the worker runs other threads meanwhile. greent-wasi's reactor (one thread waiting in epoll / kqueue) does the waiting, as for WASI sockets. Make `fd` non-blocking, try the operation first and wait only on `WouldBlock`; true can still be followed by `WouldBlock`, which means wait again. Call `embed::forget(fd)` before closing a descriptor that was waited on. A stopped run traps with `Stopped`.

Ayu's `ayu:net` handed every read and write to the pool with `blocking`: two thread handoffs per I/O, and under the same load as Go, 112 µs of CPU per request against Go's 23 µs.

The timeout's timer is looked at before readiness: a reactor wait completes on any poll after it registered, so a wake by the timer would read as ready. New tests in `tests/embed.rs`: on one worker, five threads that each wait for a byte another OS thread sends 300 ms later end in about 300 ms, and a socket nothing is sent to gives false. Checking readiness first makes the latter true.

## The reactor without system calls per wait (2026-12-13)

Ayu's profile of `GET /health` (4 workers, 64 connections) had 8.5% of the workers' time spinning on the reactor's one lock. Every wait registered the descriptor with the poller (`kevent` / `epoll_ctl`) while holding that lock, and the reactor thread deleted it after the wake: two system calls per wait. Sharding the lock alone made it worse: with the workers and the reactor thread calling `kevent` on one kqueue at once, system time per round trip went from 17 µs to 25 µs.

Now a descriptor is registered edge-triggered on its first wait and stays registered until `forget`; writability is added the first time a writer waits. Waiting makes no system call. An edge that comes while nobody waits sets a flag, which the next wait takes and returns at once. An edge that wakes waiters is used up by them, so after a wake the caller retries until `WouldBlock`. With several green threads on one descriptor (accept loops), one that got `WouldBlock` but had not started waiting when the edge came is not woken by it; the woken one accepts until `WouldBlock`. A wait that gives up (its timeout won) takes its waker off the list, so it does not use up a later edge. The waiters are in 64 shards by descriptor.

`guests/net-echo` with 64 connections doing 16-byte round trips (a C client, 4 workers, M5, 3 interleaved rounds of 1.28 million round trips):

| | CPU per round trip | user | system | round trips/s |
| --- | ---: | ---: | ---: | ---: |
| Before | 20.1 µs | 4.0 s | 21.8 s | 171,000 |
| After | 15.6 µs | 4.4 s | 15.6 s | 186,000–195,000 |

`forget` before closing matters more now: a registration stays until then, and a new descriptor with the same number would inherit it. Unit tests in `crates/greent-wasi/src/reactor.rs` cover data before the first wait, an edge while nobody waits, a wake, a reused descriptor number, adding writability, and a waiter that gave up.

## Memory limit (2026-12-10)

`Options::max_memory_size` (the CLI's `--max-memory-size`) caps the bytes the guest's memory may grow to: `memory.grow` past it returns -1, from any thread. Every green thread's store gets a `StoreLimits` with that size, and since the memory is shared, each store sees its whole size, so the cap applies to the memory, not to each thread (`patches/wasmtime-shared-memory-limits.patch` makes a shared memory's growth ask the store's limiter). The memory is created before any store, so a module whose memory starts above the cap fails in `run` instead. `None` (the default) installs no limiter.

## Limits

- `blocking`'s `f` cannot be stopped: on `stop()` the green thread traps at once, but `f` runs to its end on its OS thread and its result is dropped.
- A thread inside a host function that does not return for a long time without using `block_on` does not stop until it returns. If that is the main thread, `run` does not return either.
- A thread stopped under signal preemption keeps its Store, fiber stack and waiting future until the process exits.
- A module with exception tags (Ayu's modules) does not share its instance between threads (docs/09), and a module with per-thread globals does not reuse instances either.
- Reference types in `Val` (`funcref`, `externref`, ...) cannot be arguments or results; only numeric types are expected.
- Each run leaks its shared state (the parker's 1,024 shards, about 130 KB, and the WASI context), because every green thread's `Host` borrows it without reference counting.
- A `Program` creates its M:N executor on the first `run`; dropping the `Program` does not stop the executor's worker threads (it stops the ticker). The code of a `Program` that uses signal preemption is never freed either, since the signal handler recognizes wasm by its addresses.
- `run` needs the M:N executor (`ExecutorKind::Tokio` is for the CLI only), and must not be called from inside one of greent's green threads.

## Performance

What the CLI's path gained: one load of the flag in each wait's comparison and after each wait returns, one load and one branch per spawn, and one load per tick in the epoch callback. The parker and the waiter are unchanged apart from the new `wake_all`.

## Tests

`tests/embed.rs` checks, with WAT modules and a small `Embedder`:
- a host function reads `Host::thread`; `spawn` names children from their parent ("0.1", "0.1.1", "0.2"); the embedder's `ayu:clock.monotonic` replaces greent's
- with `Continue` from `thread_trapped` only the trapping thread ends and the main thread returns normally; with `Exit` the run ends with `End::Trap` and the waiting main thread is stopped too
- with threads waiting in `atomic.wait` and threads spinning in a loop (the main thread among them), `stop()` from a host function makes `run` return promptly with `End::Stopped`, `thread_done` is called for every thread, and every Store is dropped (`RunHandle::live_stores` reaches 0); with signal preemption and with epoch checks
- memory written by the main thread is read through `call_aside_async` inside a host function and through `call_aside` from an outside OS thread
- with one worker, five threads that sleep 300 ms in `blocking` finish in about 300 ms
- an entry with arguments and several results, a second run of the same `Program`, and the error for a missing entry

`tests/parker.rs` also got a test of `wake_all`.
