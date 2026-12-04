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

- Guest: `-include guests/include/greent-prefetch.h` turns `__builtin_prefetch` into a call to this import, without changing the guest's source. `guests/zstd/build.sh` also builds `out/zstd-prefetch.wasm`.
- LLVM (`crates/greent-llvm`): a direct call becomes one `llvm.prefetch` (read, highest locality) of the linear memory base plus the address. On arm64 that is the single instruction `prfm pldl1keep, [x19, w2, uxtw]`.
- Cranelift (`patches/wasmtime-greent-prefetch.patch`): Cranelift has no prefetch instruction, so a direct call compiles to nothing. `Module::is_greent_prefetch` tells whether an import is `greent.prefetch`.
- Host: a function that does nothing, used only when the import is reached through `call_indirect` or `ref.func`.
- Other runtimes can satisfy the import with a function that does nothing.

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

## What is left

- On x86_64, instructions are still 1.40 times native's (1.25 on arm64). Compare the machine code of `ZSTD_RowFindBestMatch` with native's.
- A guest has to be rebuilt with `greent-prefetch.h` to use prefetching.
