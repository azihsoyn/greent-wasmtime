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

- **Wasmtime.** Wasmtime 51 no longer runs wasi-threads modules, so it cannot run these programs. The README's tables compare with Wasmtime 46, measured earlier.
