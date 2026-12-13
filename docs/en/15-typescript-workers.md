# Running TypeScript in parallel with Workers (2026-12-05)

## Goal

Run TypeScript on several cores at once. The guest is QuickJS (quickjs-ng v0.18.0), with each Worker as one greent green thread. This note covers:
- making Workers work in wasm
- running TypeScript directly
- reducing the memory per Worker
- matching the standard Web Worker API and `node:worker_threads`
- tasks (`go()`), a unit lighter than a Worker, and channels between them
- the speed of one thread

The code is in `guests/quickjs` (`build.sh` and eighteen patches) and `src/ts.rs`.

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

### An allocator per worker (`rt-malloc.c`)

wasi-libc's malloc has one lock for all threads. Starting 1,000 workers took 92 ms with one greent worker, 44 ms with four, and 88 ms with eighteen: past four, the threads mostly waited on that lock.

- Each worker's JS runtime now allocates from its own dlmalloc mspace (wasi-libc's dlmalloc, built with `MSPACES`), with no lock: a runtime allocates and frees only on its own thread. Messages, SharedArrayBuffers and channels still use malloc, since other threads free them.
- An mspace takes memory from malloc in 8 KB segments (one lock per segment). Segments need no page alignment (aligning them wasted the padding in malloc). dlmalloc does not walk its segments to release free ones (with many small segments, that walk made one busy worker 7% slower).
- When a worker ends, its mspace is kept and given to the next worker. Giving the segments back to malloc scattered them, and starting and ending workers grew memory.

| | before | after |
| --- | --- | --- |
| start 1,000 workers, 18 greent workers | 87 ms | 37-41 ms |
| 1,000 idle workers, peak RSS | 175.6 MB | 185.1-185.9 MB |
| an idle Web Worker that imports nothing (RSS of 2,000 minus 1,000, while they wait) | 107.6 KB | 116.9 KB |
| start and end 200 workers 50 times, RSS | 111.6 MB | 90.9 MB |
| an allocation-heavy task, alone / 6 at once | 221 / 295 ms | 221 / 245 ms |

Of the 117 KB, the JS runtime's own allocations are about 56 KB (`JS_ComputeMemoryUsage`: atoms 20 KB, shapes 11 KB, properties 6 KB, objects 5 KB); the rest is outside it (the thread's libc data and stack pages, the message pipes, the allocator). Registering `qjs:std` / `qjs:os` / `qjs:bjson` only when imported was tried and saved nothing measurable while workers wait, so it was left out.


### Arenas only once a runtime allocates a lot (`arena-lazy.patch`)

Of an idle worker's 117 KB, its mspace was 98 KB, but the JS runtime counted 61 KB of allocations and dlmalloc's free chunks were only 5 KB: the rest was QuickJS's small-block arenas, half-empty after start-up (`JS_ComputeMemoryUsage` and `mspace_inspect_all` in a build made to look).

- With no arenas, an idle worker takes 92.6 KB, but an allocation-heavy task is 25-35% slower (220 ms → 275-294 ms).
- `JS_ARENA_LAZY=16384`: a runtime takes its first 16,384 small blocks from malloc (its mspace, for a worker) and uses arenas after that. Freeing tells the two apart by the block header, as it already did for large blocks.
- An empty arena is now kept when it is its size class's only one. Otherwise the arenas, holding only short-lived blocks once start-up's long-lived ones are elsewhere, were freed and recreated again and again: channel `send` + `recv` went from 0.32 µs to 0.48 µs and `arena_new` took 25% of the cycles, until this was fixed.

| | before | after |
| --- | --- | --- |
| idle Web Worker that imports nothing | 116-117 KB | 92-93 KB |
| allocation-heavy task, alone / 6 at once | 220-236 / 257-274 ms | 222 / 256-257 ms (+0.9% instructions) |
| 100,000 waiting tasks, peak RSS | 117.4 MB | 117.7 MB |

The thread's C stack size made no difference (256 KB and 64 KB alike): greent already gives the dead part of a waiting thread's stack back (245 MB for 1,000 workers).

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

Per thread, LLVM is 3-21% slower than native. The biggest gap is raytrace (+21%). Of the Math functions, only sin shows a large gap (+35%); the others are within 0-13%. raytrace hardly calls sin, so its gap is the interpreter as a whole (as in docs/13). See "The speed of one thread" below for what was found after this.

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
- A transfer list is accepted and ignored (messages are copied). `MessageChannel`, `importScripts`, `name` and `structuredClone` came later (`web-apis.patch`, below).

## `node:worker_threads` (`node-worker-threads.patch`)

A JS module on top of the Web Worker API, for code written for Node.js:

```ts
// main.ts
import { Worker } from "node:worker_threads";
const w = new Worker("./square.ts", { workerData: { n: 7 } });
w.on("message", (m) => console.log(m));
w.on("exit", (code) => console.log("exit", code));

// square.ts
import { parentPort, workerData } from "node:worker_threads";
parentPort!.postMessage(workerData.n * workerData.n);
```

- `Worker` is an event emitter with `message`, `error` (an `Error` of the class the Worker threw), `exit` and `online`. `terminate()` returns a Promise of the exit code.
- As in Node.js, the program keeps running until its Workers end.
- A Worker starts through a small boot module that sets up `parentPort` and `workerData`, then imports the file.

AddressSanitizer found a use after free while a Worker was cleaned up, which the Web Worker API had too. Freeing a port's listeners could run the Worker object's finalizer, which freed the same port again. The port is now unlinked and freed before its values are.

## More of the Web and Node.js APIs (`web-apis.patch`)

- `structuredClone`, `new Worker(url, { name })` (`self.name`), and `importScripts` (JS or TS, run in the worker's global scope; the Web standard has none in module workers, and workers here are always modules).
- `MessageChannel` / `MessagePort`. A port is an end of two channels with no capacity limit: it receives on one and sends on the other. A port in a message is passed by reference, like a channel (QuickJS's shared object classes now allow up to 4 classes), so the transfer list is ignored and the sender's port stays usable. A started port keeps its thread's event loop running until it is closed; when every thread waits for nothing but MessagePorts, the program ends with status 0 instead of reporting a deadlock.
- These globals are made the first time they are read, through a new `JS_DefineLazyProperty` in QuickJS. Making them up front cost about 8.6 KB per worker (1,000 idle workers: 175.2 MB → 183.8 MB RSS); made lazily, about 0.5 KB.
- `node:worker_threads`: `MessageChannel` / `MessagePort` with Node's event emitter methods, `receiveMessageOnPort`, `SHARE_ENV`, `resourceLimits` (`maxOldGenerationSizeMb` and `stackSizeMb` are enforced as the worker's JS memory and stack limits), `eval: true`, and `stdout` / `stderr` (the worker's console output as "data" events).
- `node:process`: `argv`, `env`, `platform`, `cwd`, `nextTick`, `hrtime`, `exit` (in a worker, ends that worker with the code), `exitCode`.

### More (`api-more.patch`)

- Channels that hold each other in their queues are freed. When a channel's references all come from queues, the channels reachable from its queue are locked with trylock (a busy one means it is in use, or it is checked again later); if every reference to each of them comes from the queues of that set, no thread can reach any of them, and the queues are freed. 100,000 to 300,000 pairs and rings of three dropped: RSS stays at 25 MB (before: 69 MB for 100,000).
- `BroadcastChannel`: a registry for all threads of name → inboxes (channels with no capacity limit); posting copies the value into every other inbox of that name.
- A MessagePort in a transfer list is detached from the sender after the message is sent: its methods do nothing there.
- `require` for built-in modules (`JS_FindLoadedModule` in QuickJS): in `eval: true` workers, and from `createRequire` in a new `node:module`. It returns the same instance as `import` (loading a built-in module runs it to the end, as none has top-level await).

## Tasks: `go()` (`tasks.patch`)

A Worker costs about 118 KB and about 90 µs to start. `qjs:tasks` runs functions on a pool of Workers instead of one Worker per call:

```ts
// work.ts
export function fib(n: number): number { return n < 2 ? n : fib(n - 1) + fib(n - 2); }

// main.ts
import { go } from "qjs:tasks";
import { fib } from "./work.ts";
const results = await Promise.all([30, 31, 32].map((n) => go(fib, n)));
```

- `go(fn, ...args)` returns a Promise of the result. Arguments and results are copied as messages are.
- The pool has `navigator.hardwareConcurrency` Workers. WASI cannot tell the number of CPUs, so greent has a host import, `greent.available_parallelism`, that returns its number of workers.
- A function cannot move to another thread. `go` sends the function's file, name, line and column; the Worker imports the module and calls the export of that name if it was defined at the same place.
  - So only exported functions can be sent, and not those in the main script (the Worker would run the main script again).
  - Each Worker has its own instance of the module, so module-level state is per Worker.
- A Worker runs many tasks at once, switching at `await`. A task goes to the Worker with the fewest tasks. A task that never awaits holds up the other tasks of its Worker only.
- `go` inside a task goes to the pool's owner, so there is one pool.

Apple M5 Pro:

| | result |
| --- | --- |
| 6 × `fib(27)` | 80 ms one after another, 16 ms with `go` |
| 100,000 tasks waiting at once | about 3.2 KB per task (RSS 339 MB) |
| 10,000 small tasks | about 8-9 µs per task |

A waiting task is a suspended async function and its Promise in a Worker that already exists, so it costs about as much as a goroutine (2-8 KB).

## Channels (`channel.patch`)

Tasks had no way to pass values to each other while they run. `qjs:channel` adds channels, as in Go, with Promises:

```ts
// work.ts
import type { Channel } from "qjs:tasks";
export async function produce(ch: Channel<number>, n: number) {
    for (let i = 0; i < n; i++) await ch.send(i);
    ch.close();
}

// main.ts
import { go, Channel } from "qjs:tasks";
import { produce } from "./work.ts";
const ch = new Channel<number>(16);
go(produce, ch, 1000);
for await (const v of ch) console.log(v);
```

- `send(value)` resolves when the value has been received, or right away while fewer than the capacity wait. `recv()` gives `{ value, done }`, and `for await` receives until the channel is closed and empty.
- `trySend(value)` and `tryRecv()` do the same only if that needs no waiting, and create no Promise: `ch.tryRecv() ?? await ch.recv()` waits only when it has to.
- The channel lives in linear memory, which all threads share. Values are copied in and out of it as messages are, but the channel itself is passed by reference: through `go`, `postMessage` or another channel, every thread sees the same one.
  - QuickJS copies a SharedArrayBuffer by reference, with a reference count. `channel.patch` adds `JS_SetSharedObjectClass`, so that objects of one more class are copied the same way. The channel is freed when no thread holds it.
- A thread waiting on a channel sleeps on the condition variable from `worker-wasi.patch`, the same one messages wake. Every send, receive and close wakes the threads that wait on that channel.
- QuickJS's `js_std_await` (a top-level `await`) waited for events after each job, even with more jobs pending. With a task still running, it could wait forever after its promise was already settled. It now waits only when no job is left.

### Making channels faster

The first version took 2.5 µs for a round trip, 2.5 times a `postMessage` round trip. A profile on an arm64 runner (`scripts/profile-ci.py qjs-chan`) showed where the cycles went:

| | share of a round trip |
| --- | --- |
| creating and freeing objects, adding properties | about 39% |
| Promise internals (resolving functions, reactions, finalizers) | about 8% |
| locks and condition variables | about 10% |
| running JS (`JS_CallInternal`) | about 7% |

Threads and locks were not the cost. Each send and receive created a Promise with two resolving functions, the `await` on it created more, and each receive built `{ value, done }` by adding two properties to an empty object. Four changes, in order (Apple M5 Pro, 2 greent workers, `guests/quickjs/js/chan/bench.ts`):

| | `send` + `recv` on one thread | round trip between threads |
| --- | --- | --- |
| first version | 1.00 µs | 2.50 µs |
| A. promises without resolving functions (`JS_NewPromise`, `JS_SettlePromise`) | 0.63 µs | 1.84 µs |
| B. `{ value, done }` from a shape made once (`JS_NewIteratorResult`) | 0.55 µs | 1.58 µs |
| C. a message in one block of memory instead of two or three | 0.54 µs | 1.57 µs |
| D. `trySend` / `tryRecv` (no Promise) | 0.23 µs | - |

- A: QuickJS settles a promise through its resolving functions, two function objects made with every promise. A channel settles its own promises, so it makes them without those functions and settles them directly, doing what a resolving function would (including following a thenable).
- B also serves QuickJS's own iterators: calling `next()` on an array iterator takes 64 ns instead of 111 ns, on a generator 77 ns instead of 124 ns. `for-of` does not create these objects and is unchanged. QuickJS's tests give the same results.
- C made no measurable difference, but leaves fewer failure paths.
- Values sent from a task to the main thread (capacity 1,024) take 0.51 µs each, and 0.35 µs when both ends try `trySend` / `tryRecv` first.
- A round trip is still 1.6 times a `postMessage` round trip (1.0 µs): it has four operations, each with a Promise and an `await`, where `postMessage` has two messages and two event handlers.

Deadlocks are reported (`deadlock.patch`), as Go reports "all goroutines are asleep":

- Two process-wide counts: the threads that run JS, and those of them waiting with no time limit and nothing outside the program to wake them (no timer, no file descriptor, no signal handler).
- A thread waking another takes it off the second count before it runs, so a thread that is woken but not yet running is not counted.
- A worker is counted by the thread that creates it, before it starts, so a thread still starting counts as running.
- When the counts are equal, no thread can ever wake another: the program prints `qjs: deadlock: ...` and exits with status 2. The check also runs when a thread ends, since the others may be waiting for it.
- The check stops when the main thread ends. (`Atomics.wait` is counted since `channels-2.patch`, below.)
- A program whose only Worker waits for a message nothing will send used to wait forever; it is now reported too.

### `select` (`select.patch`)

```ts
import { select, trySelect } from "qjs:tasks";
const r = await select([jobs, quit, [results, value]]);
// r.index: which case went; r.value and r.done as from recv()
```

- A channel in the list is a receive, `[channel, value]` a send. `select` waits until one case can go and does only that one. If several can go, it picks one at random, as Go does.
- `trySelect` does not wait: it returns `undefined` if no case can go (Go's `default`).
- While it waits, a `select` is on the waiting list of each of its channels, and the thread checks it again whenever one of them changes. It locks its channels in address order, so two selects over the same channels cannot lock each other out.
- A send case goes when the buffer has room, a `recv()` waits, or another `select` waits with a receive case on that channel (and the other way round), as in Go. A waiting `select` is "waiting" or "done"; the thread that finds it changes that with an atomic compare-and-swap, so only one thread can complete it, and hands the value over directly. A `select` that starts waiting, and a `recv()` that starts waiting, wake the threads waiting on the same channels, so that two waiting sides always find each other.
- `trySend` and a `select` over two channels on one thread take 0.60 µs (a `send` and a `recv`: 0.45 µs).

### Faster `await` (`promises.patch`)

The same cost was in QuickJS's own promises. Each promise QuickJS made came with two resolving functions, and each `await` made two more functions to resume the async function. Where nothing else can see those functions, they are no longer made:

- `Promise.resolve(v)` and `await v` of a value that is not a promise: the new promise is settled directly.
- An async function's own promise is settled directly when it returns or throws.
- `then` on a promise whose species is `Promise`: the reaction settles the derived promise directly.
- The two functions that resume an async function are made at its first `await` and reused until it returns.

A subclass of `Promise`, or a `Symbol.species` that is not `Promise`, still goes through resolving functions. Apple M5 Pro, one greent worker:

| | before | after |
| --- | --- | --- |
| `await` a settled promise | 122 ns | 76 ns |
| `await 1` | 434 ns | 112 ns |
| `await Promise.resolve(i)` | 476 ns | 141 ns |
| `await f(i)` (an async function) | 485 ns | 185 ns |
| `p.then((v) => v)` | 640 ns | 362 ns |
| channels: `send` + `recv` on one thread | 0.54 µs | 0.45 µs |
| channels: round trip between threads | 1.57 µs | 1.39 µs |

test262 (82,220 tests, run natively) gives the same 40 errors before and after.

### More for channels (`channels-2.patch`)

- Strings: a message holds a string's characters (8 or 16 bits each, as QuickJS stores them) instead of its serialized form; `JS_GetStringData` / `JS_NewStringData` read and make them. Sending and receiving a short string on one thread: 0.24 µs → 0.12 µs; 100 characters: 0.29 µs → 0.12 µs.
- Waking: a new value wakes only receivers, a taken value only the send whose message's turn has come. 8 tasks sending to one receiver (capacity 4): 0.95-1.34 µs → 0.66-1.00 µs per value; one sender to 8 tasks: 1.13-1.36 µs → 0.79-0.91 µs.
- A channel sent on itself kept itself alive. The channel counts the references to itself held by values in its own queue; when those are all that is left, no thread can reach it, and the queue is freed (500,000 such channels: 104 MB → 24 MB RSS).
- `length` (values waiting in the buffer, at most the capacity, as Go's `len`) and `capacity`.
- An `Atomics.wait()` with no time limit counts as waiting in deadlock detection: QuickJS calls hooks (`JS_SetAtomicsWaitHooks`) when it starts waiting, when `Atomics.notify()` wakes it (in the notifying thread), and when it runs again.

### A send that a waiting receive takes (`channel-handoff.patch`)

- An unbuffered `send()` waited until its value was taken, even when a `recv()` was already waiting for it, so the sender's thread was woken a second time just to learn that. Now a send is done at once when it fits in the buffer or a `recv()` waits (`taken + capacity + waiting receives >= its number`), as Go hands the value over and the sender goes on.
- Every send that is done at once returns the same fulfilled Promise of `undefined` (it cannot change), instead of a new one.

| (Apple M5 Pro, 4 workers) | before | after |
| --- | --- | --- |
| round trip between threads | 1.13-1.15 µs | 1.08-1.11 µs |
| `send` + `recv` on one thread | 0.32-0.33 µs | 0.28-0.29 µs |
| one sender to 8 tasks (capacity 4) | 1.08-1.10 µs | 0.96-0.99 µs |
| 8 tasks to one receiver | 1.01-1.12 µs | 1.06-1.08 µs |

The round trip moved little: with each side woken once, what is left is the cost of the four operations themselves (a Promise, an `await` and a `{ value, done }` each), about 0.14 µs per operation as the one-thread number shows.

### Values that need no copying (`fast-paths.patch`)

A profile after these changes (arm64) put the round trip at about 9,100 cycles, down from 14,300. Of what was left, serializing each value took 6-10% (`JS_WriteObject` growing its buffer), even for a number.

- A number, boolean, `null` or `undefined` holds no memory of the runtime that sends it, so a message now keeps it as it is, and the receiver uses it without `JS_ReadObject`. This serves `postMessage`, channels and the arguments and results of `go` alike.
- `await` of a promise looked up its `constructor` every time. For a promise with no own properties whose prototype is `Promise.prototype`, with `constructor` still `Promise`, the lookup is skipped.
- Not waking the current thread from its own channel operations was also tried; it made no measurable difference and was left out.

| | before | after |
| --- | --- | --- |
| channels: `send` + `recv` on one thread | 0.46 µs | 0.31 µs |
| channels: round trip between threads | 1.36 µs | 1.08 µs |
| channels: values from a task to the main thread (capacity 1,024) | 0.52 µs | 0.40 µs |
| Worker `postMessage` round trip | 1.0 µs | 0.7 µs |
| `await` a settled promise | 76 ns | 72 ns |

### Waking a thread without a lock (`futex-wakeup.patch`, 2026-12-13)

A round trip took the same time on 1 greent worker as on 4 (0.93-0.97 µs against 0.97-1.0 µs), so it is work on one core, not traffic between cores. In a profile on 1 worker, wasi-libc's mutex and condition variable took 16% of the busy time: every message, send and receive that could wake a thread locked that thread's mutex, set a flag and signalled its condition variable, and the waiting thread locked it again.

Each thread now waits on one 32-bit word with `memory.atomic.wait32`. The word is "nothing", "pending" or "sleeping". A wake swaps in "pending" and calls `memory.atomic.notify` only if the old value was "sleeping". A thread about to wait takes a pending wake without sleeping, and otherwise changes "nothing" to "sleeping" with a compare-and-swap before it waits. greent already turns both instructions into its own park and wake.

The deadlock counts left the mutex too. A thread's "idle" flags are taken with an atomic exchange, so the waker and the thread itself can both try. A thread checks whether every thread is idle only once it has changed the word to "sleeping": from then on, any wake takes it off the counts first, so a wake that already came cannot be missed and reported as a deadlock.

Apple M5 Pro, 4 workers, before and after built from the same source, 3 interleaved runs:

| | before | after |
| --- | --- | --- |
| round trip between threads | 1.01-1.07 µs | 0.94-1.00 µs |
| 8 tasks to one receiver (capacity 4) | 0.52-0.55 µs | 0.49 µs |
| one sender to 8 tasks (capacity 4) | 0.50-0.52 µs | 0.47-0.49 µs |
| `send` + `recv` on one thread | 0.26-0.27 µs | 0.26-0.27 µs |
| values from a task to the main thread | 0.41-0.42 µs | 0.41-0.42 µs |

The last two wake no other thread and do not change. The deadlock tests ran 100 times each: the three with a deadlock reported it every time, the three without never did.

## The speed of one thread

The profile of Octane's raytrace on an arm64 runner showed two loads before every bytecode instruction in LLVM's `JS_CallInternal`. Without `NDEBUG`, quickjs-ng defines `ENABLE_DUMPS`, and the interpreter checks the `JS_DUMP_BYTECODE_STEP` flag before each instruction. Native builds had the same check. `build.sh` (and the CI benchmark, for native too) now removes `ENABLE_DUMPS`; asserts stay.

Apple M5 Pro, greent with LLVM, one worker:

| | before | after |
| --- | --- | --- |
| Octane typescript ×4, instructions | 96.34 G | 87.22 G (-9.5%) |
| Octane typescript ×4, time | 4.34-4.36 s | 4.08-4.10 s (-6%) |
| raytrace ×40, instructions | 25.78 G | 24.40 G (-5.4%) |

In exchange, qjs's `-D` (dumps of bytecode, GC, leaks) does nothing in this build.

Gap to native on an arm64 runner, both without dumps:

| | native (switch) | greent LLVM | ratio |
| --- | --- | --- | --- |
| typescript, cycles / instructions | 20.9 G / 77.9 G | 24.8 G / 86.6 G | 1.18 / 1.11 |
| raytrace, cycles / instructions | 9.10 G / 31.4 G | 11.9 G / 37.1 G | 1.31 / 1.18 |

The rest is in `JS_CallInternal`, from the same causes as in docs/13: `pc` is stored and reloaded at every dispatch, and the linear memory base is added to addresses. No single fix was found for those.

On an Apple M5 Pro (one greent worker, LLVM; native built from the same source, three runs):

| | native (goto) | native (switch) | greent LLVM |
| --- | --- | --- | --- |
| Octane typescript ×4 | 3.64-3.93 s | 3.78-4.07 s | 4.08-4.20 s (+8% over switch) |
| raytrace ×40 | 0.74-0.76 s | 0.77-0.78 s | 1.02-1.04 s (+34%) |

Tried for the gap, with no gain:

- Without NaN boxing (`-DJS_NAN_BOXING=0`), raytrace (float heavy) takes 1.27-1.29 s instead of 1.02-1.03 s, as typescript was slower too (docs/13).
- QuickJS built with `-O3` instead of `-O2`: raytrace the same, typescript 1% slower.
- Math functions take 14-30% longer than natively (sin 29 ns against 26 ns, pow 51 against 39, with the call). wasm has no fused multiply-add, which native libm uses. Computing them in greent through a host import would cost more in the call than it saves.


## What is left

- Most of the 118 KB per Worker is one JS runtime: 20 KB for the runtime and atoms, 20 KB for the basic intrinsics, then Promise, qjs:std/os, stacks and more. As long as every Worker has its own runtime, a Worker cannot get near a goroutine. Tasks are the light unit instead.
