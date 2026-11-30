# Status of Wasmtime features (2026-11-30, wasmtime 51.0.0)

Checked against the crate source (`~/.cargo/registry/src/*/wasmtime-51.0.0`) and by running `examples/probe_preempt.rs`.

## Features

| Feature | Status | Source |
| --- | --- | --- |
| async (fibers) | Always enabled. `Config::async_support` is deprecated and has no effect. Use it through `TypedFunc::call_async` / `Linker::instantiate_async` / `func_wrap_async` | `src/config.rs:429`, `src/runtime/func/typed.rs:137` |
| epoch interruption | `Config::epoch_interruption(true)` plus returning `UpdateDeadline::Yield(n)` from `Store::epoch_deadline_callback`. `YieldCustom(n, future)` replaces the way it yields. `Store::epoch_deadline_async_yield_and_update` also exists (it is in `store/async_.rs`. At first I searched only `store.rs` and wrongly wrote "there is no implementation") | `src/runtime/store.rs:389`, `:1192`, `src/runtime/store/async_.rs:141` |
| threads (atomic instructions, shared attribute) | Enabled by default (tier 2). Not available on Pulley | `src/config.rs:1040`, `:2516` |
| SharedMemory | Cannot be created unless `Config::shared_memory(true)` is set explicitly (default false). `SharedMemory` is `Clone`, and `Linker::define` lets several Stores import it | `src/config.rs:3490`, `src/runtime/memory.rs:1149` |
| Wasm stack switching proposal | Only on x86_64 Linux / macOS. Not available on aarch64 | `src/config.rs:2526` |
| Error type | `call_async` and similar functions return their own `wasmtime::Error`, not anyhow. In anyhow functions, convert with `?` | `wasmtime-internal-core-51.0.0/src/error/error.rs:425` |

## What I confirmed by running it (probe_preempt)

Setup: tokio multi-thread with 2 workers, 8 guests (1 guest = 1 Store = 1 tokio task), epoch advanced every 1ms, run for 500ms. The guests do not call host functions. Each one keeps atomically incrementing its own slot in the shared memory.

- A `Store` that imports shared memory can be passed to `tokio::spawn` (it satisfies `Send`)
- 8 Stores / Instances can be created from one Module and share the same SharedMemory. Atomic writes from the host (the stop flag) are also visible to the guests
- Even in an infinite loop that never calls a host function, epoch `Yield` lets all 8 make progress (that is, preemption works)
- **Guests did not move between workers** (each guest saw only one OS thread). The split stayed uneven, 6 on worker A and 2 on worker B, until the end. The 2 on B progressed about 3 times as much as the 6 on A

```
guest 0..4: iterations≈7.6M  yields≈73
guest 5,6 : iterations≈22M   yields≈213
guest 7   : iterations≈6.3M  yields=61
```

## Putting tasks back on the global queue removes the imbalance (probe_balance)

`UpdateDeadline::Yield` returns to the same worker. tokio does not do work stealing unless a worker is idle, so when all workers are busy, the imbalance stays fixed. Go balances this by putting a preempted goroutine on the global run queue (`gopreempt_m` → `goschedImpl` → `globrunqput` in `runtime/proc.go`).

To do the same in tokio, pass `YieldCustom` a Future that "on the first poll, sends the waker to a dedicated thread (not a worker) and returns Pending". tokio puts a task that is woken from outside a worker on the inject queue (the global queue).

Setup is the same as probe_preempt (2 workers, 8 guests, 500ms), 5 runs each.

| Method | Imbalance (max/min) | Times a guest moved between workers | Total throughput |
| --- | --- | --- | --- |
| local (`Yield`) | 1.80–3.58 | 0 | 89.3–89.5M |
| global (`YieldCustom` + wake from a dedicated thread) | 1.12–1.30 | 233–272 | 89.2–91.1M |

With a switch every 1ms, the cost of going through the dedicated thread does not show in throughput. The cost with finer-grained switching is not measured yet.

## `memory.atomic.wait` stops the whole worker (probe_atomic_wait)

1 worker, 2 guests. While guest 1 did a 300ms `memory.atomic.wait32`, guest 0 on the same worker stopped completely for about 250ms (guest 0 progress: baseline 150.6M → 60.0M). The wait cannot be interrupted by epoch either.

The wasi-libc pthread mutex (used by the thread-safe malloc) uses `atomic.wait`, so as is, it stops the worker. Guest locks need to call a host function (park / yield) instead of wait.

## Remaining issues

- No wasm32 target or wasm-tools on this machine. Before moving on to C / Rust guests, something like `rustup target add wasm32-wasip1-threads` is needed
- Measure the cost of waking through the dedicated thread with shorter switch intervals
