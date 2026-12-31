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

[Sightglass](https://github.com/bytecodealliance/sightglass)'s default suite, the 19 programs that are core modules (the other 10 are components, which not all of these runtimes run). Time between the programs' own `bench.start` and `bench.end`, so compiling is not included, except for the JavaScript engines, which compile while they run. Median of 21 runs, as a multiple of greent with Cranelift; below 1 is faster than greent. Geometric mean over the programs, ± is the standard error over the runners: 10 x86_64 (all AMD EPYC: five 9V74, three 7763, two 9V45) and 10 arm64 (seven Neoverse N2, three V3) GitHub runners, 2026-12-31, with greent's Cranelift patches as of fffc21b ([run](https://github.com/azihsoyn/greent-wasmtime/actions/runs/52941891258), [scripts](https://github.com/azihsoyn/greent-wasmtime/tree/345a30d6/exp)).

| | x86_64, 16 programs | arm64, 16 programs | x86_64, with SIMD (18) | arm64, with SIMD (18) |
| --- | ---: | ---: | ---: | ---: |
| greent, Cranelift | 1 | 1 | 1 | 1 |
| greent, LLVM | 1.015 ± 0.008 | 1.016 ± 0.000 | 1.016 ± 0.006 | 1.014 ± 0.000 |
| Wasmer 7.6.0, LLVM, default | 1.105 ± 0.008 | 1.070 ± 0.001 | 1.469 ± 0.046 | 1.573 ± 0.003 |
| Wasmer 7.6.0, LLVM, spec-compliant | 1.198 ± 0.008 | 1.152 ± 0.001 | 1.581 ± 0.044 | 1.681 ± 0.003 |
| Wasmtime 51, Cranelift | 1.233 ± 0.007 | 1.252 ± 0.002 | 1.219 ± 0.007 | 1.226 ± 0.002 |
| V8 in Node 26.15.1, TurboFan only | 1.152 ± 0.009 | 1.207 ± 0.008 | 1.201 ± 0.009 | 1.213 ± 0.008 |
| V8 in Node 26.15.1, default | 2.486 ± 0.022 | 2.409 ± 0.009 | 2.549 ± 0.022 | 2.384 ± 0.010 |
| JavaScriptCore in Bun 1.5.0 | 1.988 ± 0.021 | 1.907 ± 0.004 | 2.028 ± 0.018 | 1.875 ± 0.006 |

- Two runs of greent itself differ by up to 0.4% on these means.
- **Intel.** This run got no Intel runner. In [a comparison with Wasmer only](https://github.com/azihsoyn/greent-wasmtime/actions/runs/52936072808) on the same day, greent took 10% less time than spec-compliant Wasmer and 7% less than its default on four Xeon 6975P runners (mean over the 16 programs).
- **Wasmer's default is not fully spec compliant**, by its own documentation: it may drop a memory access whose only effect would be a trap. The spec-compliant row adds `--disable-non-volatile-memops`.
- **SIMD.** Wasmer takes 17 to 48 times greent's time on hex-simd and 11 to 24 times on intgemm-simd. The cause is not known; it may lie in how this comparison runs Wasmer. The columns with 16 programs leave these two out.
- **The JavaScript engines' defaults** start in a baseline compiler and optimize while the program runs, which is included in the time. The TurboFan row compiles everything with the optimizing compiler first.
- **splay** is left out of all means. It allocates GC objects: Wasmer's LLVM does not compile it, and Wasmtime 51 takes 24 to 25 times greent's time because of how it grows the GC heap, which is fixed in the Wasmtime that greent is based on. JavaScriptCore takes 0.70 (x86_64) and 0.82 (arm64) of greent's time, V8 1.68 and 1.73.
- **Where greent with Cranelift is behind** another runtime by about 5% or more, besides splay: three programs on x86_64, all behind Wasmer. On switch Wasmer takes 0.86 (spec compliant) and 0.88 (default) of greent's time: the program does little but jump through a table, and greent keeps the bounds check of the table safe against Spectre attacks, which costs time there. On tinygo-regex and richards Wasmer's default takes 0.95 (1.03 and 1.05 when spec compliant).
- greent's own LLVM is faster than its Cranelift by 7 to 9% on hashset, siphash, keccak, heapsort and tinygo-regex on x86_64 and by 6% on keccak on arm64. It takes 1.34 times as long on sieve on x86_64, and 1.27 (x86_64) and 1.19 (arm64) times as long on gcc-loops.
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
