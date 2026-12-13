# QuickJS with Web Workers, node:worker_threads, tasks, channels and TypeScript

[QuickJS](https://github.com/quickjs-ng/quickjs) (quickjs-ng v0.18.0) for
`wasm32-wasip1-threads`, with the Web Worker API, `SharedArrayBuffer` and
`Atomics`. Each Worker is a pthread with its own JS runtime, so on greent a
green thread. Scripts, modules and Workers can be TypeScript (`.ts`, `.mts`,
`.cts`).

```ts
// main.ts
const w = new Worker("./square.ts", { type: "module" });
w.onmessage = (e: MessageEvent<number>) => { console.log(e.data); w.terminate(); };
w.postMessage(7);

// square.ts
self.onmessage = (e: MessageEvent<number>) => postMessage(e.data * e.data);
```

The Web Worker API (`web-worker.patch`, in C on QuickJS's `os.Worker`):

- Global `Worker`: `new Worker(url, options)` with a path relative to the
  calling script, or a `file://` URL or an object with `href`; the module is
  loaded as a module whatever `options.type` says. `postMessage` (messages are
  copied; a transfer list is accepted and ignored), `onmessage`, `onerror`,
  `addEventListener` / `removeEventListener` for `"message"` and `"error"`,
  `terminate()`.
- In a worker: `self`, `postMessage`, `onmessage`, `addEventListener`,
  `removeEventListener`, `close()`.
- Events have `type`, `target` and `data`; error events have `message`
  (`"TypeError: bad 1"`), `filename`, `lineno`, `colno` and `error` (the
  `name`, `message` and `stack` the worker sent).
- An error a worker does not catch (at the top level, in a listener or in a
  promise job) is printed and reaches the parent's error listeners.
- When a worker ends, its parent stops listening to it, so a program ends by
  itself without clearing handlers. Workers can create workers; a worker's
  workers are terminated when it ends.
- `terminate()` interrupts running code (a loop that never yields included)
  through QuickJS's interrupt handler. A worker blocked in `Atomics.wait`
  ends only when the wait does.
- `structuredClone(value)` copies as `postMessage` does. `new Worker(url,
  { name })` sets `self.name` in the worker.
- `importScripts(...paths)` runs scripts (JS or TS) in the worker's global
  scope, in order, relative to the worker's module. The Web standard has no
  `importScripts` in module workers; workers here are always modules, so it
  is provided for older code.
- `MessageChannel` / `MessagePort` (`web-apis.patch`): each port receives on
  one channel with no capacity limit and sends on the other. A port in a
  message is passed by reference, like a channel, so the transfer list is not
  needed; a port in the transfer list is detached from the sender (its
  methods do nothing there). Setting
  `onmessage` or calling `start()` starts dispatching; a started port keeps
  its thread's event loop running until it is closed. When every thread waits
  for nothing but MessagePorts, the program ends with status 0 instead of
  reporting a deadlock. These globals are made the first time they are read
  (`JS_DefineLazyProperty`), so a worker that does not use them pays about
  0.5 KB.
- `BroadcastChannel(name)`: every other open channel of that name, in any
  thread, gets what one posts.
- Not provided: `onmessageerror`.

## `node:worker_threads`

`node-worker-threads.patch` adds `node:worker_threads` (also importable as
`worker_threads`) on the Web Worker API, for code written for Node.js:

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

- `Worker` is an event emitter (`on`, `once`, `off`, `emit`, ...) with the
  events `message` (the value itself), `error` (an `Error` of the class the
  worker threw), `exit` (the exit code: 0, or 1 after an uncaught error or
  `terminate()`) and `online`. `terminate()` returns a Promise of the exit
  code. As in Node.js, the program keeps running until its workers end.
- In a worker: `parentPort` (`on("message")`, `postMessage`, `close`),
  `workerData` (copied), `isMainThread`, `threadId`.
- The file is a path relative to the current directory or a `file://` URL,
  loaded as a module (ES modules only; no `require`). An error while loading
  it reaches the `error` listeners.
- `"exit"` is also an event of the Web `Worker` here (not a Web standard):
  `addEventListener("exit", ...)` runs when the worker has ended.
- `MessageChannel` and `MessagePort` are the Web ones with an event
  emitter's methods (`on("message")` gets the value and starts the port,
  `once`, `off`, a `"close"` event, `ref`/`unref`), and
  `receiveMessageOnPort(port)` takes a waiting message without waiting.
- `resourceLimits`: `maxOldGenerationSizeMb` limits the worker's JS memory
  (`JS_SetMemoryLimit`) and `stackSizeMb` its JS stack; a worker over the
  limit gets an `InternalError: out of memory` "error" event.
- `eval: true` runs the string as a script in the worker's global scope,
  with `require` for built-in modules.
- `require` for built-in modules (`node:worker_threads`, `node:process`,
  `node:module`, `qjs:...`) also comes from `createRequire` in
  `node:module`; it returns the same module as `import`.
- `stdout: true` / `stderr: true` sends the worker's `console.log` /
  `console.error` output to `worker.stdout` / `worker.stderr` "data" events.
- `SHARE_ENV` is accepted; workers share the environment anyway.
- `node:process` (also `process`): `argv`, `env`, `platform` (`"wasi"`),
  `cwd()`, `nextTick`, `hrtime` / `hrtime.bigint()`, `exit()`, `exitCode`.
  In a worker, `exit(code)` ends that worker, whose "exit" event gets the
  code.

## Tasks: `go()`

`qjs:tasks` (`tasks.patch`) runs exported functions on a pool of Workers,
`navigator.hardwareConcurrency` of them (on greent, its number of workers):

```ts
// work.ts
export function fib(n: number): number { return n < 2 ? n : fib(n - 1) + fib(n - 2); }

// main.ts
import { go } from "qjs:tasks";
import { fib } from "./work.ts";
const results = await Promise.all([30, 31, 32].map((n) => go(fib, n)));
```

- `go(fn, ...args)` returns a Promise of `fn(...args)`. Arguments and results
  are copied as messages are; an exception rejects the Promise with an error of
  the same class and message.
- A function cannot move to another thread, so `go` sends where it was
  defined: a pool Worker imports the function's module and calls the export
  of that name, checking that it was defined at the same line and column.
  Functions that are not exported (closures, arrow functions, bound
  functions) are refused, and so are functions in the main script, which the
  Worker would run again. Each Worker has its own instance of the module, so
  module-level state is per Worker.
- A Worker runs many tasks at once, switching at `await`. A task goes to the
  Worker with the fewest tasks, and the pool grows to its size when all are
  busy, so a task that keeps the CPU busy holds up only its own Worker's
  other tasks. A task that blocks (`Atomics.wait`, synchronous I/O) blocks its
  Worker.
- `go` in a task is passed to the pool's owner, so all tasks share one pool.
- The pool does not keep the program running when no task is left.

On an Apple M5 Pro: six `fib(27)` take 80 ms one after another and 16 ms with
`go`; 100,000 tasks waiting at once take about 3.2 KB each (RSS 339 MB), and
10,000 small tasks about 8-9 µs each.

## Shared structs

`SharedStructType` (`shared-struct.patch`, greent docs/17) makes structs that
live in greent's shared GC heap: every Worker that gets one reads and writes
the same object. It is on by default; with `GREENT_SHARED_STRUCTS=false` (or
without greent's shared instance, or with `GREENT_LLVM=true`)
`new SharedStructType` throws a TypeError.

```js
const Point = new SharedStructType(["x", "y"]);
const p = new Point();          // fields start undefined
p.x = 1; p.y = "a string";
worker.postMessage(p);          // passed by reference
// in the worker: e.data.x === 1, and writes are seen by every thread
```

- A field holds undefined, null, a boolean, a number, a string or another
  shared struct; anything else throws a TypeError. Structs are not extensible.
- The same struct is the same object in a thread (`===`), however it arrived.
- `Atomics.load`, `store`, `exchange` and `compareExchange` take a struct and
  a field name (`compareExchange` compares as `===`).
- `Atomics.Mutex` (`lock`, `tryLock`, `lockWithTimeout`) and
  `Atomics.Condition` (`wait`, `notify`) follow V8's API. They are shared too:
  fields can hold them and messages carry them.

```js
const m = new Atomics.Mutex(), c = new Atomics.Condition();
Atomics.Mutex.lock(m, () => { while (!done) Atomics.Condition.wait(c, m); });
```

## Channels

`qjs:channel` (`channel.patch`; `Channel` is also exported by `qjs:tasks`)
passes values between tasks, Workers and the main thread while they run, as
Go's channels do:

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

- `new Channel(capacity = 0)`. `send(value)` returns a Promise that resolves
  when the value has been received, or right away while fewer than `capacity`
  values wait (Go's buffered channel). `recv()` returns a Promise of
  `{ value, done }`; `done` is true once the channel is closed and empty.
  `for await` receives until then.
- `trySend(value)` sends and returns true if that needs no waiting (there is
  room in the buffer, or a `recv` waits); otherwise it sends nothing and
  returns false. `tryRecv()` returns `{ value, done }` if that needs no
  waiting, otherwise `undefined`. Neither creates a Promise:
  `ch.tryRecv() ?? await ch.recv()` waits only when it has to.
- `select(cases)` (`select.patch`) waits until one case can go and does it,
  as Go's `select`: a channel in `cases` is a receive, `[channel, value]` a
  send. It returns a Promise of `{ index, value, done }` (`value` and `done`
  as from `recv()`; a send gives `done: false`). If several cases can go, one
  is chosen at random. `trySelect(cases)` does the same without waiting and
  returns `undefined` if no case can go (Go's `default`). Both are exported by
  `qjs:channel` and `qjs:tasks`.
- `close()` ends the channel: `send` rejects with a TypeError, and receivers
  get the values already sent first. Closing twice does nothing.
- Values are copied as messages are. A channel itself is passed by reference:
  as an argument of `go`, in `postMessage`, or inside a value sent on a
  channel, every thread sees the same channel. Values wait in the order they
  were sent, and each goes to one receiver.
- A channel lives in shared memory with a reference count (like a
  SharedArrayBuffer), and is freed when no thread holds it. A channel that is
  sent on itself, or channels sent on each other, are freed once only their
  own queues hold them (`api-more.patch`).
- A pending `send` or `recv` keeps its thread's event loop running. When
  every thread waits for a channel or a message and nothing outside the
  program can wake any of them (no timer, no file descriptor, no signal
  handler; an `Atomics.wait()` with no time limit counts as waiting too), the
  program prints `qjs: deadlock: ...` and exits with status 2,
  as Go's "all goroutines are asleep" (`deadlock.patch`). This also ends a
  program whose only Worker waits for a message that nothing will send, which
  used to wait forever.
- A send case of a `select` can go when the buffer has room, a `recv()`
  waits, or another `select` waits with a receive case on the channel (and the
  other way round), as in Go. The thread that finds the waiting `select`
  completes it: it marks it done with an atomic compare-and-swap, so that only
  one thread can, and hands the value over directly.
- WASI only (it wakes threads with the condition variable of
  `worker-wasi.patch`).
- `capacity` is the capacity passed to the constructor; `length` the number
  of values waiting in the buffer (at most the capacity, as Go's `len`).

`channel.patch` adds to QuickJS:

- `JS_SetSharedObjectClass`: objects of one class whose opaque comes from the
  SharedArrayBuffer allocator are copied by reference, as SharedArrayBuffers
  are.
- `JS_NewPromise` and `JS_SettlePromise`: a promise without resolving
  functions (two function objects fewer), settled as calling one would.
- `JS_NewIteratorResult`: `{ value, done }` from a shape made once per
  context, instead of adding two properties to an empty object. QuickJS's own
  iterators use it too: `next()` of an array iterator takes 64 ns instead of
  111 ns, of a generator 77 ns instead of 124 ns (`for-of` does not create
  these objects and is unchanged).

`promises.patch` makes QuickJS's own promises cheaper: `await` of a
non-promise, `Promise.resolve`, `then` (species `Promise`) and async functions
settle their promises without making resolving functions, and an async
function reuses its two resume functions between awaits. `await 1` takes
112 ns instead of 434 ns, calling and awaiting an async function 185 ns
instead of 485 ns, and `then` 362 ns instead of 640 ns. test262 gives the same
results.

`channels-2.patch` copies a string in a message as its characters (8 or 16
bits each) instead of serializing it: sending and receiving a short string on
one thread takes 0.12 µs instead of 0.24 µs. A change to a channel wakes only
the waiters it can help (a new value wakes receivers, a taken value the one
sender whose turn has come): eight tasks sending to one receiver take
0.66-1.00 µs per value instead of 0.95-1.34 µs, one sender to eight tasks
0.79-0.91 µs instead of 1.13-1.36 µs.

`fast-paths.patch` keeps a number, boolean, `null` or `undefined` sent in a
message (`postMessage`, channels, `go`) as is instead of serializing it: such
a value holds no memory of the sending runtime. It also lets `await` of a
promise with no own properties and the original prototype skip looking up
its `constructor`.

`channel.patch` also fixes `js_std_await`, which
waited for events after each job even when more jobs were pending, so a
top-level `await` could wait forever.

On an Apple M5 Pro (`js/chan/bench.ts`, 2 greent workers):

| | time |
| --- | --- |
| round trip between the main thread and a task (two unbuffered channels) | 1.08-1.11 µs (a Worker's `postMessage` round trip: 0.7 µs) |
| `send` and `recv` on one thread | 0.28 µs |
| `trySend` and `tryRecv` on one thread | 0.23 µs |
| values from a task to the main thread (capacity 1,024) | 0.40 µs each, 0.34 µs with `trySend` / `tryRecv` first |
| `trySend` and a `select` over two channels on one thread | 0.60 µs |

```sh
WASI_SDK=/path/to/wasi-sdk-34.0-arm64-macos guests/quickjs/build.sh
cd guests/quickjs/js
../../../target/release/greent --dir . ../out/qjs.wasm spawn.js 1000 10000   # start 1,000 workers, then 10,000 round trips with one
../../../target/release/greent --dir . ../out/qjs.wasm atomics.js 100 10000  # 100 workers add to a shared counter
../../../target/release/greent --dir . ../out/qjs.wasm workers.ts 100        # 100 workers written in TypeScript
cd web && ../../../../target/release/greent --dir . ../../out/qjs.wasm main.ts # the Web Worker API
cd ../tasks && ../../../../target/release/greent --dir . ../../out/qjs.wasm main.ts  # go()
cd ../node && ../../../../target/release/greent --dir . ../../out/qjs.wasm main.ts   # node:worker_threads
cd ../chan && ../../../../target/release/greent --dir . ../../out/qjs.wasm main.ts   # channels
```

`worker-wasi.patch` changes QuickJS where it assumed that WASI has no threads:

- Threads, Workers and Atomics are turned on when `_REENTRANT` is defined
  (`-pthread`).
- WASI preview 1 has no `pipe()`, which Workers use to wake a thread when a
  message arrives. On WASI each thread has a condition variable, and every
  pipe it reads from signals it.
- wasm checks the type of an indirect call, so the thread's start function
  goes through a trampoline instead of being cast to `void *(*)(void *)`.
- A Worker's C stack size is `JS_THREAD_STACK_SIZE` (QuickJS's 2 MiB by
  default; `build.sh` uses 256 KiB), and its JS stack limit is half of that.

`small-arenas.patch` makes QuickJS's small-block arenas start at
`JS_ARENA_FIRST_SIZE` bytes per size class (`build.sh` uses 512) and double up
to 4 KiB. A fresh runtime uses most of the 31 size classes, and with 4 KiB
arenas it held about 166 KB from malloc for 92 KB of blocks.

`lazy-intrinsics.patch` (`JS_LAZY_INTRINSICS`, on in `build.sh`) creates Date,
RegExp, Map/Set/WeakMap/WeakSet, the typed arrays (with ArrayBuffer,
SharedArrayBuffer, DataView and Atomics) and WeakRef/FinalizationRegistry the
first time one of their global bindings is read or QuickJS needs one of their
classes (a regexp literal, `"abc".match("b")`, reading a message that holds a
typed array). Until then the global bindings exist with the same attributes
and order, so `Reflect.ownKeys(globalThis)` does not change. Promise is not
deferred: loading a module uses it.

`typescript.patch` sends each TypeScript file that QuickJS runs or imports
(not files read as text or bytes) to greent's import `greent.strip_types`
(`src/ts.rs`). greent replaces the types with whitespace, using the
stripper that Node.js uses (swc's strip-only mode), so errors point at the
right line and column of the `.ts` file. As in Node.js, syntax that needs code
generated (`enum`, `namespace` with values, parameter properties) is an error,
and imports name the `.ts` file. greent keeps the results, so a thousand
Workers on the same file strip it once. Types are not checked.

On an Apple M5 Pro (with a busy machine, so rough), `spawn.js`:

| | greent | native qjs (OS threads) |
| --- | --- | --- |
| start 1,000 workers | about 40 ms | 847 ms |
| start 5,000 workers | 0.34 s | 113 s |
| round trip of a message | 0.7 µs (a number; 0.9 µs before `fast-paths.patch`) | 8-28 µs |
| memory per idle worker (RSS) | about 93 KB (a Web Worker that imports nothing) | about 250 KB |
