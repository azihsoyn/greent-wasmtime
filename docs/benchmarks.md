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
- These programs use one thread. The next section compares threads.

### Threads

The C pthread program of the Threads section on the runtimes that run wasi-threads modules, with the program's own timer, so starting the runtime and compiling are not included. Time as a multiple of greent's; above 1 is slower than greent. Median of 11 runs on each of 12 GitHub runners with 4 CPUs, then the median per CPU model. arm64 is six Neoverse N2; x86_64 is the range over four CPU models (two EPYC 7763, two EPYC 9V74, one Xeon 6973P, one Xeon 6975P). 2026-12-31, greent 1ad4998e with Cranelift ([run](https://github.com/azihsoyn/greent-wasmtime/actions/runs/52970845721), [scripts](https://github.com/azihsoyn/greent-wasmtime/tree/efd2ed86/exp/threads)).

arm64:

| | greent | native | Wasmtime 46 | Wasmer 7.6.0, LLVM | V8, TurboFan only | V8, default | JavaScriptCore |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| pingpong, 1 pair x 20,000 | 14.7 ms | 20 | 22 | 21 | 25 | 25 | 25 |
| pingpong, 100 pairs x 1,000 | 23.6 ms | 6.8 | 30 | 11 | 20 | 21 | 13 |
| spawn + join 1,000 threads | 8.3 ms | 3.5 | 11 | 44 | 43 | 42 | 19 |
| spawn + join 10,000 threads | 56.1 ms | 5.1 | 16 | 65 | 69 | over 60 s | 181 |
| Mandelbrot, 1 thread | 519 ms | 1.02 | 1.36 | 1.03 | 1.06 | 1.70 | 1.05 |
| Mandelbrot, 4 threads | 530 ms | 1.00 | 1.35 | 1.04 | 1.09 | 1.60 | 1.04 |
| Mandelbrot, 8 threads | 537 ms | 0.99 | 1.33 | 1.02 | 1.07 | 1.32 | 1.03 |

x86_64:

| | greent | native | Wasmtime 46 | Wasmer 7.6.0, LLVM | WAMR 2.4.6, AOT | V8, TurboFan only | V8, default | JavaScriptCore |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| pingpong, 1 pair x 20,000 | 14–16 ms | 6.9–27 | 7.7–26 | 8.0–29 | 10–28 | 11–26 | 11–26 | 10–30 |
| pingpong, 100 pairs x 1,000 | 25–29 ms | 6.2–13 | 24–35 | 7.7–15 | 45–57 | 18–19 | 18–19 | 11–19 |
| spawn + join 1,000 threads | 6–12 ms | 2.7–3.4 | 8.3–12 | 31–48 | 13–24 | 18–44 | 18–46 | 11–18 |
| spawn + join 10,000 threads | 48–86 ms | 3.9–4.8 | 11–13 | 40–65 | 17–29 | 14–58 | 15–57 | 55–92 |
| Mandelbrot, 1 thread | 465–640 ms | 1.00–1.04 | 1.00–1.01 | 0.97–1.10 | 0.92–1.01 | 1.01–1.11 | 1.80–2.3 | 0.97–1.11 |
| Mandelbrot, 4 threads | 532–744 ms | 0.89–1.00 | 1.00–1.01 | 0.97–1.03 | 0.82–1.00 | 1.01–1.07 | 2.6–7.9 | 0.96–1.02 |
| Mandelbrot, 8 threads | 537–752 ms | 0.88–0.99 | 0.99–1.00 | 0.96–1.02 | 0.80–0.99 | 1.00–1.05 | 1.29–2.4 | 0.95–1.00 |

- **Threads that block or start** cost greent the least on every CPU model: the others use an OS thread for each thread of the program.
- **Where greent is behind.** On Mandelbrot with 4 and 8 threads on EPYC 9V74, native takes 0.88 to 0.89 of greent's time, WAMR 0.80 to 0.82, JavaScriptCore 0.95 to 0.96 and Wasmer 0.96 to 0.97. On the two Xeons Wasmer and JavaScriptCore take 0.96 to 0.98.
- **Mandelbrot with 1 thread** draws a quarter of the picture that the other two rows draw.
- **The JavaScript engines** have no wasi-threads, so a small script runs every thread in a Worker. It starts 250 Workers before the timer and uses them again, which helps them in the spawn rows.
- **WAMR** has no ready-made ahead-of-time compiler for arm64. On one of the six x86_64 runners its code stopped with an illegal instruction; the numbers leave that runner out.
- Wasmtime 46 is the last comparison point for Wasmtime here, because Wasmtime 51 no longer runs wasi-threads modules.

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

- **Threads on Wasmtime 51.** It no longer runs wasi-threads modules, so it cannot run the threaded programs. The comparisons here and in the README use Wasmtime 46.
