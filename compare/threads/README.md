# TypeScript threads: greent against Node.js, Deno, Bun and Go

The same TypeScript, written against `node:worker_threads`, runs unchanged on Node.js, Deno, Bun and greent (QuickJS in wasm, `guests/quickjs`). A second program does the same with greent's tasks and channels (`qjs:tasks`) and with goroutines in Go, which they are modelled on.

```sh
python3 compare/threads/run.py [--runs 3] [--workers 6]
```

| file | what it is |
| --- | --- |
| [main.ts](main.ts) | the Worker program: `spawn`, `hold`, `pingpong`, `atomics`, `fib`, `fib1` |
| [ready.ts](ready.ts), [echo.ts](echo.ts), [fib.ts](fib.ts), [flag.ts](flag.ts), [driver.ts](driver.ts) | its Workers |
| [tasks.ts](tasks.ts), [tasks-work.ts](tasks-work.ts) | the same modes with `go()` and channels (greent only) |
| [go/main.go](go/main.go) | the same modes with goroutines and channels |
| [run.py](run.py) | runs every mode on every runtime in turn and prints the medians |

- greent gets `--workers` OS threads and Go `GOMAXPROCS`. Node.js, Deno and Bun start an OS thread per Worker.
- `atomics` runs between two Workers: QuickJS, like browsers, does not let the main thread block in `Atomics.wait`.
- Memory is the peak RSS with K held at once, minus that with none, divided by K.
- `spawn` for Workers waits for the Worker's first message and terminates it. For tasks it awaits `go(noop)`, a call and its result; for goroutines it waits until the goroutine has run.

## Results (2026-12-13)

Apple M5 Pro (6 performance cores), Node.js 26.13.1, Deno 2.9.6, Bun 1.3.11, Go 1.26.1, greent `46fc3c2` with `guests/quickjs` built with `futex-wakeup.patch`. Medians of 3 runs, 6 threads for greent and Go.

### Workers: the same TypeScript

| | Node.js | Deno | Bun | greent |
| --- | ---: | ---: | ---: | ---: |
| start a Worker | 23.3 ms | 14.0 ms | 5.5 ms | 0.50 ms |
| `postMessage` round trip | 8.6 µs | 10.9 µs | 10.1 µs | 2.1 µs |
| `Atomics.wait` / `notify` round trip | 5.8 µs | 7.8 µs | 7.6 µs | 0.61 µs |
| memory per Worker (100 at once) | 18.6 MB | 9.5 MB | 5.0 MB | 0.22 MB |
| `fib(30)` ×4 on one thread | 20 ms | 19 ms | 14 ms | 211 ms |
| `fib(30)` ×4 on each of 6 Workers | 51 ms | 91 ms | 20 ms | 226 ms |

### Tasks and channels: `go()` against goroutines

| | greent | Go |
| --- | ---: | ---: |
| start a task / goroutine | 6.9 µs | 0.25 µs |
| channel round trip | 1.22 µs | 0.23 µs |
| memory per task / goroutine (10,000 at once) | 3.0 KB | 2.8 KB |
| `fib(30)` ×4 on each of 6 | 245 ms | 8 ms |

What it shows:

- Between threads, greent is ahead of every JavaScript runtime here: a Worker starts 11-47 times faster and takes 23-86 times less memory, and an `Atomics` round trip is about 10 times faster. A Worker on greent is a green thread sharing one wasm memory; elsewhere it is an OS thread with an engine instance of its own.
- On one thread greent is 10-15 times slower. That is the engine, not the threads: QuickJS interprets bytecode where V8 and JavaScriptCore compile hot code. Native QuickJS takes about as long (200-210 ms for `fib(30)` ×4).
- Against Go, a task holds about the memory of a goroutine; starting one takes about 27 times as long and a channel round trip 5 times as long.
