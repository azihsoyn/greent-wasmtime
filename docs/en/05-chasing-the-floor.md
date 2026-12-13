# Making it as fast as possible (2026-11-30)

Starting from the state at `04` (tokio + wasmtime 51 as is), we cut what could be cut on top of wasmtime. Measurements were taken on an Apple M5 Pro. During this session other processes (a virtual machine, antivirus scans, and so on) kept the load average at 5–12, so any two builds being compared were always measured alternately within the same session (`scripts/bench.py --bin A --bin B`).

## Results (start and end of this session, median of 9 runs within the same session)

| Workload | Workers | Start | End |
| --- | --- | --- | --- |
| WAT pingpong (about 200,000 parks) | 1 | 68.9ms | 34.0ms |
| | 4 | 15.6ms | 9.4ms |
| | 16 | 6.5ms | 6.2ms |
| std pingpong | 1 | 76.2ms | 44.0ms |
| | 16 | 9.7ms | 6.7ms |
| spawn 10,000 threads (spawn all, then join) | 1 | 146ms | 90ms |
| | 16 | 83ms | 47ms |
| spawnloop (spawn 1,000 threads and join, 50 times) | 1 | 353ms | 31ms (0.6µs per thread) |

## What helped (in order of effect)

| Change | Effect | Location |
| --- | --- | --- |
| Reuse the Store + Instance of a finished thread for the next spawn | spawnloop about 11×. In a wasi-threads module the only per-thread state is `__stack_pointer` / `__tls_base`, and `wasi_thread_start` sets both again, so this is safe | `src/runtime.rs` |
| Reuse fiber stacks instead of returning them to the OS (`Config::with_host_stack`) | spawn 10,000 threads 167 → 58ms. mmap / mprotect / munmap on every spawn took almost half the time | `src/stack_cache.rs` |
| Replace tokio with a Go-style scheduler (runnext, FIFO local queue, global queue, do not wake a worker if one is already spinning) | About 17% less per park (1 worker) | `src/executor.rs` |
| Add `Caller::block_on_poll` to wasmtime and make wait a synchronous host function (an async host function wraps the Future in a Box twice on every call) | About 15% less at 1 worker | `patches/wasmtime-main-block-on-poll.patch` |
| Use `parking_lot` for the park table lock | About 20% less at 16 workers | `src/parker.rs` |
| Instead of creating a channel to wake with, reuse a per-thread token (aligned to 128 bytes) | A few % | `src/parker.rs` |
| Borrowed waker (does not touch the reference count) | A few % | `src/executor.rs` |
| Space the WAT benchmark's turn values 128 bytes apart (at 4-byte spacing, 30 pairs contended for the same cache line) | A benchmark fix. The 16-worker number went 9.0 → 6.4ms | `guests/wat/pingpong.wat` |

## What did not help

| What we tried | Result |
| --- | --- |
| wasmtime pooling allocator | spawn got slower (100 → 218ms). On macOS, returned slots are discarded by overwriting them with mmap, and they page-fault when used again |
| wasmtime settings (backtraces, unwind info, stack size, `concurrency_support`) | All within noise |
| Change the final `ret` of the fiber switch to `br x30` (intended to avoid CPU return-address mispredictions) | No change |
| tokio `global_queue_interval` | No change. Disabling the LIFO slot made it much slower |

## The floor of one park

With 1 worker, one park costs about 170–180ns. Even with a single pair (2 threads, everything fits in cache) it was about 200ns → now around 170ns, so the cost is processing, not memory. Breakdown (`sample`, self time of each function):

| Category | Share |
| --- | --- |
| Fiber switching (`wasmtime_fiber_switch` and others) | about 39% |
| wasmtime framework (`catch_unwind_and_record_trap`, `BlockingContext`, `resume_fiber`, saving and restoring TLS) | about 30% |
| greent (Parker, scheduler, host functions) | about 25% |
| wasm code itself | about 3% |
| malloc / free | about 0% |

One park always involves 2 fiber switches (waiting thread → worker stack → woken thread). To make it 1, the waiting thread's fiber would have to jump directly to the woken thread's fiber. Every time wasmtime resumes a fiber, it saves and restores per-Store state in thread-local storage on the worker's stack (`Restore` in `resume_fiber`). A direct jump would break both this save/restore and the async Future model. On top of wasmtime, this is effectively the limit.

## Options from here

1. Fork wasmtime deeply and build direct fiber-to-fiber switching (targets 30–40% of a park. The scope of rework is large, and it is fragile)
2. Drop wasmtime and use a custom execution engine (park can get down to tens of ns, but computation gets slower unless we write a JIT)
3. Measure on Linux (macOS-specific costs: pthread mutex, mmap behavior, malloc. We can compare on Linux in Docker)


## Deferring the wake of an idle worker (2026-12-13)

A task that is woken or spawned goes to the current worker's `runnext` slot, and a sleeping worker was woken as well (as Go's `ready` and `newproc` call `wakep`), so that an idle worker could steal it. But when the spawner joins the new thread at once (Ayu's HTTP server does this for every request), or a thread notifies and then ends, the current thread blocks right away and the same worker runs the task in `runnext`. The woken worker finds nothing and sleeps again.

A task that goes to an empty `runnext` no longer wakes anyone, when a worker is asleep and none is searching (with every worker busy there is no one to wake, and it goes as before). If more work comes to the same worker (`runnext` is taken), it wakes as before. If the current thread keeps running for more than 5 µs (a parent that spawns one child, computes, and then joins), the worker wakes at once for its next 64 such tasks. A task still waiting is handed to a sleeping worker that the ticker wakes at the next tick (`Executor::defer_wakes` and `tick`; without a ticker nothing is deferred). `GREENT_LAZY_WAKE=false` wakes every time, as before.

Apple M5 Pro, 4 workers:

| Measured | Before | After |
| --- | --- | --- |
| Spawn and join at once (one round) | 590-605 ns | 402-409 ns |
| Sleep 50 µs, then spawn and join, 50,000 times: wakes sent | about 50,000 | 260-520 |
| The same: CPU time | 0.81-1.15 s | 0.61-0.72 s |
| Spawn a child, compute, then join (one round) | 11.2-11.7 µs | 11.4-11.7 µs |
| cbench pingpong 100 1000 / mandel with 8 threads | 4.0-4.6 / 50-51 ms | 3.6-4.3 / 50-52 ms |
| Starting 1,000 QuickJS workers | 35.6-47.2 ms | 33.5-35.6 ms |

Without the 5 µs check, a child spawned while the parent computed ran in series with it: 11.6 to 20.8 µs.
