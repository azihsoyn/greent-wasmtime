<p align="center"><img src="assets/logo.svg" width="160" alt="greent logo: a cup of green tea whose steam rises as three intertwined threads"></p>

# greent-wasmtime

**greent** runs WebAssembly threads as green threads (and, yes, it reads a bit like green tea) on top of [Wasmtime](https://github.com/bytecodealliance/wasmtime).

It takes an unmodified `wasm32-wasip1-threads` program (Rust `std::thread`, C pthreads) and schedules its threads M:N: many Wasm threads on a few OS threads. Each Wasm thread runs on a Wasmtime async fiber. `memory.atomic.wait` parks only the fiber, not the OS thread, and epoch interruption preempts threads that never block.

> **Status: research project.** This is not an official Bytecode Alliance or Wasmtime project and is not affiliated with them. It depends on a patched Wasmtime 51, supports only a handful of WASI functions (args, environ, clocks, stdio output, exit, yield), and the direct fiber-to-fiber switch is implemented for aarch64 only (other targets fall back to switching through the scheduler). The research notes in `docs/` are in Japanese.

## Results

All numbers below are guest-measured medians on an 18-core Apple Silicon machine. Every runtime runs the same C pthread program (`guests/cbench`). "wasmtime coop" is Wasmtime main running component-model cooperative threads (WASIp3), which run on one core.

| workload | native | wasmtime 46 (1:1 threads) | greent, 8 workers | wasmtime coop |
| --- | --- | --- | --- | --- |
| pingpong, 100 pairs x 1,000 round trips (mutex + condvar) | 506 ms | 666 ms | 5.6 ms | 82 ms |
| spawn + join 2,000 threads | 23.9 ms | 31.9 ms | 5.8 ms | 6.2 ms |
| spawn + join 10,000 threads | 325 ms | 156 ms | 30.9 ms | 32.0 ms |
| Mandelbrot 1600x1200, 8 threads | 205 ms | 203 ms | 200 ms | 1,583 ms |

Compute runs at native speed with preemption enabled. That needed the cold-block hint described below.

## How it works

- **Rewrite**: `memory.atomic.wait32/wait64/notify` are rewritten into host imports, so a wait becomes a fiber suspension (`src/rewrite.rs`).
- **Parker**: waiters live in a sharded table keyed by address. The value comparison and the enqueue happen under the same shard lock, so no wakeup is lost (`src/parker.rs`).
- **Executor**: a work-stealing scheduler modeled on Go's (runnext slot, FIFO local queues, a global injector, spinning-worker rules) (`src/executor.rs`).
- **Fiber handoff**: when a thread blocks and another is ready on the same worker, greent switches directly from one fiber to the next instead of going back through the scheduler (`patches/*handoff*`).
- **Instance and stack reuse** for wasi-threads instances (`src/runtime.rs`, `src/stack_cache.rs`).

## Patches to Wasmtime

`patches/` holds changes to crates from crates.io. `scripts/vendor-wasmtime.sh` applies them into `vendor/`, and `Cargo.toml` points `[patch.crates-io]` at that directory.

| patch | what it does |
| --- | --- |
| `wasmtime-51-block-on-poll.patch` | `Caller::block_on_poll`: suspend the current fiber from a sync host function until a future is ready |
| `wasmtime-51-fiber-handoff.patch`, `wasmtime-internal-fiber-51-handoff.patch` | Switch directly from one fiber to another (aarch64 assembly) |
| `cranelift-codegen-0.138-tell-regalloc-cold-blocks.patch` | Backport of part of [wasmtime#15331](https://github.com/bytecodealliance/wasmtime/pull/15331): tell regalloc2 which blocks are cold, so the epoch check's slow path no longer forces spills inside hot loops (this halved Mandelbrot time) |

## Build and run

Requires Rust 1.97+ (the MSRV of Wasmtime 51) with the `wasm32-wasip1-threads` target.

```sh
scripts/vendor-wasmtime.sh            # copy and patch wasmtime / fiber / cranelift-codegen into vendor/
cargo build --release
(cd guests/threads-basic && cargo build --release --target wasm32-wasip1-threads)
./target/release/greent --workers 4 guests/threads-basic/target/wasm32-wasip1-threads/release/threads_basic.wasm
```

`greent [--workers N] [--tick-us N] [--stats] <guest.wasm|guest.wat> [guest args...]`. Environment variables named `GREENT_*` (see `src/main.rs`) toggle individual mechanisms for experiments.

| script | purpose |
| --- | --- |
| `scripts/check.sh` | correctness battery across worker counts (needs `guests/stress` and `guests/threads-basic` built for `wasm32-wasip1-threads`; CI runs it on Linux x86_64, Linux aarch64 and macOS aarch64) |
| `scripts/demo-mandelbrot.sh` | renders Mandelbrot natively and on greent, and checks that the images are byte-identical |
| `guests/cbench/build.sh`, `scripts/compare-coop.py` | the runtime comparison above (needs wasi-sdk 34+) |

## License

Apache-2.0 WITH LLVM-exception, the same license as Wasmtime (see `LICENSE`). The files in `patches/` are modifications of Wasmtime and Cranelift source code.
