# Running JavaScript with QuickJS (2026-12-03)

## Goal

Measure speed on something close to the final goal (running TypeScript with threads). The earlier subject, zstd, is mostly loops that read and compare memory. In a JavaScript engine, dispatching bytecodes, calling functions, allocating memory and collecting garbage weigh more.

## How it was measured

- Engine: quickjs-ng v0.18.0 (`qjs`).
- Benchmarks: Octane (chromium/octane 570ad1c). Each benchmark was joined with `base.js` into one file and run with `qjs --script`.
  - zlib uses d8's `read`, which qjs lacks, so it is left out.
  - `typescript` compiles TypeScript itself with the TypeScript compiler.
- Builds (all `-O2`):
  - Native: QuickJS's default computed-goto dispatch, and switch dispatch (`DIRECT_DISPATCH` set to 0).
  - wasm: wasm32-wasip1-threads with wasi-sdk 34's clang, run on greent with Cranelift and with LLVM (docs/12).
- Machine: Apple M5 Pro, with a high load (4 to 10). Times and cycles vary by a few percent. Instructions retired (`/usr/bin/time -l`) do not depend on load.

## Results

### Octane scores

Medians of three interleaved rounds, as ratios to native (computed goto), geometric mean of 14 benchmarks.

| | speed |
| --- | --- |
| native (computed goto) | 1.00 |
| native (switch) | 0.93 |
| greent (Cranelift) | 0.67 |
| greent (LLVM) | 0.85 |

- LLVM is 26% faster than Cranelift, more than on zstd (11%).
- `typescript` scores: native 26,906, Cranelift 19,842, LLVM 23,762.
- Most benchmarks varied by 10% or less; only code-load on LLVM varied by 42%.

### A fixed amount of work

An Octane score counts how many runs fit in a fixed time, so instructions cannot be compared. A driver that runs `typescript` exactly four times was used instead (all three runs within ±2%).

| | instructions | cycles |
| --- | --- | --- |
| native (computed goto) | 73.4 G | 16.1 G |
| native (switch) | 86.7 G | 17.2 G |
| greent (Cranelift) | 118.7 G | 22.6 G |
| greent (LLVM) | 96.9 G | 19.0 G |

## Where the gap comes from

### 1. How the guest dispatches

QuickJS uses computed goto (`goto *dispatch_table[opcode]`) unless built for `EMSCRIPTEN`, so wasm32-wasi gets it too. wasm has no computed goto, so clang puts label numbers in a table in linear memory and does a `br_table` on the number. Each dispatch reads that table once more.

Building the wasm with switch dispatch too (`DIRECT_DISPATCH` set to 0):

| | computed goto | switch |
| --- | --- | --- |
| greent (Cranelift) | 118.7 G | 108.2 G (-9%) |
| greent (LLVM) | 96.9 G | 96.1 G (-1%) |

**Build QuickJS for wasm with switch dispatch.** Cranelift gets 9% faster, and LLVM does not get slower.

### 2. LLVM against native (switch)

About 11% more instructions.

- Comparing samples per function, the difference is not in one function.
  - `JS_CallInternal` (bytecode execution): +6%.
  - Garbage collection (`JS_RunGC`, `mark_children`) is 20-30% faster in wasm, probably because 32-bit pointers make objects smaller.
  - Adding properties and allocating memory are 20-30% slower in wasm.
- The hot instructions of `JS_CallInternal`, counted by kind and weighted by samples, differ in two kinds:

| | native | LLVM |
| --- | --- | --- |
| reloads of spilled values | 1.7% | 8.2% |
| `add` of the linear memory's base | 0% | 4.6% |

- Adding the base is wasm32 itself. Pointers are 32-bit addresses, so each access first forms base + address; aarch64 has no single load of register + 32-bit register + immediate.
- The spills do not come from too few registers. Reserving one more register from LLVM changed instructions by +0.8%, two more by -0.4%. `JS_CallInternal` is a very large function, and its shape causes them.
  - Freeing x19 (which holds vmctx) by reading vmctx from the store context was therefore not done.

### 3. Against wasm2c

The same `.wasm` (wasm32-wasip1 without threads, switch dispatch) through wasm2c to C, then clang `-O2`, with a small WASI covering what qjs uses:

| | instructions |
| --- | --- |
| native (switch) | 86.8 G |
| greent (LLVM) | 96.2 G |
| wasm2c → clang `-O2` | 100.6 G |
| greent (Cranelift) | 108.4 G |

greent with LLVM runs about 4% fewer instructions than wasm2c. We take the remaining gap to native as hard to avoid while running wasm32.

### 4. Breakdown on Neoverse N2 (added 2026-12-05)

Measured on GitHub's arm64 runners (Neoverse N2) with `scripts/profile-ci.py qjs` (`typescript` four times).

| | cycles | instructions |
| --- | --- | --- |
| native (computed goto) | 32.3 G | 83.7 G |
| native (switch) | 31.0 G | 85.4 G |
| greent (Cranelift) | 37.5 G | 107.6 G |
| greent (LLVM) | 35.0 G | 97.3 G |

LLVM takes 12.8% more cycles than native (switch). The share of each instruction in `JS_CallInternal` shows the gap is a sum of small things:

- At every dispatch, the bytecode position (`pc`) is written to the stack and read back. Native clang keeps `pc` in a register.
- `add` of the linear memory's base (about 3 G instructions).

Tried without effect (measurement-only experiments, not merged):

- `-split-spill-mode=size`: with `-mcpu` set, the spill at dispatch stays, and speed does not change.
- Dropping NaN boxing (`-DJS_NAN_BOXING=0`): values become a 16-byte struct, and it is slower.

| | NaN boxing (now) | no NaN boxing |
| --- | --- | --- |
| cycles | 35.0 G | 41.8 G (+19%) |
| instructions | 97.3 G | 108.9 G (+12%) |
| L1 data cache loads | 36.3 G | 48.5 G (+34%) |
| L1 data cache misses | 267 M | 509 M |

- Values double in size, so the JS stack and arrays take more loads and stores. It also uses more C stack: without `-Wl,-z,stack-size=8388608` and `--stack-size 6M` it stops with `Maximum call stack size exceeded`.
- NaN boxing is faster on wasm32, so it stays.

Nothing like zstd's prefetching (docs/14) was found: no single fix that closes much of the gap.

## LLVM's compile time

Compiling qjs (1,575 functions) with LLVM takes about 17 s of CPU (about 1.6 s of wall time); Cranelift takes 0.7 s of CPU. Later runs use the cache.

Time per phase (summed over all functions and threads):

| phase | time |
| --- | --- |
| building LLVM IR | 0.26 s |
| target setup | 0.14 s |
| IR verification | 0.17 s |
| optimization (`default<O3>`) | 11.15 s |
| code generation | 13.78 s |

- The largest function (`JS_CallInternal`) takes 1.3-1.8 s and mostly sets the wall time.
- Most of the time is spread over many small functions. On one thread the median is 5.1 ms per function, and the smallest tenth still take 2.2 ms: each function has a large fixed cost.

### Reusing the TargetMachine (done)

A TargetMachine was created for every function, and its target setup (`TargetLoweringBase::initActions` and others) ran each time. Now each thread creates one and reuses it.

- Total on one thread: 15.4 s → 14.1 s (-8%).
- The generated code is the same.

### Lower optimization levels (not done)

| optimization | code generation | total on one thread |
| --- | --- | --- |
| O3 | Aggressive (current) | 13.9 s |
| O2 | Default | 13.0 s |
| O2 | Less | 12.8 s |
| O1 | Less | 11.0 s |

- qjs ran 96.2-96.5 G instructions at every level.
- zstd ran about 2% more instructions at O2 and O1 (10.48 G → 10.67 G).
- At most 20% less compile time, and zstd gets slower, so O3 stays.

### What is left

Cutting compile time by much needs one of:

- Tiered compilation: run Cranelift's code first, compile with LLVM in the background, and switch.
- Several functions per LLVM module, to share the per-function setup. Perhaps 15%.

Neither matters once the cache is warm.
