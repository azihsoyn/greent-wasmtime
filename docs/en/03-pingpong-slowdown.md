# Why pingpong gets slower as workers are added (2026-11-30)

The pingpong in `02-wasi-threads-as-green-threads.md` (100 pairs do 1,000 round trips over a channel with capacity 0, about 200,000 parks) took 85ms with 1 worker and 332ms with 8. It got slower as workers were added.

Measured with `scripts/bench.py` (median of 5 runs per condition, Apple M5 Pro 18 cores). The switches are the environment variables `GREENT_RESET_DEADLINE` and `GREENT_PARKER_SHARDS`.

## Conclusion

The main cause was **contention on the single lock of the park table**. Sharding the table by address took 8 workers from 302ms → 63ms, and sys time from 1,570ms → 120ms. macOS std `Mutex` (os_unfair_lock) waits in the kernel under contention, so the contention showed up as sys time and involuntary context switches.

## Isolating the cause (8 workers)

| Condition | Elapsed time | preemption | sys time | Involuntary context switches |
| --- | --- | --- | --- | --- |
| No change | 302ms | 31,046 | 1,570ms | 89,549 |
| Reset the deadline after returning from a wait | 281ms | 925 | 1,470ms | 75,439 |
| Shard the park table 64 ways | 63ms | 6,603 | 120ms | 11,980 |
| Both | 64ms | 190 | 110ms | 10,684 |

### Resetting the deadline: the extra interrupts went away, but they were not the cause of the slowdown

The epoch deadline is "the epoch at the last interrupt + 1", so if the epoch advanced while a thread was parked, the thread was interrupted the moment it was woken and returned to wasm (the epoch advances once per 1ms, yet there were 31,046 interrupts in 332ms × 8 workers). Resetting the time slice with `set_epoch_deadline(1)` every time a thread returns from a wait (`wait32` / `wait64` / `sched_yield`) cut interrupts to 925. But the elapsed time barely changed, so the interrupts themselves were cheap. Go also resets the time slice every time it starts running a goroutine, so this is also the correct semantics. It is now enabled by default.

### Waking while holding the lock

`notify` woke tasks with `oneshot::Sender::send` while holding the lock. When tokio pushes a woken task, it may wake the OS thread of an idle worker (a syscall), and the lock stays held during that time. Moving the wake to after the lock is released took 8 workers without sharding from 302ms → 229ms.

### Number of shards (deadline reset + wake outside the lock)

| Shards | 4 workers | 8 workers |
| --- | --- | --- |
| 16 | 65ms | 92ms |
| 64 | 48ms | 63ms |
| 256 | 45ms | 61ms |

The default is now 256. For the spawn and cpu workloads, the difference before and after the change was within noise.

## What remained after stage 1

Even after the stage 1 fix, 4 workers was the fastest (45ms), and 8 (61ms) and 16 were slower.

### Hypothesis 1, "the cost of idle workers searching for work": wrong

I built with `tokio_unstable` and collected per-worker numbers from tokio (`--metrics`). Parks, misses (woken but no work), and steals were all only in the hundreds, orders of magnitude fewer than the 200,000 operations. On the other hand, the total busy time of all workers grew in proportion to the number of workers (4: 179ms, 8: 466ms, 16: 888ms). The workers were rarely sleeping. **The same amount of operations took more CPU time with more workers**.

### tokio-only pingpong without wasm: the cause is on the greent side

`examples/tokio_pingpong.rs` (the same 100 pairs × 1,000 round trips with tokio tasks and mpsc) kept getting faster up to 16 workers (1 worker 9.2ms → 16 workers 2.3ms). The shape of the curve is not caused by tokio or the hardware.

### Removing locations that all cores write to: small effect

I removed, one at a time, the locations that all workers wrote to on every wait / notify (median of 7 runs each).

| Step | 4 workers | 8 workers | 16 workers |
| --- | --- | --- | --- |
| Before the fix | 45.8ms | 60.9ms | 56.1ms |
| Do not clone `Arc<Shared>` on every wait | 41.6ms | 58.5ms | 56.1ms |
| Waiter IDs: from a global atomic to a per-table number | 40.7ms | 57.3ms | 54.1ms |
| Keep stats counters per thread and sum them at exit | 45.7ms | 57.3ms | 53.6ms |
| Align the sharded tables to 128-byte boundaries (avoid false sharing) | 44.6ms | 54.0ms | 53.5ms |

### A shared lock on the guest side: there was none

I counted wait / notify addresses with `GREENT_TRACE_ADDRS=true`. There were 419 addresses with about 1,000 each, and all of them were per-thread park values. No lock is shared across pairs.

### The real cause: wasmtime's `SharedMemory::data_size()` took an RwLock

Sampling with macOS `sample` showed `SharedMemory::byte_size` near the top only with 8 workers. The wasmtime 51 implementation is `self.0.memory.read().unwrap().byte_size()` (`src/runtime/vm/memory/shared_memory.rs:193`). Even a read lock makes all cores write the reader count. The host-side bounds check (`GuestMemory::ptr`) called it on every wait / notify. `SharedMemory::data()` only reads the length atomically and does not take a lock (`src/runtime/memory.rs:1274`), so I changed the bounds check to use only `data()`.

| Workers | 1 | 2 | 4 | 6 | 8 | 12 | 16 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| After stage 1 | 84.9ms | 68.8ms | 46.2ms | 51.5ms | 60.7ms | 60.1ms | 58.3ms |
| After removing shared writes | 81.7ms | 53.3ms | 45.3ms | 47.6ms | 53.2ms | 49.3ms | 45.3ms |
| After removing the lock from the bounds check | 82.5ms | 46.3ms | 25.0ms | 20.2ms | 21.2ms | 24.8ms | 23.3ms |

User time is 200ms with 1 worker and 290ms with 16. CPU time now barely grows as workers are added. The spawn and cpu workloads did not get worse.

## Current state and what remains

- It gets faster up to 6 workers, then levels off at 20–25ms. CPU time does not grow, so this is not contention
- 6 matches the number of Super cores on the M5 Pro (`hw.perflevel0.physicalcpu`). The other 12 are Performance cores. Not yet confirmed whether this is due to the core type or to too few runnable threads (always 100 with 100 pairs)
- The cost of one round trip is about 9 times higher than the tokio-only pingpong (82ms vs 9ms with 1 worker. Note that the tokio version sends 2 messages per round trip, while the guest's std rendezvous channel involves more wait / notify calls than that)
