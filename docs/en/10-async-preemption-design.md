# Preemption by signal (asynchronous preemption) (2026-12-03)

## Goal

Make the interruption check cost nothing in compute-heavy loops, the way Go's asynchronous preemption (Go 1.14 and later) does.

## What the check cost (measurements)

zstd compressing on one thread (the build without threads, wasm32-wasip1; `-12`; 143 MB of concatenated Wasmtime source; Apple M5 Pro; compilation included; median of 11 runs, interleaved). As a prototype, the generated check was replaced by "read a flag once from the store context that the pinned register points to, and interrupt if it is not 0".

| Interruption check | Time |
| --- | --- |
| Read a flag once (the rarely taken path calls `new_epoch`) | 245.6 ms |
| The same, with the rarely taken path trapping instead | 240.7 ms |
| No check (interruption does not work) | 221.2 ms |

- In another run, the current epoch check (read the engine's epoch and compare it with the deadline) and the read-a-flag check differed by about 2%.
- Removing the check at function entry changed nothing. The cost is the check at each loop header.
- Trapping instead of calling saves about 5 ms, because the rarely taken path no longer clobbers registers.
- The rest (about 20 ms, 9%) is the "load and branch" pair added to every loop iteration. zstd's loops are short, so it shows.
- As long as loops contain a check, this cost stays.

## How it works

With `Config::async_preemption` (the Wasmtime patch `patches/wasmtime-async-preemption.patch`), generated code has no epoch checks, neither at function entry nor at loop headers. Instead:

1. **Send**: greent's ticker thread, at the interval it used to advance the epoch (1 ms by default; `--tick-us` or `GREENT_TICK_US`), sends a signal (`SIGURG`, as Go does) with `pthread_kill` to the OS thread of each worker that is running a task (`Executor::preempt_running`).
   - Nothing is sent while no task is waiting. A yield would only resume the same thread, at the cost of two signals.
   - "Waiting tasks" include, besides queued tasks, the tasks in that worker's handoff chain (docs/06). A chain member that is woken does not reach a queue until the running thread yields. Without counting them, zstd -T8 took twice as long.
2. **Stop**: the signal handler (`src/preempt.rs`) checks whether the interrupted program counter is in a wasm function body. greent lists the address ranges at start-up from `Module::function_body_ranges`; the handler binary-searches them without taking a lock.
   - Outside a body (host code, trampolines, fiber switches) it does nothing. The next tick tries again.
   - Inside a body it copies the registers it was given below the interrupted stack pointer and rewrites the context so that the thread returns into the Rust function `preempted`, as if called with the copy's address (the stack pointer below the copy, return address 0).
3. **Yield**: `preempted` calls `wasmtime::preempt_running_wasm`, which runs the epoch deadline callback the same way the `new_epoch` builtin does. greent's callback suspends the fiber and lets other threads run.
4. **Return**: once resumed (possibly on another OS thread), `preempted` stores the copy's address in a thread-local and signals its own thread again. The handler writes every saved register back into the signal context and returns. The kernel restores all registers at once, so the wasm continues where it stopped.
   - On aarch64 there is no way to jump to an arbitrary address without clobbering a register (`br` needs one, and Cranelift uses x16 / x17 as scratch between instructions). That is why the return goes through a signal return.
   - The design planned trampolines in assembly; a handler that rewrites the context to call a Rust function was enough.
   - If the run was stopped (`RunHandle::stop`, docs/16), the callback returns an error. `preempt_running_wasm` records it as a trap, as if the wasm had faulted (an out-of-bounds access, say) where it stopped, and returns the address of the trap handler of the trampoline that entered the wasm. `preempted` writes it into the copy's pc, sp and fp (x0 and x1 / rax and rdx become 0, every other register keeps its interrupted value) and signals itself as before. Returning from the signal skips the wasm frames into the handler, and the call into wasm returns the error (`Stopped`).

The registers copied, per OS and architecture:

| | Copied |
| --- | --- |
| macOS (aarch64 / x86_64) | All of the structure `uc_mcontext` points to (general, floating point and SIMD, exception state) |
| Linux aarch64 | General registers (x0-x30), sp, pc, pstate, and the FP/SIMD record in `__reserved` (v0-v31, fpsr, fpcr) |
| Linux x86_64 | General registers (`gregs`) and the FXSAVE area (x87, MXCSR, xmm0-15) |

- On Linux aarch64 the whole `mcontext_t` is not copied, because an SVE record or an `extra_context` may point into the first signal's frame. The restoring signal arrives right after a system call (`tgkill`), which discards SVE state, so writing the FP/SIMD record is enough.
- On Linux x86_64 nothing wider than xmm is copied, because wasm uses only 128-bit registers. The kernel always reads the FXSAVE area on return.

It works with and without the shared instance (docs/09). The store is found through the thread-local that records the wasm activation (`CallThreadState`), not through the pinned register.

`GREENT_ASYNC_PREEMPTION=false` brings back the epoch checks. It is on by default on aarch64 and x86_64 Linux and macOS with the M:N executor (the default executor).

## Why it is safe

1. **Any instruction is a safe place to stop**: a signal can arrive at any instruction boundary. Saving every register, running something else without touching the original stack (only below the stack pointer), and restoring every register is invisible to the wasm.
   - Code generated by Cranelift does not use memory below the stack pointer (x86_64's red zone). Checked on aarch64 by disassembly (see "What was checked").
   - greent's modules use no GC, so nothing needs to know about references on the stack where the wasm stopped.
2. **Only inside function bodies**: no stop happens in trampolines or host code, so the innermost wasm activation belongs to that store, and the thread-local finds the store.
3. **The handler does almost nothing**: a binary search of address ranges, the register copy and the context rewrite. No allocation and no lock. The heavy part (suspending the fiber) runs in `preempted` after the handler has returned, in a normal context.
4. **Two signals at once end the same way**: if a tick arrives after `preempted` has prepared the restore but before its own signal, the tick restores the copy (both signals do the same). Inside the handler the signal is blocked; it is delivered once the thread is in `preempted` (outside wasm) and is ignored.
5. **Stack headroom**: wasm may use up to `max_wasm_stack` (512 KiB) of the 2 MiB fiber stack. The register copy (816 bytes on macOS, 800 bytes on Linux aarch64) and the Rust frames of the yield fit in the rest.
6. **Resuming on another OS thread**: the second half of `preempted` (which reads and writes the thread-local) is a separate function that is never inlined, so a thread-local address computed before the suspension is not reused on another thread.
7. **Wasmtime's bookkeeping, and traps**: while suspended, Wasmtime sees "wasm calling the host". If the callback returns an error or panics, it becomes a trap the way Wasmtime's signal handler handles a fault in wasm (greent's callback returns an error only when the run was stopped).
   - The trap is recorded in the `CallThreadState` (`record_preemption_trap`, like `set_jit_trap` for a fault). Execution resumes at the trap handler of the trampoline that entered the wasm (`last_wasm_entry_*` in the `VMStoreContext`), with the same address and registers as for a fault. Wasm frames need no cleanup, so skipping them is fine, and the trampoline restores the callee-saved registers from its own frame.
   - Every other register keeps its interrupted value, so the pinned register (x21 / r15, `pinned_store_context`) holds its value in the wasm: that store's `VMStoreContext`. Again as for a fault.
   - The backtrace starts at the interrupted pc and fp. In a prologue or an epilogue fp still (or already) points at the caller's frame, but the frame chain is intact: the walk only misses the caller, and is safe.
   - The Rust frames skipped are only `preempted` and `resume`, which own nothing to drop. `preempt_running_wasm` records the trap and returns.
   - The trap is recorded after the fiber has resumed (perhaps on another OS thread). Wasmtime puts the thread-local chain of `CallThreadState`s back when it resumes a fiber, so the record goes to that store's innermost activation.
8. **Not under TSan**: TSan calls signal handlers later, at its own synchronisation points, when the stack below the stopped stack pointer is in use again; the copy would overwrite it. `scripts/tsan.sh` runs with `GREENT_ASYNC_PREEMPTION=false`.

## Out of scope

- Architectures other than aarch64 / x86_64, Windows, and the tokio executor keep the epoch checks.
- Wasmtime's wast tests have nothing that sends interrupts (greent's executor sends the signals). wast can run code compiled without the checks, but stopping and resuming are checked by greent's battery.

## What was checked

- **Every register comes back**: `guests/wat/preempt-registers.wat` keeps updating 24 i64 and 24 v128 locals (more than either register file holds, so Cranelift keeps as many as it can in registers). 9 threads on 3 workers are stopped about 2,600 times, and every value is then compared with its closed form.
  - A deliberately forgotten register makes it fail: x20 and v9 on macOS, x20 and v0-v31 (the FP/SIMD record) on Linux aarch64.
  - It is part of `scripts/check.sh`, which also requires a nonzero preemption count in every mode.
- **Nothing below the stack pointer**: zstd, cbench and the wat above, disassembled on aarch64 (about 210,000 instructions): no load or store at a negative offset from sp (apart from `stp ..., [sp, #-16]!`, which lowers sp first). x86_64 not checked yet.
- **Battery** (`scripts/check.sh`, 71 runs): no failure on macOS by default (signals), with epoch checks, with a 100 µs tick, without handoff, and with an instance per thread; none on Linux aarch64 (Docker) by default. CI runs the default, epoch checks, and the 100 µs tick.
- **Preemption works**: stress `starve` (can other threads make progress while one computes forever?) progresses on one worker (macOS and Linux aarch64).

## Results

Apple M5 Pro (18 cores), medians of interleaved runs.

zstd (143 MB of concatenated Wasmtime source, `-12`, 7 runs):

| threads | native | greent (epoch checks) | greent (signals) |
| --- | --- | --- | --- |
| 1 (`-T1`) | 490 ms | 745 ms | 653 ms |
| 4 (`-T4`) | 195 ms | 322 ms | 279 ms |
| 8 (`-T8`) | 154 ms | 240 ms | 229 ms |

Other workloads (11 runs):

| workload | epoch checks | signals |
| --- | --- | --- |
| zstd on one thread (the build without threads, wasm32-wasip1) | 225.3 ms | 196.3 ms |
| mandel, 8 threads | 199.8 ms | 199.5 ms |
| mandel, 1 thread | 392.8 ms | 393.6 ms |
| mandel, 32 threads on 4 workers | 395.3 ms | 403.8 ms |
| pingpong (8 workers) | 5.1 ms | 4.9 ms |
| spawn 10000 | 28.1 ms | 28.6 ms |

- zstd, with its short loops, is 5-13% faster. mandel never showed the cost of the check (docs/07).
- With more threads than workers that keep yielding to each other (mandel 32 on 4 workers) it is 2% slower: one yield takes two signals (stop and return), more than a yield at an epoch check.
- Before nothing was sent while no task waited, mandel 8 was 5% slower (210 ms): 8 threads each had a worker, and every 1 ms yield resumed the same thread.
