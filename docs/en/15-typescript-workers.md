# Running TypeScript in parallel with Workers (2026-12-05)

## Goal

Run TypeScript on several cores at once. The guest is QuickJS (quickjs-ng v0.18.0), with each Worker as one greent green thread. This note covers four things:
- making Workers work in wasm
- running TypeScript directly
- reducing the memory per Worker
- matching the standard Web Worker API

The code is in `guests/quickjs` (`build.sh` and five patches) and `src/ts.rs`.

## Workers in wasm (`worker-wasi.patch`)

QuickJS assumed that WASI has no threads and left out threads, Workers and Atomics. They are now on when it is built with `-pthread` (`_REENTRANT`). Three more places changed:

- Messages to a Worker woke the receiver with `pipe()` and `poll()`. WASI preview 1 has no `pipe()`, so each receiving thread has a condition variable, and every pipe it reads from signals it.
- The thread start function was cast to `void *(*)(void *)` and called. wasm checks the type of indirect calls, so it trapped. A trampoline sits in between now.
- A Worker's C stack was 2 MiB of linear memory, which ran a 1 GiB memory out at about 450 Workers. It is 256 KiB now, and the JS stack limit is half of that.

## TypeScript directly (`typescript.patch`, `src/ts.rs`)

greent has a host import, `greent.strip_types`, that replaces TypeScript's types with whitespace. It uses `swc_ts_fast_strip` in strip-only mode, as Node.js does.

- Types become whitespace of the same length, so lines and columns in errors are those of the `.ts` file.
- Syntax that needs code generated, such as `enum` or a `namespace` with values, is an error (as in Node.js).
- Results are cached by file name and source. A thousand Workers loading the same file strip it once.
- The host strips, so the JS runtime of each Worker does not load a stripper.
- In exchange, greent's binary grows from 15.3 MB to 22.5 MB (swc).

## Memory per Worker

The memory per Worker is the RSS with 1,000 idle Workers, divided out (Apple M5 Pro, compiled code cached). The first run after a build shows about 90 MB more, because the compiler's memory stays in the process.

| | per Worker |
| --- | --- |
| first (`worker-wasi.patch` only) | about 194 KB |
| smaller first page in the small-block pool (`small-arenas.patch`) | about 141 KB |
| intrinsics created when used (`lazy-intrinsics.patch`) | about 114 KB |
| Web Worker API (`web-worker.patch`) | about 118 KB |
| for reference: native qjs (OS threads) | about 250 KB |

Almost all of it is in linear memory. greent's fiber stacks are given back while threads wait.

### The small-block pool

QuickJS keeps a pool on top of malloc with 31 size classes, and takes a 4 KB page for each class it uses. A fresh runtime uses most classes, so it held 42 pages of 4 KB (166 KB) for 92 KB of blocks.

Now the first page of each class is 512 bytes, doubling up to 4 KB as the class is used.

| first page | per Worker | start 1,000 Workers |
| --- | --- | --- |
| 4 KB (as before) | 194 KB | 80-86 ms |
| 256 B | 141 KB | 110-115 ms |
| 512 B (taken) | 143 KB | 88-90 ms |
| 1 KB | 156 KB | 95 ms |
| no pool | 125 KB | about 710 ms |

Smaller pages make starting Workers slower. wasi-libc's malloc has one lock for all threads, and smaller pages mean more calls to malloc. With one greent worker, every variant takes about 120 ms. Without the pool, Octane's typescript was also 9% slower.

### Intrinsics created when used

The intrinsics were added one at a time, and the growth was measured in wasm:

| part | added |
| --- | --- |
| runtime (about 230 built-in atoms and their tables) | 20.5 KB |
| context (no intrinsics) | 5.2 KB |
| basic intrinsics (Object, Function, Array, String, Error and others) | 19.8 KB |
| TypedArray, ArrayBuffer | 11.7 KB |
| Date / Map, Set / Promise / atob, btoa / RegExp | 3-4 KB each |
| qjs:std, qjs:os | 5.9 KB |

Date, RegExp, Map/Set, the typed arrays (with ArrayBuffer, DataView and Atomics) and WeakRef are deferred. Two things create one:
- the first read of one of its global names
- QuickJS needing one of its classes itself (a regexp literal, `"abc".match("b")`, receiving a message that holds a typed array)

How it works:
- Until then, the global names are in place with the same attributes and order. They use QuickJS's AUTOINIT (a property created on its first read).
- To create a group, `ctx->global_obj` points at a holder object while `JS_AddIntrinsicX` runs.
- Promise is not deferred, because loading a module always uses it.
- atob/btoa and Atomics were already AUTOINIT properties.

Checked:
- `Reflect.ownKeys(globalThis)` gives the same 78 entries as before, with the same attributes and value types.
- QuickJS's own tests give the same output.
- Octane's typescript runs the same number of instructions (108.1-108.2 G).

### Atoms are not shared

The atoms (the table of built-in names, about 31 KB) are the same in every Worker, but they are not shared:
- An atom's string is used directly as a JS string value. For example, the `"number"` that `typeof x` returns is the atom itself.
- Every use changes its reference count. If atoms were shared, several threads would change the count at once without atomic instructions. The count would drift, and a string in use could be freed when it reached 0.
- Built-in symbols can be WeakMap keys, which also writes to the atom.
- Making the count atomic, or checking whether a value is shared, would add work to every copy of a value.

## Scaling

Four Octane benchmarks ran with the same number of runs per Worker. The table shows the time with 6 Workers relative to 1 Worker (1.00 is ideal), on an Apple M5 Pro (6 performance cores) under load.

| benchmark | greent (Cranelift) | greent (LLVM) | native |
| --- | --- | --- | --- |
| richards (allocates little) | 1.07 | 1.15 | 1.08 |
| deltablue | 1.08 | 1.09 | 1.11 |
| raytrace | 1.12 | 1.13 | 1.11 |
| splay (allocates and collects a lot) | 1.52 | 1.60 | 1.50 |

greent scales about like native. Up to 6 Workers, neither malloc's lock nor greent holds it back. splay stops scaling natively too, which points at the machine.

Per thread, LLVM is 3-21% slower than native. The biggest gap is raytrace (+21%). Of the Math functions, only sin shows a large gap (+35%); the others are within 0-13%. raytrace hardly calls sin, so its gap is the interpreter as a whole (as in docs/13).

## The Web Worker API (`web-worker.patch`)

The standard Web Worker API is now on top of `os.Worker`, in C. The same code runs in browsers, Deno and Bun.

```ts
// main.ts
const w = new Worker("./square.ts", { type: "module" });
w.onmessage = (e: MessageEvent<number>) => { console.log(e.data); w.terminate(); };
w.postMessage(7);

// square.ts
self.onmessage = (e: MessageEvent<number>) => postMessage(e.data * e.data);
```

- Messages have a kind: data, error and exit.
  - An error a Worker does not catch reaches the parent's `onerror`, with the file and line.
  - When a Worker ends, its parent stops waiting for it. Before, a parent with `onmessage` still set waited forever.
- `terminate()` marks the Worker's input pipe and wakes it. The Worker's interrupt handler stops running code too. A Worker blocked in `Atomics.wait` ends only when the wait does.
- Workers can create Workers. When a Worker ends, the Workers it created end too.
- The first version was a thin JS layer, compiled in every Worker. It cost 45 KB per Worker and doubled the time to start Workers, and the regexp literal in it created the deferred RegExp. So it was rewritten in C.
  - It adds 4 KB per Worker and about 10 ms to start 1,000 Workers.
  - A message round trip goes from 0.9 µs to 1.0 µs, because events now carry `type` and `target`.
- Not provided: `MessageChannel`, `importScripts`, `name` and other options, `structuredClone`. A transfer list is accepted and ignored (messages are copied).

## What is left

- Most of the 118 KB per Worker is one JS runtime: 20 KB for the runtime and atoms, 20 KB for the basic intrinsics, then Promise, qjs:std/os, stacks and more. As long as every Worker has its own runtime, it cannot get near a goroutine (a few KB).
- wasi-libc's malloc has one lock, and starting many Workers at once waits on it.
