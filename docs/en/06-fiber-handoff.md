# Direct fiber handoff (a fork of wasmtime, 2026-11-30)

As of `05`, one park always caused two fiber switches (the parking thread's fiber → the worker's stack → the next thread's fiber). We forked wasmtime and its fiber crate so that the parking thread's fiber can jump directly to the next thread's fiber.

The patches are in `patches/`, and `scripts/vendor-wasmtime.sh` applies them (it copies the crates from the cargo cache into `vendor/` and applies the patches; `vendor/` is not tracked by git). The handoff is enabled only on aarch64 unix. On other architectures, a thread parks the normal way, as before.

## How it works

### The fiber crate (`patches/wasmtime-fiber-main-handoff.patch`)

The top of each fiber's stack has two slots. `[top - 8]` is a pointer to the resumer's result slot (the `Cell` of `RunResult`). `[top - 16]` is an exchange slot that holds "the SP of the side that is not running right now".

- `wasmtime_fiber_handoff(from_top, to_top)` (aarch64 assembly): takes "the resumer's SP" out of from's exchange slot and stores from's SP there instead. Then it takes to's SP out of to's exchange slot and stores "the resumer's SP" there instead, and jumps to to. In other words, to inherits from's return point
- `Suspend::handoff(to, val)`: also moves the pointer to the result slot over to to, writes the resume value for to into it, and then calls the function above. When this fiber is resumed again, it takes the resume value from its own result slot and returns
- `Fiber::resume_any` / `set_done` / `clear_resume_slot`: after a handoff, the fiber that returns to the resumer can be a different fiber. So the caller marks "finished" on the fiber that actually returned

### wasmtime (`patches/wasmtime-main-fiber-handoff.patch`)

Every time wasmtime resumes a fiber, it swaps the per-Store state (the TLS call records, the stack limit, the guard region, `current_suspend` / `current_future_cx`, and the executor).

- The values saved before a resume (`PriorFiberResumeState`) moved from a local variable of `resume_fiber` to `StoreFiber::prior`. This lets a handoff restore them on the fiber's own stack
- The thread-local `INSTALLED` holds which fiber of which Store is currently installed. When control returns to the worker, `resume_fiber` cleans up the fiber that `INSTALLED` points to (after a handoff, this can belong to a different Store). If that fiber has finished, it stores the result in `StoreFiber::completed`, and returns it the next time that Store's `FiberFuture` is polled
- The Store's `parked_fiber` points to a fiber that is parked and can be a handoff target (it is inside the `FiberFuture`, which is pinned, so it does not move)
- `BlockingContext::handoff`: saves its own state with exactly the same steps the resumer uses after a normal park, installs the target's state with the same steps as `resume_fiber`, and then jumps
- Public API: `HandoffTarget`, `Store::handoff_target`, and the unsafe `Caller::block_on_poll_handoff(poll, pick)`

### greent's executor (`src/executor.rs`)

- When a thread needs to park, `pick_handoff` picks the target. (1) A thread in this worker's `runnext` whose fiber is parked. (2) A thread in the same chain that was woken on this worker (in the order they were woken)
- A chain is limited to 61 handoffs per poll. Past that, the thread parks the normal way, to keep the worker's queue fair

## Safety rules

The call `run_task` → `FiberFuture::poll` → `resume_fiber` of the first polled thread (the owner of the chain) remains on the worker's stack. Every fiber in the chain finally returns to this call.

Because of this, **a thread that enters a chain stays held by this worker until the owner's poll returns**. Its state stays RUNNING or NOTIFIED, and it is not put on any queue. So no other worker polls that Future, and the same fiber is never touched from two places. When the owner's poll returns, the worker releases them. A thread that is parked and not woken goes to IDLE. A thread that was woken, or a thread that finished during the handoff, goes back on the queue (the latter receives the result in `completed` on the next poll).

## Results (Apple M5 Pro, load average 7-8, median of 9 runs within the same session)

| Workload | Workers | Before the improvements (after `04`) | Before the fork (end of `05`) | Now |
| --- | --- | --- | --- | --- |
| WAT pingpong (about 200,000 parks) | 1 | 69.7ms | 34.2ms | 17.8ms |
| | 4 | 17.8ms | 9.6ms | 4.8ms |
| | 16 | 6.6ms | 5.0ms | 2.7ms |
| std pingpong | 1 | 76.6ms | 42.8ms | 26.6ms |
| | 4 | 19.3ms | 12.5ms | 7.2ms |
| | 16 | 9.7ms | 6.8ms | 4.9ms |

Native (OS threads, 1:1) std pingpong takes 274-289ms. spawn and spawnloop are the same as before the fork (within the noise).

With 1 worker, the WAT version now does about 196,000 handoffs and about 3,700 executor polls (without handoff, it does about 200,000 polls). One park takes about 85ns.

### How woken threads in the chain are picked

At first, the chain was scanned from the start (up to 61 entries). Changing it to push threads woken on this worker onto a list and pop them from there gives 4.4 → 3.4ms with 8 workers and 3.4 → 2.4ms with 16 workers. With 1 worker it gets slightly slower, 17.0 → 17.7ms (each wake reads a thread-local, and on macOS a thread-local access is a function call).

## What remains

Breakdown of the 1-worker WAT version (`sample`): the handoff assembly is about 25% (one switch), the swap of wasmtime's per-Store state (TLS restore / push, the stack limit, and so on) is about 15%, Parker wait / notify is about 13%, and the host function call wrapper (`catch_unwind_and_record_trap`) is about 5%.

## What was checked

`scripts/check.sh 4`: all guest workloads (including `timeouts`, which mixes in waits with a timeout), with 1, 2, 4 and 16 workers, 4 times each, 112 runs in total. 0 failures.

## Cutting the rest (continued the same day)

Of the parts that remained after the handoff, we cut the ones we estimated could be cut.

| Change | Effect |
| --- | --- |
| Wait queue: a HashMap per bucket → a FIFO of (address, token) stored directly inside the bucket (`SmallVec`). A token is a `&'static` borrowed from a reuse pool (no reference count, never freed). A waker, once registered, is not taken out | WAT 1 worker 17.1 → 15.0ms, std 1 worker 26.2 → 23.2ms |
| During the change above, a version that put the bucket's queue on the heap was 18% slower with 16 workers. malloc placed the small per-bucket buffers two to a cache line, so different cores touching different buckets still contended. Storing the queue directly inside the bucket fixed it | |
| wasmtime: in a handoff, removing and re-pushing the TLS call records is done in one step (`AsyncWasmCallState::handoff`). The records of the currently installed fiber move from the thread-local to a slot on `resume_fiber`'s stack | WAT 1 worker about 4% |
| The executor's `CURRENT` changed from `RefCell<Option<Rc<…>>>` to a `Cell` holding a raw pointer | 2-5% |

We compared the start of this continuation (right after adding handoff) with the end, within the same session (median of 11 runs).

| Workload | Workers | Start | End |
| --- | --- | --- | --- |
| WAT pingpong | 1 | 17.1ms | 14.1ms |
| | 4 | 4.6ms | 3.8ms |
| | 16 | 2.3ms | 2.1ms |
| std pingpong | 1 | 26.6ms | 23.1ms |
| | 4 | 7.4ms | 6.5ms |
| | 16 | 4.7ms | 4.3ms |

One park went from about 85ns to about 70ns. spawn and spawnloop did not change.

What we did not cut:
- The handoff assembly (about 22%): minimal code that only saves and restores the registers the calling convention requires to be preserved
- The state swap inside `BlockingContext::handoff` (about 15%): an accumulation of small steps that rewrite values of two Stores. The more we cut, the more fragile it gets
- The host function call wrapper (about 5%): the frame wasmtime uses to catch panics and traps

## panic = abort, trimming wasmtime features, register saving

| What we tried | Result | Decision |
| --- | --- | --- |
| `panic = "abort"` (removes the `catch_unwind` that wraps host functions) | WAT 2 workers 127.4 → 120.3ms, 6 workers 45.0 → 42.0ms. 16 workers was the slowest in all 3 measurements (this may be load noise) | Not adopted |
| Remove wasmtime's default features (component-model and its async, GC, debug, profiling, cache, pooling, and so on) | WAT 1-6 workers are 0-6% faster. spawn does not change (the slowness of `call_async` in wasmtime#11209 did not affect greent's usage). Binary 18.4MB → 15.5MB | Adopted |
| Align `Task` to 128 bytes (the task state is CASed on every handoff) | 4-5% faster than base with 2-6 workers. We could not find a case where it got worse | Adopted |
| Make the switch inline assembly and save fewer registers | Dropped before implementing. The fiber's 4 paths (suspend, resume, first start, handoff) restore each other's stacks with the same "push 20 registers in a fixed order" layout, so the handoff alone cannot be changed. The time is spent not on the save instructions but on return-address mispredictions right after the switch | Not adopted |

With the std guest, none of these made a difference.

### A mistake in the measurement method

`scripts/bench.py` ran the conditions being compared in blocks (A 15 times, then B 15 times). This Mac often has about 8 cores' worth of load from other processes (virtual machines, antivirus scans, and so on), and that load changes over tens of seconds. So, especially for conditions that are strongly affected by load, such as 16 workers, we were measuring changes in load over time, not differences between conditions. We changed it to alternate the conditions one run at a time. Even after the fix, with 8 and 16 workers the median of the same condition varies between 25 and 38ms, and conditions that exceed the number of free cores cannot be compared on this Mac. We compare up to 6 workers only.
