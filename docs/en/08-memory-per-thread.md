# Memory per blocked thread (2026-12-02)

We added `idle` to the C benchmark (`guests/cbench/bench.c`). It starts N threads and leaves all of them waiting on one condition variable.

```
bench idle N HOLD_MS [STACK_KB]
```

Once every thread waits, it prints `ready` and holds for `HOLD_MS`; we measure the process's memory in that time. We measured native, wasmtime 46.0.1 (one wasm thread = one OS thread) and greent the same way.

- Measured 1.5 seconds after `ready`, after greent has compacted the fiber stacks of the waiting threads (those parked for 100-200 ms)
- The difference between N = 1,000 and N = 5,000, divided by 4,000, is the cost per thread; this cancels the fixed cost of the process
- macOS: phys_footprint from `footprint`; Linux (Docker `rust:1.98`, 4 KB pages): the sum of Rss in `/proc/PID/smaps`
- `STACK_KB` is the stack size passed to `pthread_attr_setstacksize` (default 64 KB)

## Results

| Guest stack | | Native | wasmtime 46 | greent |
| --- | --- | --- | --- | --- |
| 64 KB | Linux | 8.3 KB | 52.0 KB | 16.5 KB |
| 64 KB | macOS | 15.9 KB | 91.9 KB | 37.4 KB |
| 8 KB | Linux | 8.3 KB | 40.3 KB | 8.2 KB |
| 8 KB | macOS | 15.9 KB | 71.9 KB | 17.4 KB |

- greent uses 20-40% of what wasmtime 46 uses under the same conditions. wasmtime 46 has an OS thread with its stack, a Store and an Instance per thread
- Native does not change with the stack size: each stack is a separate mapping, and only the pages touched (about one) use memory
- In wasm, the stacks are packed into the guest's linear memory by `malloc`, so their size changes how many pages are used. wasmtime 46 goes down in the same way

greent on macOS by guest stack size (per thread):

| 8 KB | 16 KB | 32 KB | 64 KB | 128 KB |
| --- | --- | --- | --- | --- |
| 17.4 KB | 25.3 KB | 29.4 KB | 37.1 KB | 37.4 KB |

## Breakdown (64 KB guest stacks)

| | Linux | macOS |
| --- | --- | --- |
| Guest linear memory | 7.9 KB (2 pages) | 28.5 KB (about two 16 KB pages) |
| greent itself | about 5 KB | about 10 KB |

In macOS's vmmap, the guest's linear memory shows up as 64 KB regions. They are not fiber stacks; they are the guest's pthread stacks.

greent's own part (macOS, `heap` and `malloc_history`, divided by 2,000 threads):

| Allocated by | Per thread |
| --- | --- |
| Compacted fiber stack contents (`stack_cache::compact`) | 2.5 KB |
| The thread's Instance (`Instance::new`, including the VMContext) | 1.8 KB |
| Store (`Store::try_new`) | 1.3 KB |
| The Store's module registry (`ModuleRegistry`) | about 0.7 KB |
| The Instance for importing the shared memory (`SharedMemory::vmimport`) | about 0.7 KB |
| Task (128-byte aligned), its future, and the Waiter | about 1.2 KB |

## What the two guest pages are

Each thread uses two pages of the guest's linear memory. We listed which pages are resident with `/proc/PID/pagemap` and read them with `/proc/PID/mem`.

1. **The top page of the thread's block.** wasi-libc's `pthread_create` allocates "stack + TLS + thread-specific data (512 bytes)" with one `malloc`, puts the thread-specific data (zero-filled) and the TLS (which holds `struct pthread`) at the top, and the stack below them. The top of the stack is on this page too
2. **A page with one word written 52 bytes before a 64 KB boundary** (`0x1ffcc`, `0x2ffcc`, ...). There is one per 64 KB, unrelated to where the thread blocks are

The second comes from wasi-libc's `malloc` (dlmalloc). Each thread start allocates about 64 KB, so each one grows the linear memory by one wasm page (64 KB). dlmalloc writes a marker for the end of the free top chunk (the top foot, `TOP_FOOT_SIZE` = 52 bytes) at the end of the grown region. That spot later becomes the bottom of some thread's stack, which never grows that far, so the stale value stays. The OS page still counts in full.

What we checked:

- How deep the guest stack goes before the wait: we filled the stack with 0xAA and counted. 609 bytes from the top, and waiting on the condition variable goes no deeper. The second page is not stack depth
- Running the same wasm on wasmtime 46 gives exactly the same resident pages as greent. The guest writes them, not greent (the host)

## Can greent make it smaller?

**The second guest page**: it lies below the stack pointer of a waiting thread, so returning it to the OS (it reads back as zeros) does not affect a correct program. To do it safely, greent must know the thread's stack range:

- The top can be read from the `start_args` that wasi-libc passes to `thread-spawn` (the stack top and the TLS location)
- The bottom is only in `struct pthread` inside the TLS (`stack` and `stack_size`), which depends on wasi-libc's struct layout. Checking that `self` points to itself and that `stack` equals the top from `start_args` guards against misreading it

That would save 4 KB per waiting thread on Linux and 16 KB on macOS. A thread that went deep into its stack before waiting would also give those pages back (close to how Go shrinks goroutine stacks). Treating memory below the stack pointer as dead is a C and Rust convention, not something the wasm spec guarantees, so only threads confirmed to be wasi-libc pthreads would be touched.

If wasi-libc did not write that marker, or grew the linear memory in steps larger than 64 KB, the page would go away on every runtime.

**greent's own part**: patching wasmtime to share the module registry and the shared-memory Instance across Stores would save a little over 1 KB. The compacted fiber stack (2.5 KB) shrinks only if the call chain at a wait gets shallower.

**Guest stack size**: with small guest stacks (8 KB), greent matches native on Linux. The guest decides the size (`pthread_attr_setstacksize`, or `std::thread::Builder::stack_size` in Rust), not greent. wasm linear memory has no guard pages, so a stack that is too small silently overwrites other data when it overflows.

## Implemented: returning the pages below a waiting thread's stack pointer (later the same day)

We implemented the idea above (`src/guest_stack.rs`; `GREENT_GUEST_STACK_RELEASE=false` turns it off).

- When a thread is created, greent reads the stack top and the TLS location from the `start_args` passed to `thread-spawn`, and looks for `struct pthread` in the TLS block. It does not rely on fixed offsets: `self` must point to itself, `stack` must equal the top, and `map_base`, `map_size` and `stack_size` must describe a block that contains the stack. A thread that fails any check is left alone
- The rewriter exports `__stack_pointer` as `__greent_stack_pointer` (the index from the name section, or global 0 when it is a defined mutable i32, as wasm-ld lays it out). A patch to wasmtime (`patches/wasmtime-global-ptr.patch`) adds `Global::as_ptr`, and greent records where the value lives in the task once, when the thread starts
- Nothing happens at each wait. When the compactor compacts a fiber stack (a thread that has waited 100-200 ms), it reads the stack pointer directly from that location and returns the whole pages in [low end, stack pointer) to the OS. The task's move from waiting (IDLE) to compacting (COMPACTING) makes the thread's last write visible. The first version read it with `Global::get` at every wait, which slowed pingpong by 3-4%, hence this design

| Guest stack | | Before | After |
| --- | --- | --- | --- |
| 64 KB | Linux | 16.5 KB | 12.8 KB |
| 64 KB | macOS | 37.4 KB | 25.3 KB |
| 8 KB | Linux | 8.2 KB | 8.4 KB (unchanged) |
| 8 KB | macOS | 17.4 KB | 17.4 KB (unchanged) |

An 8 KB stack has no whole page to return. Wait-heavy workloads (pingpong, spawn) run at the same speed (medians of 15 interleaved runs each).

What we checked:

- `stress deepstack` (in `scripts/check.sh` with `GREENT_COMPACT_MS=1`): threads wait with arrays in guest memory, both in a shallow frame after a deep call has returned and at the bottom of a deep call; after resuming, every frame's array and the thread-local values are checked. The check fails if no bytes were returned
- Planted bugs: returning pages up to the stack top fails the checks; shifting the returned range 64 KB down after validation wipes the neighbouring block and the guest traps; misreading the low end below `map_base` is rejected by validation, so nothing is returned

## Memory of programs that cannot spawn threads (2026-12-25)

The sections above make each of many threads small. For a program that cannot spawn threads, getting its memory quickly matters more.

In Sightglass's rust-protobuf, about half of the timed interval was the kernel providing 4 KB pages one by one. So when a module does not import `thread-spawn`, the greent CLI does the following (Linux only; `GREENT_DENSE_MEMORIES=false` turns it off).

- It asks the kernel for 2 MB huge pages for the linear memory and the GC heap (`madvise(MADV_HUGEPAGE)`).
- When the linear memory grows, it gets the first pages of the new part, up to 1 MB, at once (`MADV_POPULATE_WRITE`).

The limit is 1 MB because without one splay used 82 MB more and was no faster.

Nothing changes for programs that can spawn threads, `serve`, components and embedders (sections below extend it to programs that can spawn threads, until they do, and to components that make none). Threads each use a little memory in places far apart, so huge pages could cost memory for every thread.

Change in time on GitHub Actions runners (4 Intel, 6 AMD, 7 Neoverse N2, 3 V3):

| Program | Intel | AMD | N2 | V3 |
| --- | --- | --- | --- | --- |
| splay | −29.5% | −38.3% | −41.2% | −36.4% |
| rust-protobuf | −27.1% | −24.8% | −23.1% | −19.9% |
| rust-json | −17.8% | −10.0% | −8.7% | −6.9% |
| hoot-earley-boyer | −5.5% | −8.1% | −3.9% | −3.7% |
| Mean of 29 | −3.6% | −3.5% | −2.8% | −2.4% |

dotnet-raytracer takes 0.4% longer on N2. Memory grows by up to about 2 MB.

### Memories that grow a little at a time (later the same day)

Most languages' allocators grow memory by 64 KB. The kernel cannot use a huge page for a range that becomes accessible piece by piece, so with the change above it still provided 4 KB pages one by one.

So when a memory of 1 MB or more grows by less than 2 MB, everything up to the next 2 MB boundary is made accessible, the kernel provides its pages at once, and the part the memory has not grown over is made inaccessible again right away (`patches/wasmtime-dense-growth.patch`). The pages stay, so the kernel has none to provide until the memory reaches the boundary. Accesses past the end of the memory trap as before (`tests/dense_memory.rs`).

Until that part is inaccessible again, accesses to it do not trap, so this is only for memories in which one thread runs guest code.

Change in time from the change above (1 Intel, 9 AMD, 9 N2, 1 V3 runners):

| Program | Intel | AMD | N2 | V3 |
| --- | --- | --- | --- | --- |
| rust-protobuf | −16.4% | −24.1% | −20.7% | −18.0% |
| rust-json | −13.1% | −23.6% | −16.9% | −11.9% |
| rust-wasmprinter | −3.7% | −9.0% | −5.6% | −4.5% |
| intgemm-simd | −3.7% | −8.3% | −3.8% | −2.3% |
| Mean of 29 | −1.3% | −2.2% | −1.6% | −1.2% |

Memory grows by up to about 3 MB. Getting pages ahead from the first growth on cost small programs about 4 MB and made dotnet-raytracer 1.4% slower on Intel, hence the 1 MB.

### Programs that can spawn threads (later the same day)

Until it spawns its first thread, a program that can spawn threads also has only one that uses its memory. So the greent CLI does both of the above for modules that import `thread-spawn` too, and stops at the first `thread-spawn`, before the new thread runs (`SharedMemory::end_dense_use`, `patches/wasmtime-dense-end.patch`). Stopping asks the kernel for no more huge pages; the ones that are there stay. For the GC heap, this is still only for modules that cannot spawn threads.

Time from start to exit of programs built for `wasm32-wasip1-threads` (8 x86_64 and 8 N2 runners):

| Program | x86_64 | N2 |
| --- | --- | --- |
| Push 8 million numbers onto a `Vec` | −36 to −61% | −57% |
| Build and sum a tree of a million boxes | −6 to −13% | −19% |
| Fill a `BTreeMap` with 400,000 strings | −4 to −7% | −14% |
| Build the tree, then read it in 8 threads | −5 to −13% | −15% |
| Build trees in 4 threads | about the same | about the same |

The peak memory of `stress sleepers 10000` (10,000 waiting threads), the mean of 60 runs each, did not change: −1.0 ± 1.4 MB on 8 N2 runners and −0.1 ± 0.9 MB on 8 x86_64 runners, of about 190 MB. `stress spawn 10000` takes about 1 MB more.

### Components (December 26)

The greent CLI does both of the above for components that make no threads too (`src/component.rs`). Components with a built-in that makes threads, parallel or cooperative (`thread.spawn-ref`, `thread.spawn-indirect`, `thread.new-indirect`), are left out, and nothing changes for `serve` and embedders.

Time from start to exit of programs built for `wasm32-wasip2` (8 x86_64, 6 N2 and 2 V3 runners):

| Program | Intel | AMD | N2 | V3 |
| --- | --- | --- | --- | --- |
| Push 8 million numbers onto a `Vec` | −23% | −37% | −35% | −32% |
| Build and sum a tree of a million boxes | −8% | −14 to −15% | −12% | −9% |
| Fill a `BTreeMap` with 400,000 strings | −4% | −8 to −10% | −11% | −6% |
| Do nothing | the same | the same | the same | the same |

The peak memory grows by up to about 4 MB.
