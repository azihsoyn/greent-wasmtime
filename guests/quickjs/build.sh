#!/bin/sh
# Builds QuickJS (quickjs-ng) for wasm32-wasip1-threads with os.Worker and TypeScript:
# out/qjs.wasm. Each Worker is a pthread, so on greent a green thread.
# worker-wasi.patch turns threads on for WASI and, since WASI preview 1 has no
# pipe(), wakes a thread waiting for messages with a condition variable.
# A Worker's C stack is 256 KiB of linear memory (JS_THREAD_STACK_SIZE; QuickJS
# takes 2 MiB, which caps a 1 GiB memory at about 450 workers), and its JS stack
# limit is half of that.
# typescript.patch runs .ts, .mts and .cts files (scripts, modules and
# Workers) through greent's strip_types import, which turns TypeScript's types
# into whitespace (src/ts.rs). The wasm therefore needs greent.
# arena-lazy.patch (JS_ARENA_LAZY=16384) has a runtime take its first 16,384
# small blocks from malloc and only then use arenas: an idle worker holds no
# half-empty arenas (about 117 KB -> 93 KB per worker), a busy one still gets
# them.
# futex-wakeup.patch has a thread wait for messages and channels on one
# 32-bit word with memory.atomic.wait32 instead of a mutex and a condition
# variable: a wake is an atomic exchange, plus a notify only when the thread
# sleeps.
# channel-handoff.patch completes a send at once when a recv() waits (as Go
# hands the value over) and gives every such send one shared fulfilled Promise.
# small-arenas.patch lets QuickJS's small-block arenas start at
# JS_ARENA_FIRST_SIZE bytes per size class (512 here, instead of 4 KiB) and
# double up to 4 KiB, so a fresh Worker does not hold a mostly empty 4 KiB
# arena for each of the 31 size classes. (256 saves a little more memory but
# starts Workers about 30% slower: more calls to malloc, whose lock all
# threads share.)
# lazy-intrinsics.patch (JS_LAZY_INTRINSICS) creates Date, RegExp, Map/Set,
# the typed arrays and WeakRef the first time their global bindings are read
# or their classes are needed (a regexp literal, a message with a typed array),
# so that a Worker that never uses them does not hold them (about 29 KB).
# web-worker.patch adds the Web Worker API, and tasks.patch go() on a pool of
# Workers (qjs:tasks) and navigator.hardwareConcurrency, and
# node-worker-threads.patch node:worker_threads, and channel.patch channels
# between threads (qjs:channel, also exported by qjs:tasks) (README.md).
# promises.patch settles QuickJS's own promises without resolving functions
# where nothing else can call them (await, Promise.resolve, then, async
# functions), and reuses an async function's resume functions between awaits.
# select.patch adds select() and trySelect() to qjs:channel, and
# deadlock.patch reports a program whose threads all wait on each other.
# fast-paths.patch passes numbers, booleans, null and undefined in messages
# without serializing them, and lets await skip the constructor lookup of a
# plain promise. channels-2.patch passes strings as their characters, frees a
# channel only its own queue holds, adds length and capacity, wakes only the
# waiters a change can help, and counts Atomics.wait in deadlock detection.
# Each worker's JS runtime allocates from its own dlmalloc mspace
# (rt-malloc.c, hooked in by rt-malloc.patch), with no lock, instead of
# wasi-libc's malloc, whose single lock thousands of starting workers wait on.
# web-apis.patch adds structuredClone, a worker's name, importScripts,
# MessageChannel/MessagePort, and the rest of node:worker_threads and
# node:process. api-more.patch frees channels that hold each other,
# adds BroadcastChannel, detaches transferred ports, and require for
# built-in modules.
# shared-struct.patch adds SharedStructType: structs in greent's shared GC
# heap that every Worker reads and writes, through the greent.ss_* imports
# (README.md), so the wasm needs greent. In quickjs.c it adds a hook that
# Atomics calls for an object that is not a typed array, and a way to get
# Atomics without creating it through its global binding.
# Without NDEBUG, QuickJS defines ENABLE_DUMPS, which checks a debug flag
# (JS_DUMP_BYTECODE_STEP) before every bytecode instruction; the build turns
# that off (asserts stay): Octane's typescript runs 9.5% fewer instructions
# and raytrace 5.4% fewer. qjs's -D (dump flags) does nothing then.
# Bytecode is dispatched with a switch (DIRECT_DISPATCH 0), which is faster
# than computed goto in wasm (docs/13).
# usage: WASI_SDK=/path/to/wasi-sdk-34.0-arm64-macos guests/quickjs/build.sh
set -eu
cd "$(dirname "$0")"
: "${WASI_SDK:?set WASI_SDK to an unpacked wasi-sdk (>= 34)}"
TAG=v0.18.0
COMMIT=d7215b0ad3fc2c562e8317fd9bca058fd4863804
if [ ! -d src ]; then
  git -c advice.detachedHead=false clone --quiet --depth 1 --branch "$TAG" https://github.com/quickjs-ng/quickjs.git src
  git -C src apply ../worker-wasi.patch ../typescript.patch ../small-arenas.patch ../lazy-intrinsics.patch ../web-worker.patch ../tasks.patch ../node-worker-threads.patch ../channel.patch ../promises.patch ../select.patch ../deadlock.patch ../fast-paths.patch ../channels-2.patch ../web-apis.patch ../rt-malloc.patch ../api-more.patch ../arena-lazy.patch ../channel-handoff.patch ../futex-wakeup.patch ../shared-struct.patch
fi
[ "$(git -C src rev-parse HEAD)" = "$COMMIT" ] || { echo "src is not quickjs-ng $TAG ($COMMIT)" >&2; exit 1; }
# wasi-libc's dlmalloc, for an mspace per worker runtime (rt-malloc.c)
DLMALLOC_COMMIT=2e6fb9d8ee0cdf9e431fbcabe8af3115de000a13 # wasi-sdk-34
if [ ! -d dlmalloc ]; then
  git -c advice.detachedHead=false clone --quiet --depth 1 --filter=blob:none --sparse --branch wasi-sdk-34 https://github.com/WebAssembly/wasi-libc.git dlmalloc
  git -C dlmalloc sparse-checkout set dlmalloc
fi
[ "$(git -C dlmalloc rev-parse HEAD)" = "$DLMALLOC_COMMIT" ] || { echo "dlmalloc is not wasi-libc wasi-sdk-34" >&2; exit 1; }
mkdir -p out
sed -e 's/^#define DIRECT_DISPATCH  1$/#define DIRECT_DISPATCH  0/' \
    -e 's|^#define ENABLE_DUMPS$|/* ENABLE_DUMPS: off (build.sh) */|' src/quickjs.c > out/quickjs-switch.c
grep -q '^#define DIRECT_DISPATCH  0$' out/quickjs-switch.c
grep -q '^/\* ENABLE_DUMPS: off (build.sh) \*/$' out/quickjs-switch.c
cd src
"$WASI_SDK/bin/clang" --target=wasm32-wasip1-threads --sysroot="$WASI_SDK/share/wasi-sysroot" -pthread -O2 \
  -D_GNU_SOURCE -D_WASI_EMULATED_PROCESS_CLOCKS -D_WASI_EMULATED_SIGNAL -DJS_THREAD_STACK_SIZE=262144 -DJS_ARENA_FIRST_SIZE=512 -DJS_ARENA_LAZY=16384 -DJS_LAZY_INTRINSICS=1 -DQJS_RT_MALLOC -I. -I../dlmalloc/dlmalloc/src \
  ../rt-malloc.c dtoa.c libregexp.c libunicode.c quickjs-libc.c qjs.c gen/repl.c gen/standalone.c ../out/quickjs-switch.c \
  -lwasi-emulated-process-clocks -lwasi-emulated-signal -Wl,-z,stack-size=2097152 \
  -Wl,--import-memory,--export-memory,--max-memory=4294967296 -o ../out/qjs.wasm
