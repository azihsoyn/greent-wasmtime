# Less memory per waiting thread (2026-12-03)

Stage 3 of docs/09: shrink what is left per waiting thread with the shared instance.

## How it was measured

- **Heap**: a temporary allocator (not committed) counted live allocations by size; the difference between 1,000 and 5,000 threads in `bench idle`, divided by 4,000 (macOS). For the sizes of interest, backtraces taken during allocation showed where they come from.
- **Process memory**: as in docs/08, the sum of Rss in `/proc/PID/smaps` on Linux (Docker `rust:1.98`, 4 KB pages), comparing `bench idle` with 1,000 and 5,000 threads (64 KB guest stacks, 1.5 seconds after `ready`).
  - **A flaw in the method**: with an empty compilation cache, only the first run (1,000 threads) compiles, and the memory compilation used (Cranelift's heap) stays in that run. The difference comes out smaller, and the cost per thread looks 3-4 KB lower. In the same session, both `main` and this branch read about 3.9 KB lower that way. The values below were measured three times with a warm cache (all three within ±0.05 KB). The earlier values in docs/09 and the README (5.3 KB with the shared instance, and so on) were probably affected.

## Breakdown before

Heap allocations, 5.3 KB per thread:

| What | bytes |
| --- | --- |
| The saved part of the host stack while parked (`stack_cache::compact`) | 2224 |
| The Store | 1184 |
| The spawned thread's future | 416 |
| greent's task (`Arc<Task>`) | 384 |
| The module registry (240 inside the Store, about 450 on the heap) | about 700 |
| The Store's default caller instance | 240 |
| The stack cache's map, `Waiter` and others | about 400 |

## Changes

### 1. Saved stacks as differences from a template (`src/stack_delta.rs`)

Threads waiting at the same place have nearly the same stack. Comparing the 278 saved words of 64 threads waiting on a condition variable:

- Compared as they are, 102 words differ from the first stack.
- With pointers into a thread's own stack taken relative to its top, 50-53 words differ.
- Nearly all of them differ by one of a few per-thread offsets: the store's address (0x500 apart from thread to thread), the guest stack (0x10090), the task (0x80 and others), the thread id (1).

So a saved stack is kept as differences from a template of the same length (the first stack saved).

- The prediction for word `i` is the template's word, moved by the distance between the two stacks' tops if it points into the template's stack.
- Only words that differ from the prediction are written: the number of words skipped and the difference, as LEB128. One of the last 16 differences is written as its index (the same differences repeat; from the second time on, one byte).
- A template lives as long as a saved stack uses it (remembered as `Weak`, held as `Arc`); at most 32. If no template gives a quarter of the stack or less, the stack becomes a new template. If there are 32 templates and none gives less than the stack itself, the stack is kept whole.
- Restoring writes every word back from the prediction and the differences. A wrong prediction still gives the exact words; it only takes more space.

A saved stack went from 2224 bytes to about 150.

### 2. A shared module registry (`patches/wasmtime-share-module-registry.patch`)

With the shared instance every thread's store registered just one module, the same one as the main store.

- A store holds its registry as `Arc<ModuleRegistry>`. `Instance::thread_template` puts the main store's registry in the `ThreadTemplate`, and `Store::adopt_shared_module` shares it if the store is empty.
- Before a store writes a shared registry, it builds its own by registering the same modules again (module ids come from the compiled module, so they stay the same). Only registries holding nothing but modules are shared: a component's code would not come back by registering modules.
- Not with guest debugging (`adopt_shared_module` returns an error).
- A backtrace from a trap on a spawned thread still finds the function names in the shared registry.

The Store got 240 bytes smaller, and the registry's heap (about 450 bytes) is gone.

## Results

Heap allocations (macOS): 5,347 bytes per thread → 2,385 bytes.

Process memory (Linux, per waiting thread, 64 KB guest stacks):

| | native | main | this branch |
| --- | --- | --- | --- |
| shared instance (default) | 8.29 KB | 9.85 KB | 6.89 KB |
| instance per thread | | 12.65 KB | 10.70 KB |

- Of this branch's 6.89 KB, the guest's linear memory is about 4.3 KB and the host side about 2.6 KB (the heap, and the 64 MB arenas glibc's malloc creates for each worker thread). The 5.22 KB first given for the guest included about 0.9 KB of those arenas (every anonymous mapping of 64 MB or more was counted as the guest's).
- 1.4 KB less than native, where each thread is an OS thread with its own stack.

Speed (macOS, medians of 11-21 runs) is unchanged:

| | main | this branch |
| --- | --- | --- |
| spawn 10000 | 30.43 ms | 30.28 ms |
| pingpong (8 workers) | 5.09 ms | 4.92 ms |
| sleepers 2000 × 5 (stacks compacted every 1 ms) | 31.06 ms | 30.84 ms |
| timeouts 50 × 200 | 25.38 ms | 25.26 ms |

## What was checked

- `cargo test`, including three tests of encoding and decoding: predictions that hold, random words and edge values, sharing and dropping templates.
- `scripts/check.sh` (71 runs) on macOS by default, with epoch checks, without handoff, with an instance per thread, and with stacks compacted every 1 ms (`GREENT_COMPACT_MS=1`).
- A planted bug that moves a repeated difference by 8 on restore makes `sleepers` and `deepstack` fail. A planted bug that forgets the topmost word of the stack went unnoticed (that word is not used).

## What is left

The 2,385 heap bytes:

| What | bytes |
| --- | --- |
| The Store | 944 |
| The spawned thread's future (including 296 of nested `call_async` futures in Wasmtime) | 416 |
| greent's task (`Arc<Task>`, aligned to 128 bytes) | 384 |
| The Store's default caller instance | 240 |
| The saved stack's differences | about 150 |
| `Waiter` (aligned to 128 bytes), the stack cache's map and others | about 250 |

- The Store is many fields of tens of bytes: `VMStoreContext` 240, `async_state` 88, `func_refs` 72 and others.
- Aligning the task and the `Waiter` to 64 bytes would save some, but Apple Silicon's cache lines are 128 bytes, so fields other cores write would share a line with the next task.
- The guest's linear memory, about 4.3 KB, cannot get smaller.
  - `/proc/PID/pagemap` shows 1.044 resident pages per thread in the threads' area (blocks 64 KB apart). A waiting thread uses 48 bytes of its guest stack (from `sp` to the top), and above it are 144 bytes of TLS, `struct pthread` and others.
  - Every page below `sp` has been released; none is left behind.
  - The remaining page is in shared memory and holds values other threads write (such as a condition variable's wait queue entries), so it cannot be moved.
  - As with native threads, this floor follows the stack size the guest program chooses (as in docs/08, 8 KB stacks pack tighter).
