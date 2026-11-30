# Comparison with other runtimes (2026-11-30)

We ran the same wasi-threads guests on native (the same source built for macOS), wasmtime 46.0.3 (the last version with official wasi-threads support; one wasm thread = one OS thread), and greent. Times are measured by the guest itself and do not include module compilation or startup. Each value is the median of 5 runs, alternating the three runtimes one run at a time (`scripts/compare-runtimes.py`). Apple M5 Pro, but the load average during the measurement was high, 15-28.

wasmtime 46 and greent compile wasm with the same Cranelift. The only differences are how threads are created and the scheduler.

| Workload | Native | wasmtime 46 (1:1) | greent 6 workers | greent 16 workers |
| --- | --- | --- | --- | --- |
| Mandelbrot 1600x1200, 8 threads | 201ms | 204ms | 489ms | 367ms |
| pingpong 100 pairs × 1,000 round trips | 304-381ms | 794-809ms | 4.3ms | 4.4ms |
| spawn 2,000 threads | 29ms | 45-46ms | 10.6ms | 11.4ms |
| spawn 10,000 threads | 356-370ms | 219-229ms | 48.7ms | 48.3ms |
| timeouts 50 pairs × 200 times (100 consecutive 200µs timeouts, so about 20ms is the lower bound) | 32.6ms | 77.9ms | 25.0ms | — |

- In workloads with many waits and thread startups, greent is 3-180 times faster than wasmtime (1:1). It does not go through OS thread switches or the kernel futex
- In Mandelbrot, which is pure computation, greent is 1.8-2.4 times slower. The cause is in the next section

## The cause of the slow computation is epoch interruption (a correction of an earlier explanation)

When we added the Mandelbrot demo after `05`, we wrote "it is 1.86 times slower than native with 1 thread because of the difference between Cranelift and LLVM" (in the message of commit `0b9e491`). This was wrong. wasmtime 46, with the same Cranelift, computes as fast as native.

greent uses `Config::epoch_interruption(true)` for preemption. With this enabled, Cranelift inserts a comparison against the deadline and a branch at the head of every loop and at every function entry. The inner loop of Mandelbrot is only a few instructions, so this cost is large.

| Run (Mandelbrot, 1 thread, 3 times) | Render time |
| --- | --- |
| Native | 1.58s |
| wasmtime 46 | 1.60-1.61s |
| greent, with epoch (default) | 2.91-2.96s |
| greent, without epoch (`GREENT_EPOCH=false`) | 1.56-1.61s |

With epoch turned off, computation is as fast as wasmtime, but a thread that only computes can no longer be interrupted (the other threads on that worker have to wait).

In wasmtime, a PR that makes this check cheaper is in progress: [#12990 MMU-based epoch interruption](https://github.com/bytecodealliance/wasmtime/pull/12990) (the implementation of [#1749](https://github.com/bytecodealliance/wasmtime/issues/1749)). It reduces the check at the loop head to "read a special page once". To interrupt, it makes that page unreadable and switches in the signal handler. In the PR's measurements, the overhead on SpiderMonkey goes from 14.4% to 2.8%. For short loops like greent's Mandelbrot, the overhead of the current method is 85%, which is data for a "near worst case" that could be added to the PR.

## What was not compared

WAMR (iwasm, supports wasi-threads) was not compared, because the steps needed to build it (installing cmake in a venv, fetching the source and building it) were blocked by an automatic safety check. The WAMR that is easy to use on this Mac is an interpreter, so it would differ greatly in computation speed.

## The mode without interruption, and the MMU method of #12990 (continued the same day)

### wasmtime is fast because it does not use epoch

The wasmtime 46 CLI is as fast as native on Mandelbrot because it does not enable epoch interruption by default (this is unrelated to #12990). Using the CLI from the PR #12990 branch (wasmtime 50.0.0-dev) to compare Mandelbrot without threads (`wasm32-wasip1`, `THREADS=0`), wasmtime with epoch enabled becomes just as slow as greent.

| Run (macOS, 1 thread) | Render time |
| --- | --- |
| No check | 1.51-1.56s |
| `-W epoch-interruption=y,timeout=600s` | 2.79-2.84s (+83%) |

### The mode without interruption (`GREENT_EPOCH=false`)

| Run (Mandelbrot, 8 threads, 8 cores) | Render time |
| --- | --- |
| Native | 219ms |
| wasmtime 46 (1:1) | 236ms |
| greent 8 workers, with interruption | 455ms |
| greent 8 workers, without interruption | 225ms |

In exchange, a thread that only computes can no longer be interrupted. With 1 worker, running a compute-only thread (a loop of 1e9 iterations) and a pingpong pair (1,000 round trips) at the same time (`stress starve`):

| Run | Time until pingpong finishes |
| --- | --- |
| greent, with interruption | 1.3-1.5ms |
| greent, without interruption | 127-131ms (waits until the compute thread finishes) |
| wasmtime 46 (1:1, the OS interrupts) | 5.7ms |

### The MMU method of #12990

The MMU method is Linux-only (x86_64 / aarch64). On macOS it fails with `MMU interruption is supported only on x86_64 and aarch64 linux`. We built the PR inside a Docker Linux arm64 container and measured there (`scripts/mmu/bench-in-linux.sh`).

| Method (Linux arm64 container, 1 thread, 3 times) | Render time |
| --- | --- |
| No check | 1.58-1.60s |
| epoch method | 2.88-2.92s (+83%) |
| MMU method | 1.59-1.62s (less than +1%) |

On short loops, the overhead is 83% with the epoch method and less than 1% with the MMU method. If greent adopts it, we expect to keep interruption and still compute as fast as wasmtime. However, the MMU method is Linux-only, and the PR is based on wasmtime 50.0.0-dev (greent applies patches outside Cranelift to 51.0.0).

## Comparison with the component model's cooperative threads

wasmtime's cooperative threads ([#11751](https://github.com/bytecodealliance/wasmtime/pull/11751), the component model's 🧵) let threads inside one component yield to each other voluntarily and run in turn. They do not run in parallel on multiple cores. wasi-libc implements C pthreads on top of them ([wasi-libc #799](https://github.com/WebAssembly/wasi-libc/pull/799), the `experimental-coop-threads` sysroot of wasi-sdk 34). Rust's `std::thread` does not use cooperative threads on WASIp3 yet (`thread.new-indirect` does not appear in a `wasm32-wasip3` build).

We built the same C source (`guests/cbench/bench.c`: a pingpong with pthread mutex + cond, a spawn with `pthread_create` / `join`, and a Mandelbrot that shares rows by an atomic row number) in 3 ways (`guests/cbench/build.sh`). The cooperative-thread version ran on the wasmtime main (52.0.0-dev) CLI with `-W component-model-async=y,component-model-async-stackful=y,component-model-more-async-builtins=y,component-model-threading=y -S p3=y,max-fibers=100000` (the per-Store fiber limit is 64 by default, and the 200-thread pingpong exceeds it and fails). Cooperative threads run on only 1 core, so we also measured greent with 1 worker. Times are measured by the guest itself, median of 5 alternating runs each (`scripts/compare-coop.py`).

| Workload | Native | wasmtime 46 (1:1) | greent 1 worker | greent 6 workers | wasmtime cooperative threads |
| --- | --- | --- | --- | --- | --- |
| pingpong 100 pairs × 1,000 round trips | 509ms | 651ms | 23ms | 5.0ms | 82ms |
| spawn 2,000 threads | 27.5ms | 36.7ms | 9.3ms | 8.1ms | 7.0ms |
| spawn 10,000 threads | 320ms | 157ms | 32.6ms | 34.9ms | 33.4ms |
| Mandelbrot 1600x1200, 8 threads | 200ms | 202ms | 2,967ms | 507ms | 1,569ms |

- In pingpong, which has many waits, greent is 3.6 times faster on the same single core (23ms vs. 82ms). In parallel, it is 16 times faster (5.0ms)
- Thread startup is about the same (cooperative threads are slightly faster)
- In Mandelbrot, cooperative threads run on 1 core and are not parallel, but they have no epoch check, so single-core computation is as fast as wasmtime (1,569ms). greent with 1 worker is slower because of the epoch check (2,967ms; about 1,600ms with `GREENT_EPOCH=false`). greent with 6 workers runs in parallel and takes 507ms
- Native C, if it uses FMA (multiply and add in one instruction without intermediate rounding), produces an image that differs from wasm, so it is built with `-ffp-contract=off`

We added `fd_close` / `fd_seek` / `fd_fdstat_get` (standard input and output only), which C stdio needs, to greent.

## The real cause of the epoch overhead is register saving (a correction of the explanation above)

The section above said "the epoch check (a comparison against the deadline and a branch) is heavy for short loops". This was wrong. The 3 check instructions themselves cost almost nothing. The slowness came from register allocation in Cranelift in wasmtime 51 and earlier.

- With the check inserted, the inner loop of Mandelbrot generated by wasmtime 51 wrote x, y, cx and cy to the stack and read them back on every iteration (`stur` / `ldur`). The runtime function called when the check triggers clobbers registers, and the saves for it were done across the whole loop instead of on the rarely taken path. The memory round trip enters the computation's dependency chain on every iteration, so it becomes almost 2 times slower
- Running the same instruction sequences (with the check, without it, and with the check at different positions or in different forms) natively with inline asm gives about 1,580ms for all of them, with no difference. Shifting the loop's start address in 4-byte steps within 64 bytes changes nothing. The interval of the timer that updates the epoch counter (1ms and 1s) also does not matter
- In wasmtime main, the saves were gone. With `git bisect` (170 commits from the v51.0.0 branch point to main), we identified the fix as [wasmtime#15331](https://github.com/bytecodealliance/wasmtime/pull/15331) "Update regalloc2 to v0.15.3". regalloc2 0.15.3 can now be told "which blocks are cold" through `is_block_cold` ([regalloc2#279](https://github.com/bytecodealliance/regalloc2/pull/279)), and the Cranelift side of #15331 implements it. greent also depended on regalloc2 0.15.3, but cranelift-codegen 0.138.0 does not provide this information, so all blocks were treated as hot
- We applied the cranelift-codegen part of #15331 (`machinst/vcode.rs`: `is_block_cold`, and reassigning the source location of the save instructions placed before cold blocks) to 0.138.0 (Wasmtime main includes #15331, so this patch was removed; it remains in commit 19f264f). Applying only #15329, #15161 and #15241 did not remove the saves

After applying it (Mandelbrot 1600x1200, 8 threads, 3 times):

| greent | With interruption | Without interruption |
| --- | --- | --- |
| 1 worker | 1,569-1,626ms (previously 2,967ms) | 1,583-1,592ms |
| 8 workers | 201-206ms (previously 370ms) | 202-210ms |
| Native (8 threads) | 202-233ms | |

Computation is now as fast as native while keeping interruption. Results of re-running `compare-coop.py` (greent with 8 workers):

| Workload | Native | wasmtime 46 (1:1) | greent 1 worker | greent 8 workers | wasmtime cooperative threads |
| --- | --- | --- | --- | --- | --- |
| pingpong 100 pairs × 1,000 round trips | 506ms | 666ms | 21ms | 5.6ms | 82ms |
| spawn 2,000 threads | 23.9ms | 31.9ms | 5.8ms | 5.8ms | 6.2ms |
| spawn 10,000 threads | 325ms | 156ms | 32.5ms | 30.9ms | 32.0ms |
| Mandelbrot 1600x1200, 8 threads | 205ms | 203ms | 1,559ms | 200ms | 1,583ms |

With this, greent has almost no reason left to adopt #12990 (the MMU method) to make the epoch check cheaper. Without the register saves, the cost of the check was small to begin with.
