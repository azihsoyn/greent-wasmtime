# Using wasi-threads as the base for green threads (2026-11-30)

## Approach

The first note said "define our own guest ABI (spawn / yield / chan_send / chan_recv / sleep) and switch the shadow stack and `__tls_base` ourselves". Instead, we build directly on the wasi-threads mechanism.

- 1 thread = 1 Store + 1 Instance = 1 tokio task. All Instances import the same SharedMemory
- `__stack_pointer` and `__tls_base` are per-Instance globals, so each thread has its own. wasi-libc's `pthread_create` allocates the stack and TLS, and `wasi_thread_start` sets the globals. We do not need to switch them ourselves
- `memory.atomic.wait32/64` and `notify` are rewritten at load time into calls to the host functions `greent.wait32 / wait64 / notify` (`src/rewrite.rs`). A waiting thread does not stop the worker. It parks as a Future (`src/parker.rs`)
- As a result, the guest's `std::thread` / `Mutex` / `mpsc` / `join` work without changes. `wasi.thread-spawn` takes the role of the custom ABI's spawn, std's mpsc takes the role of chan, and `sched_yield` takes the role of yield
- A preempted thread is put back on tokio's inject queue (the global queue) (`src/sched.rs`, probe_balance in `01-wasmtime-status.md`)

### What the rewrite does

- It adds 3 imports, so the indices of defined functions shift by 3. They are renumbered with `function_index` of `wasm_encoder::reencode::Reencode` (this applies to call / export / element / start / the name section)
- The address operand is at the bottom of the stack, so the memarg offset cannot be added to it. The offset is pushed as the last argument (an i32 constant) and added on the host side
- Comparing the value and registering in the wait queue are done inside the same lock as notify. The guest changes the value before calling notify, so no wakeup is missed

### Implemented wasi p1

`args_get` / `args_sizes_get` / `environ_get` / `environ_sizes_get` (empty) / `clock_time_get` / `fd_write` (stdout, stderr) / `proc_exit` / `sched_yield`. These were all that a Rust program using std threads required. A trap or `proc_exit` in any thread ends the whole process (as the wasi-threads spec says). When `_start` returns, the process ends even if other threads are still running.

## Measurements (Apple M5 Pro 18 cores, `scripts/run.sh`, guest stack 64KiB)

The guest is `guests/stress`. "Native" in the comparisons is the same program built natively for macOS (it uses OS threads 1:1).

### spawn N (start N threads, each takes a Mutex once, then join)

| N | 1 worker | 8 workers | Native |
| --- | --- | --- | --- |
| 1,000 | 21ms | 9ms | — |
| 10,000 | 170ms | 74ms | 366ms |

With 10,000 threads, max RSS is about 350MB. Not all threads are alive at the same time, so memory per thread is not measured yet.

### pingpong (100 pairs do 1,000 round trips over a channel with capacity 0. About 200,000 parks)

| Workers | 1 | 2 | 4 | 8 | Native |
| --- | --- | --- | --- | --- | --- |
| Elapsed time | 85ms | 117ms | 176ms | 332ms | 285ms |

The numbers of parks and notifies all matched (no missed wakeups). With 1 worker it is more than 3 times faster than native, but **it gets slower as workers are added**.

### cpu (64 threads each do 50 million iterations of pure computation)

| Workers | 1 | 2 | 4 | 8 | 16 |
| --- | --- | --- | --- | --- | --- |
| Elapsed time | 386ms | 192ms | 98ms | 51ms | 27ms |

It gets faster almost in proportion to the number of workers (14 times faster with 16). It cannot be compared with native (190ms). The wasm version runs 3.2G iterations on 1 core in 386ms. That is too fast for a chain of multiplications where each depends on the previous result, so LLVM probably transformed the loop.

## What to investigate next

1. **Why pingpong gets slower as workers are added**. Candidates are (a) contention on the Parker's single Mutex (b) the cost of waking an OS thread when an idle worker comes to steal a task woken by notify (tokio wakes an idle worker every time it pushes a task, if there is one) (c) cache movement across workers. Go has the same problem and mitigates it by putting the woken goroutine in the current P's `runnext` and limiting the number of spinning Ms
2. Memory per thread with all threads alive at the same time (host side: Store + Instance + fiber stack, guest side: stack + TLS). The default fiber stack size is `Config::async_stack_size`
3. The total of the guest stacks must fit within the shared memory limit (16,384 pages = 1GiB for this guest). At 64KiB, the limit is about 16,000 threads
