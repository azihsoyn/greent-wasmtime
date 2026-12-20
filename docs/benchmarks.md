# Benchmarks: where greent stands

In one line: **blocking threads are 10 to 100 times faster than native OS threads, plain parallel compute runs at native speed, Wasm code is 1.2 to 1.6 times native's time, and Ayu's tasks match Go's channels but start 1.9 times slower than goroutines.**

greent b4f8d2f, 2026-12-10, Apple M5 Pro (6 performance + 12 efficiency cores), macOS. Median of 7 rounds, every program run in turn so that all of them share the same background load. Other work kept the 1-minute load average at 12.2–17.2 during the run, so the absolute times are higher than on an idle machine; compare the ratios. `scripts/standing.py` prints these tables.

## Threads

The same C pthread program (`guests/cbench`) natively and on greent, with the guest's own timer. greent runs one worker per CPU.

| | native | greent | greent / native |
| --- | ---: | ---: | ---: |
| pingpong: 100 pairs x 1,000 round trips (mutex + condvar) | 492 ms | 4.76 ms | 0.01x |
| spawn + join 10,000 threads | 433 ms | 37.9 ms | 0.09x |
| Mandelbrot 1600x1200, 8 threads | 201 ms | 203 ms | 1.01x |

- A thread that blocks parks only its green thread, and a switch between green threads costs a function call's worth, not a trip through the OS scheduler.
- Mandelbrot never blocks: it shows that preemption (by a signal) costs nothing measurable.

## Compute

Wall time, including start-up. greent's compiled code is cached before the rounds, as the CLI caches it on disk. Default Cranelift (no LLVM).

| | native | greent | greent / native |
| --- | ---: | ---: | ---: |
| zstd -12 -T1, 114 MB of Rust source | 1,065 ms | 1,537 ms | 1.44x |
| zstd -12 -T8, 114 MB of Rust source | 317 ms | 504 ms | 1.59x |
| QuickJS: Octane typescript x4 | 4,141 ms | 5,003 ms | 1.21x |
| QuickJS: Octane raytrace x40 | 778 ms | 1,245 ms | 1.60x |

- Native QuickJS dispatches bytecode with computed goto; Wasm has no indirect jumps to labels, so the Wasm build uses switch dispatch. Natively, switch dispatch alone costs about 7% ([docs/en/13](en/13-quickjs.md)).
- Most of the gap is the generated code, not greent's scheduler: a build with LLVM (`--features llvm`) narrows it from the second run on ([docs/en/12](en/12-llvm-backend.md)).

## Other Wasm runtimes

[Sightglass](https://github.com/bytecodealliance/sightglass)'s default suite, the 19 programs that are core modules (the other 10 are components, which not all of these runtimes run). Time between the programs' own `bench.start` and `bench.end`, so compiling is not included, except for the JavaScript engines, which compile while they run. Minimum of 7 runs, as a multiple of greent with Cranelift; below 1 is faster than greent. Geometric mean over the programs, ± is the standard error over the runners: 6 x86_64 (AMD EPYC and Intel Xeon) and 4 arm64 (Neoverse N2) GitHub runners, 2026-12-21, with greent's Cranelift patches as of 5b227a3 ([run](https://github.com/azihsoyn/greent-wasmtime/actions/runs/50642235989), [scripts](https://github.com/azihsoyn/greent-wasmtime/tree/13f7362/exp)).

| | x86_64, 16 programs | arm64, 16 programs | x86_64, with SIMD (18) | arm64, with SIMD (18) |
| --- | ---: | ---: | ---: | ---: |
| greent, Cranelift | 1 | 1 | 1 | 1 |
| greent, LLVM | 0.965 ± 0.013 | 0.990 ± 0.001 | 0.969 ± 0.012 | 0.991 ± 0.001 |
| Wasmer 7.6.0, LLVM, default | 1.002 ± 0.012 | 0.960 ± 0.002 | 1.287 ± 0.056 | 1.423 ± 0.002 |
| Wasmer 7.6.0, LLVM, spec-compliant | 1.075 ± 0.013 | 1.033 ± 0.001 | 1.376 ± 0.057 | 1.520 ± 0.001 |
| Wasmtime 51, Cranelift | 1.131 ± 0.007 | 1.133 ± 0.001 | 1.117 ± 0.006 | 1.117 ± 0.001 |
| V8 in Node 26.15.1, TurboFan only | 1.046 ± 0.007 | 1.095 ± 0.002 | 1.085 ± 0.005 | 1.108 ± 0.001 |
| V8 in Node 26.15.1, default | 2.180 ± 0.042 | 2.103 ± 0.004 | 2.227 ± 0.053 | 2.095 ± 0.004 |
| JavaScriptCore in Bun 1.5.0 | 1.789 ± 0.029 | 1.637 ± 0.000 | 1.820 ± 0.031 | 1.632 ± 0.003 |

- Two runs of greent itself differ by up to 0.2% on these means.
- **Wasmer's default is not fully spec compliant**, by its own documentation: it may drop a memory access whose only effect would be a trap. The spec-compliant row adds `--disable-non-volatile-memops`. On arm64 Wasmer's default is the fastest of all on the 16 programs.
- **SIMD.** Wasmer takes 12 to 49 times greent's time on hex-simd and 7 to 23 times on intgemm-simd. The cause is not known; it may lie in how this comparison runs Wasmer. The columns with 16 programs leave these two out.
- **The JavaScript engines' defaults** start in a baseline compiler and optimize while the program runs, which is included in the time. The TurboFan row compiles everything with the optimizing compiler first.
- **splay** is left out of all means. It allocates GC objects: Wasmer's LLVM does not compile it, and Wasmtime 51 takes 14 to 15 times greent's time because of how it grows the GC heap, which is fixed in the Wasmtime that greent is based on. JavaScriptCore takes 0.40 (x86_64) and 0.45 (arm64) of greent's time, V8 0.98 and 1.07.
- **Where greent with Cranelift is behind** another runtime by 15% or more: switch on x86_64 (Wasmer 0.82), rust-protobuf (Wasmer's default 0.78 on arm64 and 0.81 on x86_64; 1.07 and 1.12 when spec compliant), and gcc-loops on arm64 (Wasmer's default 0.82; 0.95 when spec compliant).
- greent's own LLVM is 20% faster than its Cranelift on tinygo-regex on x86_64 and 14% on arm64, and 14% faster on siphash on arm64. On sieve on arm64 it takes 1.65 times as long as Cranelift.
- These programs use one thread. Threads are not compared between runtimes yet.

## Ayu tasks

Ayu's `bench/concurrent` (Ayu 1f9b642, built against this greent), against the same workloads in Go. Each program times itself.

| | Ayu on greent | Go | Ayu / Go |
| --- | ---: | ---: | ---: |
| pingpong: unbuffered channels | 3.06 ms | 2.81 ms | 1.09x |
| spawn: start and join 10,000 tasks | 6.81 ms | 3.62 ms | 1.88x |
| pipeline: a channel shared by 4 workers | 9.93 ms | 9.82 ms | 1.01x |
| parallel: `fib(35)` in 8 tasks | 25.8 ms | 21.1 ms | 1.22x |

- Most of the time of `spawn` is now in Ayu's spawn hook (a formatted thread name and three shared reference counts per task); greent's own part shrank in #126 and #127.

## Not compared

- **Threads on Wasmtime.** Wasmtime 51 no longer runs wasi-threads modules, so it cannot run the threaded programs. The README's tables compare with Wasmtime 46, measured earlier.
