# greent examples

Prebuilt WebAssembly programs to try greent without a Rust or C toolchain. Run
them from the directory that contains `greent` and `examples/`. The sources are
in [`guests/`](https://github.com/azihsoyn/greent-wasmtime/tree/main/guests).

## Many threads

`stress.wasm` is a Rust program built for `wasm32-wasip1-threads` with plain
`std::thread`, `Mutex` and channels.

```sh
./greent examples/stress.wasm spawn 10000         # start 10,000 threads, each takes a Mutex once, join all
./greent examples/stress.wasm pingpong 100 1000   # 100 thread pairs pass a message back and forth 1,000 times
./greent examples/stress.wasm cpu 64 20000000     # 64 threads that never block; preemption keeps them all moving
```

Each prints its workload and the time it took, for example `spawn 10000 48.7ms`.
`--workers N` sets how many OS threads run the green threads (default: the
number of CPUs).

## Compute at native speed

`mandelbrot.wasm` renders the Mandelbrot set with a pool of threads and writes a
PGM image to stdout. The render time goes to stderr.

```sh
./greent examples/mandelbrot.wasm 1600 1200 2000 8 > mandelbrot.pgm   # 8 threads
```

`mandelbrot-nothreads.wasm` is the same program built for `wasm32-wasip1`
(no threads), which greent also runs. Pass 0 threads:

```sh
./greent examples/mandelbrot-nothreads.wasm 1600 1200 2000 0 > mandelbrot.pgm
```

Both print the same `fnv1a=` hash: the images are identical.

## rayon

`rayon_guest.wasm` uses [rayon](https://github.com/rayon-rs/rayon): parallel
iterators, a parallel sort, `join`, `scope`, `broadcast` and a second thread
pool, each checked against a sequential answer. WASI has no way to ask for the
number of CPUs, so rayon starts one thread unless `RAYON_NUM_THREADS` says
otherwise.

```sh
./greent --env RAYON_NUM_THREADS=8 examples/rayon_guest.wasm 3    # 3 rounds
```

It prints `rayon threads=8 rounds=3` and the time it took.

## Files

`wasi_fs.wasm` checks WASI file system calls from many threads that share one
descriptor table. It works in `wasi-fs-test/` inside the directory you give it
and removes that directory at the end.

```sh
mkdir -p work
./greent --dir work::/work --env GREENT_TEST=yes examples/wasi_fs.wasm 16
```

It prints `wasi-fs ok checks=16 threads=16`.

## A TCP server

`net_echo.wasm` is an echo server with one thread per connection, on the
listening socket that `--tcplisten` hands in. It serves the given number of
connections and exits.

```sh
./greent --workers 1 --tcplisten 127.0.0.1:8080 examples/net_echo.wasm 1000
```

Connect with anything, for example `nc 127.0.0.1 8080`. Even with one worker,
all 1,000 connections can sit in a blocking read at the same time: a read that
would block parks only its green thread.

## Your own programs

Any `wasm32-wasip1` or `wasm32-wasip1-threads` program works:

- Rust: `cargo build --release --target wasm32-wasip1-threads` (or `wasm32-wasip1`)
- C with [wasi-sdk](https://github.com/WebAssembly/wasi-sdk): `clang -O2 prog.c -o prog.wasm` for a program
  without threads; for pthreads add `--target=wasm32-wasip1-threads -pthread -Wl,--import-memory,--export-memory,--max-memory=1073741824`

Run `./greent --help` for the options.
