# Where zstd's gap comes from, and prefetching (2026-12-04)

## Goal

Even with LLVM, zstd `-T1` took 1.5 to 1.7 times native's cycles ("On CI runners" in docs/12), much more than the instruction ratio (1.16 to 1.29). This note finds where the extra cycles go.

## How it was measured

`scripts/profile-ci.py` runs on GitHub's runners (run `.github/workflows/bench-llvm.yml` by hand with `mode: profile`).

- `perf stat` counts cache misses, branch mispredictions and so on for each variant.
- `perf record` gives cycles and instructions per function. greent's functions are named through a perf map.
  - Built with `--features perf-map` and run with `GREENT_PERF_MAP=true`, greent writes `/tmp/perf-<pid>.map` (Wasmtime's `ProfilingStrategy::PerfMap`). Functions compiled by LLVM are listed too.
- Native zstd is also built without what wasm cannot use: without prefetching (`-DNO_PREFETCH`), without SIMD (`-DZSTD_NO_INTRINSICS`), and without either.
- The profiles, perf maps and compiled code are kept as an artifact.

The runner CPU changes from run to run. On x86_64 some runners cannot count events (Xeon 8370C, EPYC 9V74), and then there is no profile.

## Where the gap comes from

zstd `-T1` on a Neoverse N2 (one run each):

| | cycles | instructions | L1 data cache misses |
| --- | --- | --- | --- |
| native | 3.22 G | 7.44 G | 44 M |
| native, no prefetching | 4.35 G (1.35×) | 6.84 G | 123 M |
| native, no SIMD | 3.38 G (1.05×) | 7.89 G | 44 M |
| native, neither | 4.60 G (1.43×) | 7.29 G | 124 M |
| greent Cranelift | 5.73 G (1.78×) | 10.73 G | 125 M |
| greent LLVM | 5.11 G (1.59×) | 8.64 G | 124 M |

- In every variant, 93 to 96% of the cycles are in `ZSTD_RowFindBestMatch_noDict_5_6`.
- Removing prefetching from native alone brings its L1 misses to the wasm build's and makes it 1.35 times slower. zstd prefetches rows of its hash table with `PREFETCH_L1` (`__builtin_prefetch`). wasm has no prefetch instruction, so clang drops it when targeting wasm.
- SIMD accounts for only 5%.
- Of the 1.89 G cycles between native and LLVM, about 73% (1.38 G) is prefetching and SIMD being unavailable, and about 27% (0.51 G) is code generation.

## greent.prefetch

Guests can now import a prefetch hint, `greent.prefetch` (`(i32) -> ()`).

This import is greent's own extension, not part of WebAssembly or WASI. WebAssembly has no prefetch instruction: [WebAssembly/design#1364](https://github.com/WebAssembly/design/issues/1364) asked for one in 2020 and is still open, without a proposal. A guest that imports `greent.prefetch` instantiates on another runtime only if the embedder defines the import.

- Guest: `-include guests/include/greent-prefetch.h` turns `__builtin_prefetch` into a call to this import, without changing the guest's source. `guests/zstd/build.sh` also builds `out/zstd-prefetch.wasm`.
- LLVM (`crates/greent-llvm`): a direct call becomes one `llvm.prefetch` (read, highest locality) of the linear memory base plus the address. On arm64 that is the single instruction `prfm pldl1keep, [x19, w2, uxtw]`.
- Cranelift: a direct call becomes a `prefetch` instruction, the same as LLVM's (see "Prefetching with Cranelift" below; until 2026-12-08 it compiled to nothing). `Module::is_greent_prefetch` (`patches/wasmtime-greent-prefetch.patch`) tells whether an import is `greent.prefetch`.
- Host: a function that does nothing, used only when the import is reached through `call_indirect` or `ref.func`.
- Other runtimes: the embedder has to define the import, as a function that does nothing; `wasmtime run` and other CLIs refuse the module otherwise.

### Why it is safe

- Prefetch instructions (`prfm` on arm64, `prefetcht0` on x86_64) do not fault at any address, including unmapped ones. They change no register or memory, only what is in the cache. So the address is not bounds-checked.
- The address is the base plus an unsigned 32-bit integer, so it stays within 4 GiB of the base.
- `guests/wat/prefetch.wat` calls it directly and through a table with addresses inside and outside the memory (`0x7fffffff`, `-1`), and checks that nothing traps and the surrounding values are intact (`scripts/check.sh`).

## Results

Medians of seven runs (`scripts/bench-ci.py`). zstd `-T1`, cycles relative to native:

| | x86_64 (Xeon 6975P-C) | arm64 (Neoverse N2) |
| --- | --- | --- |
| Cranelift | 1.85× | 1.68× |
| LLVM | 1.70× | 1.54× |
| LLVM with prefetching | 1.38× | 1.17× |

- In time, the ratio went from 1.65 to 1.35 on x86_64 and from 1.53 to 1.18 on arm64. `-T8` shrinks about as much.
- L1 data cache misses dropped to native's (42 M).
- Instructions go up by the prefetches (8.64 G → 9.28 G on arm64, 9.52 G → 10.31 G on x86_64); native also runs 0.6 G fewer without them.
- `scripts/check.sh` passes all 176 runs on an Apple M5 Pro, both by default and with `GREENT_LLVM=true`.

## What remains on x86_64 (added 2026-12-04)

With prefetching, x86_64 still runs 1.40 times native's instructions (1.25 on arm64). Why:

- Not SIMD. Against native without SIMD on x86_64 (7.67 G instructions, 2.53 G cycles), LLVM is at 1.34× instructions and 1.33× cycles; the same comparison on arm64 gives 1.18× and 1.11×.
- On arm64 the three hot loops of the function (gathering candidates, checking a candidate's first four bytes, updating the hash table) have about native's instruction counts (18 vs 19, 12 vs 14, 34 vs 38). `profile-ci.py` gives the share of each instruction.
- On x86_64 the same loops take 15 instructions against gcc's 9, and 37 against 27. Two things add them:
  - Address arithmetic. Native folds it into one addressing mode, as in `movl (%r11,%rdx,4)` or `cmpl -0x3(%rax,%rdi)`. wasm addresses wrap at 32 bits, so the sum is computed with a 32-bit `leal` and then added to the base. arm64 zero-extends inside the addressing mode (`[x8, w9, uxtw]`), so the gap there is small.
  - Reloads from the stack inside the loops, from the number of live values.
- Tried without effect (measurement-only experiments, not merged):
  - Letting LLVM use the frame pointer and r15: zstd cycles within ±2%.
  - Register allocation options (`-regalloc=pbqp`, `-split-spill-mode=speed` and others): no improvement.
  - Dropping the `llvm.fake.use` on every load (which lets loads fold into `cmp`): no change for zstd, about 1% for QuickJS. Loads whose result is dropped would no longer be guaranteed to trap, so it is not taken.
- Folding 32-bit sums into 64-bit addressing modes changes the result of correct programs that subtract from pointers (an add that wraps, in wasm). Only adding a negative constant is safe, and that saves about one instruction in the hot loop.

Most of what remains on x86_64 comes from how wasm32 addresses work, and little of it can be removed safely in the compiler.

## Prefetching with Cranelift (2026-12-08)

`patches/wasmtime-cranelift-prefetch.patch` adds a `prefetch` instruction to Cranelift's IR: `prefetch flags, p, offset`, a hint that never traps.

- aarch64: `prfm pldl1keep` (the encodings of a 64-bit `ldr`/`ldur` with opc = 0b10), with every addressing mode a load has, such as `[x1, w0, uxtw]`.
- x86_64: `prefetcht0` (`0F 18 /1`), added to the assembler with a lone memory operand.
- riscv64, s390x and Pulley: nothing.
- The interpreter skips it, and analyses that look for a load's address skip it as well (it has the load format but no result).
- Wasmtime turns a direct call to `greent.prefetch` into `prefetch` of memory 0's base plus the zero-extended address, as LLVM does, without a bounds check: the base plus a 32-bit address stays within 4 GiB of it, and a prefetch faults at no address.
- Filetests (`isa/{aarch64,x64,riscv64,s390x}/prefetch.clif`, `runtests/prefetch.clif`) check the encodings with Capstone and run prefetches at 0, -1 and an unmapped address.

zstd at level 12 on Wasmtime's Rust sources (about 120 MB), Apple M5 Pro, medians of 9 interleaved runs, time relative to native:

| | `-T1` | `-T8` |
| --- | --- | --- |
| Cranelift | 1.42× | 1.54× |
| Cranelift with prefetching | 1.30× | 1.29× |
| LLVM | 1.26× | 1.39× |
| LLVM with prefetching | 1.18× | 1.19× |

With prefetching, Cranelift's `-T8` is faster than LLVM's without it.

The Cranelift instruction does not depend on greent: [bytecodealliance/wasmtime#13075](https://github.com/bytecodealliance/wasmtime/issues/13075) asks for a prefetch instruction in Cranelift, and a maintainer said a PR would be welcome. Only the translation of `greent.prefetch` into it is specific to greent.

## What is left

- A guest has to be rebuilt with `greent-prefetch.h` to use prefetching.
