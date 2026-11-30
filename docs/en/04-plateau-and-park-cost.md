# The plateau at 6 workers, and the breakdown of one park (2026-11-30)

This note looks at the two issues left after `03-pingpong-slowdown.md`. Measurements were taken on an Apple M5 Pro (6 Super cores + 12 Performance cores).

## A. Why it plateaus at 6 workers

pingpong (100 pairs × 1,000 round trips) got faster up to 6 workers. Beyond that it stayed flat at 20–25ms. 6 matches the number of Super cores.

### What we checked

| Hypothesis | How we checked | Result |
| --- | --- | --- |
| Some workers are idle (amount of work or imbalance) | Per-worker busy time with `--metrics` | At any count from 4 to 16, every worker was 91–97% busy. No worker is idle |
| Not enough runnable threads | Keep the total number of round trips fixed and use 100 / 400 / 1,600 pairs | With every pair count it goes flat at 6–8 workers, and the point does not move |
| Performance cores are slow | Pure computation with thread count = worker count (the slowest thread decides the elapsed time) | 1 thread 24.2ms, 7 threads 25.0ms, 16 threads 28.0ms. No jump at the 7th thread. Native code has the same shape |

At 16 workers, the time per poll was about 3 times that at 6 workers (6 workers about 2.2µs, 16 workers about 7.2µs). All workers are busy, but each poll gets heavier. The cause is neither the core type nor the amount of work.

### Cause: collisions in the park table

In the worker thread profile (the `sample` call tree aggregated with `scripts/sample_self.py`), at 16 workers about half of the worker time was spent waiting on locks inside the kernel (`__psynch_mutexwait` 35%, `__psynch_mutexdrop` 15%). The callers were the Parker's wait and notify. The cause was collisions between the sharded tables.

- The table selection `(addr >> 2) % 256` effectively looks only at the low 10 bits of the address. The guest's park values sit at similar positions inside each thread's region, so 411 addresses landed in 111 of the 256 tables (up to 9 in one table). With Fibonacci hashing (the high bits of `addr * 0x9E3779B97F4A7C15`) they spread over 183 tables (up to 5)
- macOS `pthread_mutex` sleeps in the kernel as soon as there is contention, so every collision adds a round trip of waiting and waking in the kernel
- While holding the lock, the code allocated the oneshot, computed SipHash, and allocated and freed the wait queue

| Stage | 6 workers | 8 | 12 | 16 |
| --- | --- | --- | --- | --- |
| Before the fix (end of `03`) | 19.6ms | 21.6ms | 24.9ms | 23.1ms |
| Fibonacci hashing | 15.5ms | 15.8ms | 13.1ms | 12.0ms |
| + shorter critical section (allocate outside the lock, hash is just a multiplication of the address, reuse empty wait queues, no Vec when waking a single waiter) | 13.8ms | 15.0ms | 12.6ms | 10.0ms |
| + tables 256 → 1,024 | 13.8ms | 13.1ms | 10.1ms | 8.5ms |

Raising the table count to 4,096 or 16,384 gave the same result as 1,024. The default is 1,024 (`GREENT_PARKER_SHARDS`). In the 16-worker profile after the fix, lock waiting dropped to about 21%, and time where tokio workers are idle and sleeping (`__psynch_cvwait`) started to appear at 7%.

## B. Breakdown of one park

With 1 worker, one park cost about 350ns in greent, and about 41ns in a pingpong written with tokio only. We kept the same pingpong shape, added components one layer at a time, and compared (median of 7 runs each, about 200,000 parks).

| Layer | Contents | 1 worker | Per park | Difference from previous layer |
| --- | --- | --- | --- | --- |
| (a) | tokio tasks + tokio mpsc (`examples/tokio_pingpong.rs`) | 8.3ms | 41ns | — |
| (b) | tokio tasks + greent Parker (`examples/parker_pingpong.rs`) | 20.8ms | 104ns | +63ns: Parker (oneshot allocation and free, table lock) |
| (c) | WAT guest on greent. Uses wait / notify directly, without std (`guests/wat/pingpong.wat`) | 60.9ms | 305ns | +201ns: wasm, fibers, host calls |
| (d) | Rust std guest on greent (`guests/stress`) | 70.8ms | 354ns | +49ns: guest std (rendezvous channel and Thread::park) |

With 16 workers: (a) 2.3ms, (b) 5.6ms, (c) 8.1ms, (d) 9.0ms.

### What is in the roughly 200ns of (c)

Per-component probes (`examples/probe_costs.rs`, 1 worker, per operation):

| Operation | Per operation |
| --- | --- |
| Empty wasm loop | 0.5ns |
| Synchronous host function call | 2ns |
| Async host function (returns immediately) | 25ns |
| Async host function (wakes itself and suspends once) | 385ns |
| The same self-wake with tokio only | 225ns |
| Create a oneshot, send, and receive | 115ns |

A round trip of suspending and resuming a fiber is 385 − 225 = about 160ns. `tokio::task::yield_now` puts the worker to sleep and checks I/O when no other task is runnable, so it takes 12.8µs per call and could not be used for the comparison.

Profile of the WAT version with 1 worker (self time of each function, `GREENT_EVENT_INTERVAL=1000`):

| Category | Share |
| --- | --- |
| Fiber switching (`wasmtime_fiber_switch` and others) | 22.8% |
| wasmtime async call framework (`BlockingContext`, `catch_unwind_and_record_trap`, trampolines) | 19.1% |
| tokio scheduler | 16.5% |
| malloc / free | 12.3% |
| greent (Parker, host functions) | 11.7% |
| Kernel (reading the clock, `kevent`) | 9.5% |
| wasm code itself | 3.4% |

- malloc / free happens at 3 places per park: wasmtime boxing the Future for each async host call, the oneshot, and wasmtime's `block_on`
- The clock reads come from tokio workers measuring the average poll time. A build without `tokio_unstable` had the same speed (62.5ms and 65.4ms)
- tokio checks I/O and timers with `kevent` every 61 polls. With the interval set to 1,000, at 1 worker the WAT version went 60.8ms → 50.4ms and the std version 71.0ms → 60.4ms (about 50ns less per park). No change at 16 workers. A wider interval also delays timer checks, so the default stays at 61, and it can be changed with `GREENT_EVENT_INTERVAL`

### Summary

The wasm code itself is a few percent. Most of one park is the work of "suspending and resuming the fiber", "returning to tokio and getting polled again", and "creating a channel to wake with". As long as we sit on top of wasmtime async (fibers) and tokio, the roughly 160ns of the fiber round trip and the cost of the wasmtime framework, tokio, and allocation are hard to cut. To cut them, we would compare against option (5), a custom execution engine (one that combines stack switching and the scheduler into one).
