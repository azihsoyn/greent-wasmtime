# Compiling wasm functions with LLVM (2026-12-03)

## Goal

Recover the part of the remaining gap to native compute speed that comes from the compiler.

## Where the gap comes from

zstd 1.5.7 on one thread, timed three ways:

- Input: a small harness that compresses 8 MiB of source at level 12, 8 times. It uses only a few WASI calls (`fd_write` and similar).
- Machine: Apple M5 Pro. Medians of 15 interleaved runs.
- The second and third rows run the same `.wasm`.

| | Time | Over the previous row |
| --- | --- | --- |
| Native (clang `-O2`, no SIMD intrinsics) | 470 ms | |
| The same wasm through wasm2c to C, then clang `-O2` (LLVM) | 638 ms | +36% |
| The same wasm on greent (Cranelift) | 720 ms | +13% |

- **The +36% is wasm32 itself**, and stays whatever the compiler:
  - `size_t` is 32 bits, so zstd counts match lengths 4 bytes at a time (8 natively).
  - zstd has no SIMD it can use.
  - Every access adds the linear memory's base.
  - wasm2c also relies on guard pages, so neither has bounds checks.
- **The +13% is Cranelift's.**
  - greent's mechanisms (epoch checks, preemption by signal, the shared instance) do not matter: turning them off changed nothing beyond noise.
  - Nearly all the time is user CPU time, and 84% of the wasm time is in `ZSTD_RowFindBestMatch_noDict_5_6`.

## Trying to fix Cranelift (not kept)

Comparing that function's disassembly from LLVM (through wasm2c) and from Cranelift, only Cranelift's has:

- 64-bit constants rebuilt inside loops
- redundant zero-extensions of 32-bit values (`mov w9, w9`)
- two branches per iteration
- spills and reloads inside loops

Two changes, measured in instructions retired (`/usr/bin/time -l`) and time:

| Change | Instructions | Time |
| --- | --- | --- |
| Keep constants that take more than one instruction outside loops | about the same | 2% slower |
| Stop rematerializing add-with-immediate where it is used | 4.5% fewer | 8% slower |

Both were reverted.

- Per-instruction samples put most of the time right after two loads: the `ldr` that reads a candidate's index and the `ldr` that reads the candidate's data. The function waits on cache misses.
- Constants kept outside loops take registers, which pushes other values to the stack.
- The rest of the gap comes from loop shape and register allocation. For example, wasm tests the loop exit on the value before the increment, so the old and the new value cannot share a register. LLVM rewrites the test to avoid this.
- Doing that in Cranelift means adding loop transformations and changing regalloc2.

## How it works

### In Wasmtime (`patches/wasmtime-external-compiler.patch`)

- A trait `ExternalFunctionCompiler` (wasmtime-environ).
  - It gets the body of a defined wasm function and returns `ExternalCode` or `None`.
  - `ExternalCode` holds the machine code, the offsets of `bl` instructions and their callees, and the offsets and kinds of the instructions that may trap.
  - It is set with `Config::external_function_compiler`.
- Cranelift's compiler validates each function body, then hands it to the external compiler first.
  - Validation borrows the original validator's resources. If the external compiler declines, Cranelift translates with the original validator.
  - The external compiler only sees valid bodies. (At first validation came after it, and the translator panicked on the wast suite's invalid modules.)
  - When it gets `ExternalCode`, it wraps the code in a Cranelift `CompiledFunction` with `MachBufferFinalized::from_external`.
  - Linking, the trap table and function body ranges (which preemption by signal uses) then work as for Cranelift's functions.
  - Such functions are not inlined.
- With an external compiler, wasm functions use `SystemV` (AAPCS on aarch64) instead of Cranelift's own `Tail` convention (`Tunables::external_wasm_abi`).
  - This lets LLVM's code and Cranelift's (other functions, trampolines, builtins) call each other.
- A `SystemV` `try_call` treats every register as clobbered on the exceptional edge (`get_regs_clobbered_by_call`, aarch64 and x86_64).
  - On a trap, Wasmtime skips the wasm frames back to the entry trampoline and restores no callee-saved registers.
  - `Tail` already assumed this. With `SystemV` alone, host Rust code crashed after a trap using a clobbered x19 (the trap report in `scripts/check.sh`).
- Cranelift's `SystemV` lacks things only `Tail` has.
  - No tail calls (`return_call` and others) and no stack switching (on x86_64 it panics on i128 arguments). So `Config::external_function_compiler` turns `wasm_tail_call` and `wasm_stack_switching` off; turning either back on makes `Engine::new` fail.
  - Without signals-based traps, the stack check calls a handler with its own convention. In that configuration (guest debugging included) wasm functions keep `Tail` and the external compiler is not used. LLVM declines such functions anyway.
- With Cranelift's NaN canonicalization (`enable_nan_canonicalization`) the external compiler is not used either.

### In greent (`crates/greent-llvm`)

Built with `cargo build --features llvm` (needs LLVM 23, `LLVM_SYS_231_PREFIX`) and used with `GREENT_LLVM=true`. It is off by default.

- One LLVM module per function.
  - Signature: `(callee vmctx, caller vmctx, params...) -> result`.
  - Locals and block values live in allocas; `default<O3>` (mem2reg and the rest) makes them SSA.
- Linear memory
  - The base is loaded once at function entry. Only memories that never move are supported; with `memory_may_move` the function goes to Cranelift.
  - Bounds come from guard pages as with Cranelift. An explicit check is left out under the same condition as in Cranelift's `bounds_checks.rs` (`Memory::can_elide_bounds_check`, and the reservation plus guard covering the offset).
    - At first only the reservation and guard sizes decided, and memories with small pages (custom-page-sizes, 1-byte pages) missed their checks.
  - A load whose value wasm drops is kept with `llvm.fake.use`. LLVM removes unused loads, so an out-of-bounds one did not trap (the wast `no_dce` tests). Unlike keeping it with inline asm, this still lets LLVM hoist loads out of loops.
- vmctx layouts come from `VMOffsets` and `PtrSize`.
  - Covered: globals, imported functions, tables, and `call_indirect` (with lazy initialization and the signature check).
  - Also the per-thread globals that the pinned register (x21) points to.
- Builtins are called with `bl` through the same trampolines as Cranelift's (`WasmToBuiltinTrampoline`).
  - These cover `memory.grow`, `memory.copy` and `memory.fill`, atomic wait / notify, and lazy table initialization.
- Traps
  - Explicit checks end in `udf #(0x4700 + trap number)`.
  - Every instruction of the function is in the trap table: a `udf` as its trap, any other instruction as out of bounds. This way a guard-page fault counts as a wasm trap.
- Code generation
  - Target `aarch64-unknown-linux-gnu` with the tiny code model, so constants are read with pc-relative `ldr` / `adr` and placed right after the function.
  - The host's CPU.
  - x18 and x21 reserved (`+reserve-x18,+reserve-x21`). LSE atomics, with no calls to helper functions.
  - `frame-pointer=all`, `no-builtins`, `disable-tail-calls`.
- From the ELF object it takes `.text`.
  - Referenced read-only data goes after it, and greent resolves the pc-relative relocations itself.
  - Only the calls go back in `ExternalCode`.
  - An unknown relocation or external symbol sends the function to Cranelift.
- So does IR that fails LLVM's verifier.

**Not covered**: SIMD, reference types, data and element segments (`memory.init` and others), memory64, more than one result, epoch checks (configurations that use epochs instead of signals), fuel, debugging, and targets other than aarch64 and x86_64. Cranelift compiles the functions that use them. Tail calls and stack switching cannot be used in an engine with an external compiler.

## Why it is safe

1. **The calling conventions agree**: LLVM (aarch64-linux) and Cranelift's `SystemV` both follow AAPCS (x86_64: see the section below).
   - Registers: x0-x7 and v0-v7.
   - Arguments past the registers: 8-byte stack slots.
   - Callee-saved registers: x19-x28 and d8-d15.
   - Functions with several results are not covered, since the two return aggregates differently.
2. **The pinned register is preserved**: x21 is reserved, so LLVM's code never uses it. Cranelift code and trampolines, which use x21 as the pinned register, see the same value before and after a call.
3. **Preemption by signal (docs/10) works the same way**:
   - LLVM's function bodies are in the function-range table.
   - The signal saves registers below sp, so we checked by disassembly that LLVM's code does not use memory below sp. Across zstd and the harness (about 290,000 lines), there was no load or store at a negative offset from sp apart from `stp ..., [sp, #-16]!`, which lowers sp first. aarch64-linux has no red zone.
4. **Traps**:
   - A guard-page fault lands on an instruction listed in the trap table, so Wasmtime reports it as out of bounds.
   - Explicit checks stop at a `udf` that names their trap: division by zero, out-of-range float-to-integer conversion, `unreachable`, table out of bounds, signature mismatch, stack limit, and atomic alignment.
   - Unwinding is correct thanks to the second Wasmtime change above.
   - However, a bad access caused by a bug in greent or LLVM is also reported as an out-of-bounds trap.
   - LLVM may move a load before an earlier store to another address. If that load traps, memory after the trap may lack the earlier store. Cranelift keeps the order of accesses that may trap. This has not happened in the wast suite.
5. **NaN bit patterns**: LLVM folds `x - 0.0`, `x * 1.0`, `x / 1.0` and others to `x`, so a signaling NaN comes back unquieted (the spec requires a NaN with the quiet bit set). This does not affect memory safety. Fixing it needs LLVM's strict floating-point mode, which turns off most floating-point optimizations.
6. **Frame pointers**: every function builds a frame record, so trap backtraces and Wasmtime's stack walks still follow the frames.

## What was checked

- `scripts/check.sh` (175 runs) passes in four configurations:
  - the default (Cranelift)
  - `GREENT_LLVM=true`
  - `GREENT_LLVM=true GREENT_SHARED_INSTANCE=false`
  - `GREENT_LLVM=true GREENT_ASYNC_PREEMPTION=false` (here every function goes to Cranelift)
- zstd's `-T1` and `-T8` output decompresses back to the input.
- In zstd, only two start-up functions (they use `memory.init`) go to Cranelift.
- Wasmtime fetched again with `scripts/vendor-wasmtime.sh` matches the working tree (apart from the test-data submodules).
- Wasmtime's wast (spec) suite, 1,624 tests, passes with LLVM (`scripts/wasmtime-wast-llvm.sh`), with and without the pinned register.
  - LLVM compiled 10,477 functions. The rest (SIMD, reference types, memory64, several results and so on) went to Cranelift.
  - Tests that use tail calls or stack switching run without LLVM.
  - `float_exprs.wast` fails on the NaN bit patterns above, so with LLVM it is expected to fail. Without the asserts that pass signaling NaNs, the rest of it passes.
  - The first run had 24 failures: the four causes above (validation order, `SystemV` lacking tail calls and others, removed loads, memories with small pages) and the NaN bit patterns.
- `guests/wat/preempt-registers.wat` uses v128, so Cranelift compiles it. This test therefore does not cover saving and restoring registers in LLVM's code.

## x86_64 (added 2026-12-03)

What differs from aarch64 is in `crates/greent-llvm/src/arch.rs`. Code is generated for the host's instruction set.

| | aarch64 | x86_64 |
| --- | --- | --- |
| target and code model | `aarch64-unknown-linux-gnu`, tiny | `x86_64-unknown-linux-gnu`, small (rip-relative) |
| pinned register | x21 (`+reserve-x21`; x18 reserved too) | r15 (`+reserve-r15`) |
| trap instruction | `udf #code` | `ud1 code(%rax), %eax` (written as bytes) |
| instruction starts in the trap table | every 4 bytes | found with LLVM's disassembler |
| host page size | 16 KB (macOS), 64 KB | 4 KB |

- Calling convention: System V on both. On x86_64, six integer arguments go in registers and the rest in 8-byte slots; rbx, rbp and r12-r15 are callee-saved.
- Data: x86_64 jump tables are in `.rodata`, and their entries point back into the code, so relocations in data sections are resolved too.
- Red zone: x86_64 System V has a 128-byte red zone below sp. Preemption by signal saves registers below sp, so `noredzone` keeps LLVM out of it.
- `min` / `max`: on x86_64, `llvm.minimum` / `llvm.maximum` become compares and blends that return a signaling NaN operand as it is. The result goes through `llvm.canonicalize` to quiet it (aarch64's `fmin` / `fmax` already do).

### Preemption by signal and vector registers (fixed)

- On Linux x86_64, preemption saved only the 512-byte FXSAVE area (xmm0-15). Cranelift uses nothing wider, so that was enough.
- LLVM uses ymm (256 bits) when the host has AVX2. The upper halves of a stopped green thread's ymm registers were overwritten meanwhile by other threads or glibc's `memcpy`, and the rayon guest sometimes got wrong answers.
- On Linux x86_64, the XSAVE area the kernel puts in the signal frame is now saved and restored whole, at the size `sw_reserved` gives (`extended_size`, `src/preempt.rs`).
  - With AVX-512 it is about 2.7 KB. It goes on the stopped thread's stack, which has room between wasm's limit (512 KB) and the stack's size (2 MB).
- macOS x86_64 still saves only the FXSAVE part, so LLVM does not use AVX there (`-avx`).
- aarch64 also saves only the 128-bit NEON registers. `-sve,-sve2,-sme` keeps LLVM from using SVE on CPUs that have it (Graviton3, Neoverse N2 and others).

### Constant alignment and the cache key (found by CI, fixed)

- Alignment: LLVM puts ymm constants in `.rodata.cst32`, aligned to 32 bytes, and reads them with `vmovaps`, which faults on a misaligned address. The code-and-data blob was handed to Wasmtime as 16-byte aligned only, so whenever it did not happen to land on a 32-byte boundary, the constant load faulted (`out of bounds memory access` in the guest's `dlmalloc`). The blob is now aligned to the largest alignment of the sections placed in it.
  - Rosetta does not fault on a misaligned `vmovaps`, so it passed locally. CI's x86_64 job, where nearly every guest failed, showed it.
- Cache key: LLVM generates code for the host CPU's name and features, but Wasmtime's cache key covered only Cranelift's settings, and did not change when greent-llvm's source did. `ExternalFunctionCompiler::cache_key` was added; the key now includes LLVM's version, the CPU name and features, and a hash of greent-llvm's source (`build.rs`).

### Checked on x86_64

In Docker's linux/amd64 (emulated by Rosetta on Apple Silicon), with an image that has LLVM 23 (`scripts/docker/llvm-amd64.Dockerfile`):

- `scripts/check.sh` passes by default, with `GREENT_LLVM=true`, and with `GREENT_LLVM=true GREENT_SHARED_INSTANCE=false`.
  - Before the preemption fix, the rayon guest sometimes gave wrong answers; after it, all of ten runs were right.
- wast with LLVM: 1,736 tests with the pinned register and 1,738 without, all passing.
  - Rosetta cannot reserve huge amounts of virtual memory, so `WASMTIME_TEST_NO_HOG_MEMORY=1` was set. It skips the pooling-allocator and memory-hungry tests and reserves less for linear memory (so explicit bounds checks are exercised).
  - The first run had 31 failures: NaNs from `min` / `max`, and stack switching (tests that run only on Linux x86_64).
- After the alignment fix, threads-basic (EPYC-Rome, EPYC-Milan, Cascade Lake) and rayon and stress (EPYC-Milan, Cascade Lake) pass under qemu-user with those CPU models (before it, they failed in `dlmalloc`). Each CPU gets its own cache entry.
- CI has a new `llvm` job (Linux x86_64 and arm64) that runs `check.sh` and the wast suite (without reduced reservations) on real CPUs.
- Speed was measured on CI runners, not under emulation (see "On CI runners" under Results).

## Results

zstd (143 MB of concatenated Wasmtime source, `-12`) on an Apple M5 Pro, with warm caches.

Instructions retired (`/usr/bin/time -l`, `-T1`, two runs; not affected by load):

| | native | greent (Cranelift) | greent (LLVM) |
| --- | --- | --- | --- |
| instructions retired | 7.80 G | 13.31 G | 10.45 G |

Time (medians of 11 interleaved runs, from a session with low load, about 3):

| | native | greent (Cranelift) | greent (LLVM) |
| --- | --- | --- | --- |
| `-T1` | 448 ms | 655 ms | 591 ms |
| `-T8` | 146 ms | 231 ms | 211 ms |

- The ratio to native at `-T1` went from 1.46 to 1.32.
- Fixing what the wast suite found did not change the instruction count (10.42 G → 10.43 G, five runs each).
- On the harness, LLVM's instruction count (10.57 G) is about the same as wasm2c's (10.51 G). It takes about 4% more cycles than wasm2c, which we attribute to the stack check at function entry and the frame records.
- Compilation is expensive. For zstd, Cranelift uses 0.4 s of CPU (0.06 s in parallel), LLVM 14 s of CPU (about 1.1 s in parallel). Later runs use the cache.

### On CI runners (2026-12-04)

`.github/workflows/bench-llvm.yml` (run by hand) runs `scripts/bench-ci.py`. It runs zstd (the same input, `-12`) and QuickJS (quickjs-ng v0.18.0 running Octane's typescript four times) natively and on greent (Cranelift, LLVM), seven interleaved rounds, and reports medians. Instructions and cycles are `perf stat`'s `instructions:u` and `cycles:u`. The QuickJS wasm dispatches opcodes with a switch, so it is compared with the native switch build (computed goto cannot be written in wasm).

The runners were an Intel Xeon 6975P-C (x86_64) and a Neoverse N2 (arm64), four CPUs each. Load was 1.1 to 1.7.

Cycles relative to native:

| | x86_64 Cranelift | x86_64 LLVM | arm64 Cranelift | arm64 LLVM |
| --- | --- | --- | --- | --- |
| zstd `-T1` | 1.75× | 1.59× | 1.75× | 1.56× |
| QuickJS (vs. the switch build) | 1.28× | 1.06× | 1.21× | 1.12× |

x86_64:

| | time | instructions | cycles |
| --- | --- | --- | --- |
| zstd `-T1` native | 0.67 s | 7.37 G | 2.43 G |
| zstd `-T1` Cranelift | 1.16 s | 12.02 G | 4.26 G |
| zstd `-T1` LLVM | 1.06 s | 9.52 G | 3.86 G |
| QuickJS native (goto) | 7.71 s | 84.62 G | 29.44 G |
| QuickJS native (switch) | 8.13 s | 87.85 G | 31.05 G |
| QuickJS Cranelift | 10.41 s | 124.76 G | 39.89 G |
| QuickJS LLVM | 8.56 s | 98.50 G | 32.76 G |

arm64:

| | time | instructions | cycles |
| --- | --- | --- | --- |
| zstd `-T1` native | 0.99 s | 7.44 G | 3.16 G |
| zstd `-T1` Cranelift | 1.72 s | 10.73 G | 5.53 G |
| zstd `-T1` LLVM | 1.53 s | 8.64 G | 4.92 G |
| QuickJS native (goto) | 9.67 s | 83.73 G | 32.23 G |
| QuickJS native (switch) | 9.24 s | 85.40 G | 30.84 G |
| QuickJS Cranelift | 11.12 s | 107.64 G | 37.24 G |
| QuickJS LLVM | 10.30 s | 97.30 G | 34.48 G |

- On x86_64 too, LLVM is faster than Cranelift for both guests. For QuickJS it is within 1.06× of the native switch build.
- Cranelift executes more instructions on x86_64 (1.42× native for QuickJS, against 1.26× on arm64), so LLVM gains more there.
- For zstd, the cycle ratio (1.59× with LLVM) is larger than the instruction ratio (1.29×): each instruction takes more cycles. This has not been investigated yet.
- Both runners show a larger gap than the M5 Pro (1.32× in time at `-T1`).
- `-T8` was also measured, but the runners have only four CPUs, so it does not show parallel scaling.

## What is left

- The gap to wasm2c (about 4%).
- More than one result, and SIMD.
- Quieting signaling NaNs (if it becomes necessary).

## The guest memory at a fixed address (`GREENT_FIXED_MEMORY=true`, 2026-12-06)

In QuickJS's interpreter loop (LLVM), `pc` lives in a stack slot: every bytecode dispatch loads it, adds one and stores it back, where native code keeps it in a register. LLVM's code has two callee-saved registers fewer than native code: x21 (the pinned register) and the linear memory base. With `GREENT_FIXED_MEMORY=true` (with `GREENT_LLVM=true`):

- greent asks the kernel to place the guest's shared memory at 0x2000_0000_0000 (`SharedMemory::new_with_address_hint`, `patches/wasmtime-fixed-memory.patch`: a hint to the reservation's `mmap`, not `MAP_FIXED`). The reservation starts with a guard region, so greent asks again that much lower. If the memory is not there, greent stops with an error.
- LLVM's code uses that address as a constant for the imported shared memory instead of loading the base from the vmctx (`greent_llvm::FIXED_MEMORY_BASE`). The cache keeps this code apart (`ModuleVersionStrategy::Custom`).

Apple M5 Pro, one worker, three runs:

| | base loaded | base constant |
| --- | --- | --- |
| raytrace ×40 | 1.03-1.04 s, 24.35 G instructions | 1.00-1.01 s, 24.29 G |
| Octane typescript ×4 | 4.07-4.14 s, 86.93 G | 4.04-4.10 s, 86.64 G |

LLVM still keeps the constant in a register (it is used everywhere), so `pc` stays in its stack slot; the gain is the base load at function entry and a little scheduling. Building addresses as `base | addr` (one bit set, an `orr` immediate on aarch64) so that no register holds the base made code 13% longer: a pointer made from an integer hides where it points from LLVM's alias analysis. It stays off by default.

## Large br_tables as an indirect branch (2026-12-06)

A CI profile of QuickJS's raytrace put the bytecode dispatch at about 27% of `JS_CallInternal`'s cycles under LLVM, against about 10% natively: `pc` lived in a stack slot (loaded, incremented and stored back at every dispatch), the jump table's address was rebuilt, and an out-of-range check branched. Raising LLVM's tail-duplication limits did nothing for a switch: LLVM does not copy a block that ends in a jump-table branch.

- A `br_table` with 32 or more targets now becomes, as clang makes a computed goto: a table of each target's offset from the function's start (a difference within `.text`, so a constant with no relocation), a `umin` instead of the range check, and an `indirectbr`. The function has hidden visibility, so its own address is taken pc-relative rather than through the GOT.
- `-tail-dup-pred-size=1000 -tail-dup-succ-size=1000` (LLVM's defaults are 16) let LLVM copy that dispatch into each handler: `JS_CallInternal` ends up with 288 indirect branches instead of one.
- `pc` stays in a register in the dispatch now.
- `GREENT_LLVM_INDIRECTBR=false` keeps the switch; `GREENT_LLVM_ARGS` replaces the LLVM options (for experiments).

Apple M5 Pro, one worker:

| | switch (before) | indirect branch, duplicated | native switch / goto |
| --- | --- | --- | --- |
| Octane typescript ×4 | 4.08-4.12 s, 87.0 G instructions | 3.91 s, 83.4 G | 3.78 / 3.64 s |
| raytrace ×40 | 1.05-1.06 s, 25.0 G | 1.00-1.03 s, 24.5 G | 0.77 / 0.75 s |

- Compiling QuickJS takes 4.8 s instead of 1.6 s on the first run (later runs use the cache), and its code is 2% larger. zstd's code is unchanged.
- Tried without gain: `-regalloc=pbqp` / `basic` (5-7% slower), `-enable-misched=false`, `-split-spill-mode=speed`, and an indirect branch with `-tail-dup-indirect-size=40` (fewer gains than the default).

## Threaded dispatch in Cranelift (experiment, 2026-12-06)

The same idea for greent's default backend, behind `GREENT_CRANELIFT_THREADED` (off by default; `patches/wasmtime-threaded-dispatch.patch`):

Since 2026-12-18 only `=post-shared` is left, on by default on aarch64 (`GREENT_CRANELIFT_THREADED=0` turns it off). Measured after the register allocation change, turning it off costs 24% more cycles on wat-bytecode-interp and 3.2% on QuickJS's typescript. What follows is the record of the three variants there were.

- `=1`: copy the dispatch block into each predecessor in CLIF, before register allocation, with SSA repair. Correct, but much slower: QuickJS's dispatch carries 27 values, each handler becomes a merge of about 218 edges, regalloc2 stops coalescing past 200 live ranges, and every edge gets 3-8 moves. Raytrace +16% instructions, typescript +28%, code twice as large. Raising regalloc2's limit still left +9% / +16%.
- `=post` (aarch64): at emission, after register allocation, emit a copy of the dispatch block (with its allocations) in place of each `b dispatch`. No moves are added; all 397 handlers of `JS_CallInternal` get their own dispatch.
- `=post-shared` (aarch64): the same, with the copies sharing one jump table (an `adr` to a table already emitted less than 1 MiB back).

Apple M5 Pro, one worker, Cranelift:

| | off | post | post-shared |
| --- | --- | --- | --- |
| raytrace ×40, instructions | 28.23 G | 28.03 G (-0.7%) | 28.01 G (-0.8%) |
| raytrace ×40, time | 1.15-1.17 s | 1.13-1.15 s | 1.13-1.15 s |
| typescript ×4, instructions | 100.20 G | 98.92 G (-1.3%) | 98.85 G (-1.3%) |
| typescript ×4, time | 4.43-4.48 s | 4.35-4.42 s | 4.35-4.43 s |
| code size | 3.02 MB | 3.57 MB (+18%) | 3.11 MB (+2.7%) |

- The gain is only the one `b` per bytecode. Unlike LLVM (-3-5%), the copied dispatch keeps Cranelift's extra work: a constant stored to the stack and addresses computed whether the handler needs them or not.
- Left off by default: about 1% for a 1,000-line patch to Cranelift's emission, on aarch64 only. `scripts/wasmtime-wast.sh` was not run with it on.

### On x86_64 too (2026-12-19)

The same change now works on x86_64, also on by default. QuickJS's interpreter function goes from 9 indirect jumps to 419 and grows by 20% (the whole module by 2%).

Increase in time with it off (+ means it helps; CI runners, mean over eight code positions, then mean ± standard error over the runners):

| | x86_64 (12 runners) | arm64 (4 runners) |
| --- | ---: | ---: |
| wat-bytecode-interp | +45.69% ±8.56 | +26.95% ±5.51 |
| starlingmonkey-markdown | +4.45% ±0.95 | +0.86% ±0.26 |
| shootout-switch | +3.51% ±0.64 | +0.52% ±0.76 |
| rust-wasmprinter | +2.24% ±0.73 | −0.02% ±0.04 |
| QuickJS typescript | +1.12% ±0.44 | +1.21% ±0.03 |
| QuickJS raytrace | +0.11% ±0.28 | +0.48% ±0.02 |
| mean of Sightglass's 29 programs | +2.06% ±0.32 | +0.97% ±0.21 |
| the same settings against themselves | +0.16% ±0.08 | −0.03% ±0.04 |

- It depends on the CPU. wat-bytecode-interp gains 18–21% on an AMD EPYC 9V74, 42–49% on Intel Xeons (6975P-C, 8573C) and 132% on an EPYC 7763 (one runner). QuickJS's typescript gains 2–4% on the two EPYCs and between −0.6% and +0.9% elsewhere.
- No program got clearly slower. The largest loss, ocaml-raytrace (−0.63% ±0.29 on x86_64), is noise: none of its functions changes size.
- `isa/x64/threaded-dispatch.clif` (in the patch) checks the copies, and `tests/threaded_dispatch.rs` that every opcode reaches its handler.

## Loop rotation (2026-12-19)

`patches/wasmtime-loop-rotate.patch`, `GREENT_CRANELIFT_LOOP_ROTATE` (`=0` turns it off). Cranelift often lays a loop out as a conditional exit, the rest, then an unconditional jump to the header, so every iteration runs one jump too many. As the machine code is emitted, the loop's blocks are rotated so that a block with a conditional exit comes last, and the old last block falls through to the header. Only the emission order changes, after register allocation.

In zstd's hottest function the unconditional jumps backward go from 8 to 0 (from 1,868 to 302 in the whole module).

Increase in time with it off (+ means it helps; CI runners, mean over 16 code positions, then mean ± standard error over the runners):

| | x86_64 (12 runners) | same settings | arm64 (4 runners) | same settings |
| --- | ---: | ---: | ---: | ---: |
| libsodium-hash3 | +4.59% ±1.13 | +2.41% | +8.84% ±0.07 | −0.07% |
| gcc-loops | +5.01% ±0.87 | +0.66% | +1.83% ±0.09 | +0.08% |
| rust-json | +3.31% ±0.92 | +2.57% | +0.94% ±0.21 | +0.03% |
| shootout-sieve | +6.14% ±1.90 | +0.57% | −4.08% ±0.58 | +0.33% |
| hex-simd | +1.25% ±0.41 | +0.16% | −0.77% ±0.07 | +0.10% |
| zstd -T1 | +0.08% ±0.42 | +0.18% | +0.83% ±0.46 | +0.48% |
| QuickJS typescript | −0.15% ±0.13 | −0.06% | +0.16% ±0.03 | +0.01% |
| QuickJS raytrace | +0.05% ±0.14 | −0.06% | −0.01% ±0.02 | +0.02% |
| mean of Sightglass's 29 programs | +1.36% ±0.22 | +0.96% | +0.33% ±0.04 | −0.01% |

- On x86_64 the same settings against themselves already differ by about 1% on average, so the effect on the mean is about 0.4%.
- Loops with more than four jumps back are left alone. In an interpreter's loop only one of them would go while all the blocks move, which made QuickJS 0.3–0.4% slower on x86_64. With the limit, typescript is still 0.5–1.0% slower on the four Intel runners.
- sieve gets 4% slower on arm64, whatever the code position. The reason is not known.

## Keeping and-not (2026-12-19)

`patches/wasmtime-and-not.patch`, `GREENT_CRANELIFT_AND_NOT` (`=0` turns it off). Cranelift has a rule that rewrites `(~x & y) ^ z` to `(x & y) ^ (z ^ y)`. The number of operations stays the same, but `~x & y` is one instruction, `bic` on arm64 and `andn` (BMI1) on x86_64, so the result takes one more, and one more use of `y`. The rewrite is no longer done.

Keccak's χ step has this shape. `keccak_core` goes from 10,028 to 7,334 instructions and from 3,891 to 2,748 stack accesses on x86_64, and from 6,224 to 5,107 and 1,834 to 1,456 on arm64.

Increase in time with it off (+ means it helps; CI runners, mean over 16 code positions, then mean ± standard error over the runners):

| | x86_64 (12 runners) | same settings | arm64 (4 runners) | same settings |
| --- | ---: | ---: | ---: | ---: |
| shootout-keccak | +39.66% ±2.28 | +1.37% | +21.20% ±0.41 | −0.07% |
| libsodium-siphashx24 | −0.07% ±0.64 | −0.30% | +0.01% ±0.04 | +0.10% |
| rust-json | +0.50% ±0.74 | +0.09% | −0.07% ±0.13 | +0.15% |
| zstd -T1 | +0.10% ±0.19 | +0.03% | +0.40% ±0.52 | +0.17% |
| QuickJS typescript | +0.07% ±0.14 | +0.17% | −0.14% ±0.05 | −0.06% |
| QuickJS raytrace | +0.02% ±0.13 | +0.14% | −0.00% ±0.02 | −0.02% |
| mean of Sightglass's 29 programs | +1.89% ±0.20 | +0.64% | +0.76% ±0.05 | +0.09% |

- Nearly all of the effect on the mean is keccak's. No other program changes by more than the noise.
- x86_64 without BMI1 was not measured.

## Addresses of GC array elements (2026-12-20)

`patches/wasmtime-gc-array-addr.patch`, `GREENT_CRANELIFT_ARRAY_ADDR` (`=0` turns it off). For each access to an array's element, Wasmtime compares the index with the length, then computes the size of the whole array (`element size × length + header`), checking for overflow, to find the element. When the GC heap's reservation and guard cover every 32-bit index, no index can leave them. The size and its checks are then dropped, and the element's place is computed with wrapping 32-bit arithmetic. The index is still compared with the length.

Increase in time with it off (+ means it helps; CI runners, mean over 16 code positions, then mean ± standard error over the runners):

| | x86_64 (12 runners) | same settings | arm64 (4 runners) | same settings |
| --- | ---: | ---: | ---: | ---: |
| ocaml-raytrace | +48.47% ±1.47 | +2.97% | +36.92% ±1.85 | +0.05% |
| java-navier-stokes | +23.58% ±1.64 | +0.56% | +14.44% ±0.53 | +0.01% |
| dart-deltablue | +9.17% ±0.54 | +3.13% | +8.63% ±0.67 | +0.09% |
| kotlin-richards | +4.00% ±0.58 | +1.30% | +4.44% ±0.33 | +0.02% |
| splay | +1.00% ±0.32 | +0.40% | +1.16% ±0.43 | +0.57% |
| hoot-earley-boyer | +0.53% ±0.27 | −0.04% | +0.80% ±0.09 | +0.09% |
| starlingmonkey-markdown | −1.97% ±1.06 | +0.25% | +0.03% ±0.03 | +0.16% |
| zstd -T1 | −0.12% ±0.14 | −0.03% | −0.22% ±0.31 | +0.19% |
| QuickJS typescript | −0.01% ±0.10 | −0.01% | −0.05% ±0.03 | −0.05% |
| QuickJS raytrace | +0.10% ±0.08 | +0.12% | +0.05% ±0.03 | −0.00% |
| mean of Sightglass's 29 programs | +3.25% ±0.15 | +1.16% | +2.28% ±0.06 | −0.01% |

- It only helps programs that use GC arrays. Other code does not change.
- A corrupt array length is no longer detected here. An access that uses one still stays within the GC heap's reservation and guard.

## Inlining one level of recursion (2026-12-20)

`patches/wasmtime-inline-self.patch`, `GREENT_CRANELIFT_INLINE_SELF` (`=0` turns it off). Wasmtime's inliner skips recursive calls, and a small recursive function spends much of its time entering and leaving itself. After the normal inlining, a function of at most 100 CLIF instructions with at most four calls of itself now has those calls inlined, one level deep. This only applies where calls within a module are inlined, which greent does for modules that define GC types (`GREENT_INLINING_GC`).

Increase in time with it off (+ means it helps; CI runners, mean over 16 code positions, then mean ± standard error over the runners):

| | x86_64 (12 runners) | same settings | arm64 (4 runners) | same settings |
| --- | ---: | ---: | ---: | ---: |
| fib (greent-tsc) | +66.92% ±6.09 | −0.05% | +45.65% ±0.21 | +0.01% |
| Richards (greent-tsc) | +0.02% ±0.03 | +0.04% | +0.11% ±0.11 | +0.11% |
| QuickJS typescript | −0.12% ±0.12 | −0.05% | −0.01% ±0.03 | −0.08% |
| QuickJS raytrace | +0.07% ±0.09 | −0.03% | −0.06% ±0.02 | −0.01% |
| zstd -T1 | +0.02% ±0.18 | +0.05% | −0.14% ±0.31 | +0.44% |
| mean of Sightglass's 29 programs | +0.56% ±0.16 | +0.47% | +0.00% ±0.06 | +0.01% |

- Sightglass was measured with inlining on in every module. QuickJS and zstd run with greent's usual settings, which do not inline in them.
- No Sightglass program's code grows by more than 0.4%. Compile time was not measured.
- The wast suite ran without inlining. With `GREENT_WAST_PINNED` it now inlines in every module.

## Inlining large functions only in loops (2027-01-01)

`patches/wasmtime-inline-outside-loops.patch`, `GREENT_CRANELIFT_INLINE_MAX` (default 600, `=0` for no limit). Where calls within a module are inlined (`GREENT_INLINING_GC`), Wasmtime's inliner took every callee until the caller reached 2,000 CLIF instructions. Each function of a large TypeScript program grew that far, and compiling it took about ten times the CPU time of compiling without inlining. Outside loops, a callee of more than 600 CLIF instructions now stays a call. Calls in loops are inlined as before.

Change in time and memory (GitHub's runners: three with Neoverse N2, two with V3, one of each of five x86_64 CPUs; no cache, 5 runs each, medians):

| | Neoverse V3 | Neoverse N2 | x86_64 |
| --- | ---: | ---: | ---: |
| first run of 7 programs | −45% | −46% | −44 to −47% |
| of these, the largest (1.6 MB) | −74% | −72% | −72 to −76% |
| peak memory of the 7 | −25% | −25% | −25 to −27% |
| running: mean of 13 kernels | −2.9% | −3.0% | −0.8 to −2.1% |
| running: `richards` | +3.6% | +2.8% | +2.7 to +12.9% |
| running: a parser | +1.3% | +0.1% | +1.6 to +6.4% |

- On an EPYC 7763 the largest program's first run goes from 16.0 s to 3.9 s. Later runs take the code from the cache.
- Limits of 200 and 400 made the first run shorter still (by 53-57% and 49-53% on average), but the 13 kernels ran up to 0.3% and 2.5% slower on average.
- Lost: a large function called outside loops keeps its call, which is what slows `richards` and the parser.

## Starting on quickly compiled code (2027-01-02)

`patches/wasmtime-quick-start.patch`, `src/hot.rs`, `Options::quick_start`, `GREENT_QUICK_START` (`=false` turns it off; on by default in the CLI only). Inlining is most of the time it takes to compile a large TypeScript program, and a program runs few of its functions for long. Without cached code, a module that defines GC types and has at least 64 KiB now starts on code with little inlining. While it runs, the functions it spends its time in are compiled as usual, and the program goes on in them.

- `Module::new_quick` inlines only into functions that are called once, and there only what they call in loops, because such a function doesn't get to other code. Each function's first instruction can be replaced by a jump.
- A thread interrupts the running threads with `SIGVTALRM` every millisecond (every 5 and then 50 ms once nothing new turns up) and reads the pc and three callers from the frame pointers. A function in two samples is hot.
- `Module::new_part` compiles the hot functions, which takes tens of milliseconds. Of the other functions it has only jumps to the quick code. `Module::continue_in` then puts a jump at the start of each hot function in the quick code. Calls in progress end in the code they are in. This is done up to 40 times.
- The quick code and its parts are in one reserved range of 96 MiB, so that Arm's branch reaches from one to the other.
- Such a run puts nothing into the cache. The CLI starts a process of low priority that compiles the usual code when the run has ended (one at a time). Embedders call `Program::compile_for_next_run`.

First run without cached code (GitHub's runners: 4 arm64, 4 x86_64; medians of 9 rounds each, then over the runners):

| | arm64 before | arm64 after | x86_64 before | x86_64 after |
| --- | ---: | ---: | ---: | ---: |
| large, ends at once (`ts-flow-323`) | 2,228 ms | 1,061 ms | 2,607 ms | 1,175 ms |
| large, short computation | 1,340 ms | 913 ms | 1,420 ms | 877 ms |
| large, medium computation | 2,273 ms | 1,867 ms | 2,052 ms | 1,580 ms |
| large, long computation | 4,977 ms | 4,567 ms | 3,963 ms | 3,624 ms |
| large, four threads | 1,493 ms | 1,020 ms | 1,694 ms | 1,077 ms |
| 12 kernels | 2,635 ms | 2,523 ms | 2,670 ms | 2,534 ms |

- CPU time of the large programs is 20 to 57% lower, and peak memory 14 to 36%. The process that compiles for the next run is not counted.
- Nine programs, most of them below 64 KiB, take the same time as before, within 2%.
- Compiling everything in the background instead, and switching once, was slower than before on x86_64 for programs that run for some seconds: the compilation took CPU time from the program, or ended too late.
- The 848 test programs were run with every function in a random part, switched at random moments (about 10,000 runs in which it switched). One run failed, of `threads-program-53`, which fails the same way in about 1% of runs without this.

## Extensions nobody needs, and computations kept before a check (2027-01-02)

`patches/cranelift-low-bits.patch`. Both came from SHA-256 written in Ayu, which computes modulo 2^32 in `i64` and has a bounds check in each of the 16 rounds of its loop.

- `GREENT_CRANELIFT_LOW_BITS` (`=0` turns it off): an extension from 32 bits, or a mask with `0xffffffff`, is left out when nothing uses the upper 32 bits of the result. `low_bits.rs` finds that by going back from the uses through additions, logical operations, shifts to the left, `select` and block parameters. 71 of the 106 such instructions of the SHA-256 are gone.
- `GREENT_CRANELIFT_KEEP_PLACE` (`=0` turns it off): Cranelift's egraph pass computes a value right before the first instruction with an effect that needs it. In the SHA-256 that put all 16 rounds after the last load, so that 16 constants that were loaded for them were live at once. A value that is needed after a check whose other way traps is now computed before the check, if the program did so (`egraph/place.rs`). A round reads the stack twice instead of about 16 times.

Change in time (GitHub's runners: 1 N2, 2 V3, 4 x86_64):

| | Neoverse N2 | Neoverse V3 | x86_64 |
| --- | ---: | ---: | ---: |
| SHA-256, message words in locals | −9.2% | −13.6% | −3.5 to −8.2% |
| SHA-256, message words in an array | −10.4% | −4.5 to −4.6% | −2.6 to −4.3% |
| mean of Sightglass's 29 programs | −0.0% | −0.0 to −0.1% | −0.1 to +0.2% |

- No other program changes by more than two runs of the same code differ on that runner (up to 10% on x86_64, 1.5% on most arm64 programs).
- Lost: compiling takes 1 to 2% longer on arm64, and up to 2% longer on x86_64.

## Folding rotates and right shifts into logical instructions on arm64 (2026-12-20)

`patches/wasmtime-shift-logic.patch`, `GREENT_CRANELIFT_SHIFT_LOGIC` (`=0` turns it off). arm64's `and`, `orr`, `eor`, `bic`, `orn` and `eon` can shift or rotate their second operand. Cranelift only folded left shifts by a constant. Rotates and right shifts by a constant are now folded too when a single operand uses the result. That count ignores how often the using instruction's own result is used (`ValueUseState` counts an operand as used several times when the instruction using it is). siphash's hottest loop goes from 34 to 26 instructions.

Increase in time with it off (+ means it helps; 8 arm64 CI runners, mean over 16 code positions, then mean ± standard error over the runners):

| | arm64 | same settings |
| --- | ---: | ---: |
| libsodium siphashx24 | +14.57% ±0.24 | +0.04% |
| libsodium hash3 | +4.72% ±0.15 | −0.05% |
| hashset | +2.64% ±0.49 | −0.38% |
| QuickJS typescript | +0.03% ±0.05 | +0.02% |
| QuickJS raytrace | −0.05% ±0.02 | +0.02% |
| zstd -T1 | −0.22% ±0.23 | −0.06% |
| mean of Sightglass's 29 programs | +0.76% ±0.03 | −0.03% |

- None of the 32 programs gets slower by more than 0.5%.
- Code size falls by 0.3% for Sightglass's siphash and hash3 and hardly changes for the rest. Register allocation changes with it, and some functions grow, by at most 136 bytes. Compile time was not measured.

## Turning the negation of a floating-point compare into one compare (2026-12-20)

`patches/wasmtime-fcmp-not.patch`, `GREENT_CRANELIFT_FCMP_NOT` (`=0` turns it off). Wasm has no floating-point compare for "not (a < b)", so compilers emit `f64.lt; i32.eqz`. Cranelift put the result of the compare in a register and compared that with 0. It is now one compare with the opposite condition, as integer compares already were. The opposite condition is the one that is true for NaN (`uge` for `lt`), so the answer does not change.

Increase in time with it off (+ means it helps; CI runners, mean over 16 code positions, then mean ± standard error over the runners):

| | x86_64 (12 runners) | same settings | arm64 (4 runners) | same settings |
| --- | ---: | ---: | ---: | ---: |
| shootout heapsort | +6.09% ±0.71 | +0.47% | +4.82% ±0.12 | +0.02% |
| QuickJS typescript | +0.03% ±0.06 | −0.10% | −0.02% ±0.14 | +0.23% |
| QuickJS raytrace | −0.07% ±0.08 | +0.03% | −0.13% ±0.04 | −0.04% |
| zstd -T1 | +0.18% ±0.19 | +0.01% | +0.43% ±0.74 | +0.28% |
| mean of Sightglass's 29 programs | +1.00% ±0.23 | +0.90% | +0.23% ±0.03 | +0.03% |

- On the x86_64 runners the same settings differ by about 2% on some programs. Apart from heapsort, no program clearly changes by more than that.
- No program's code size changes by more than 0.2%. Register allocation changes with it, and some functions grow, by at most 352 bytes. Compile time was not measured.

## Adding a 24-bit constant in two halves (arm64, 2026-12-20)

`patches/wasmtime-add-imm24.patch`, `GREENT_CRANELIFT_ADD_IMM24` (`=0` turns it off). Indexing a static array in Wasm adds a fairly large constant to the index. An arm64 add can hold a constant of 12 bits, optionally shifted by 12, so Cranelift put the constant in a register with two instructions and then added it. Adding the upper and the lower 12 bits separately is one instruction less and leaves a register free. A constant whose negation fits in 24 bits is subtracted in the same way.

However, two adds instead of one then wait for the other operand. Splitting everywhere made gcc-loops faster but rust-json slower (turning it off changed its time by −1.61% ±0.25); the functions it changed include ones that index a table with a byte just loaded. So the constant is only split when the other operand is a block parameter, such as a loop's index.

Increase in time with it off (+ means it helps; 8 arm64 CI runners, mean over 16 code positions, then mean ± standard error over the runners):

| | arm64 | same settings |
| --- | ---: | ---: |
| gcc-loops | +10.94% ±0.13 | −0.07% |
| rust-json | −0.00% ±0.26 | −0.23% |
| QuickJS typescript | +0.04% ±0.07 | +0.00% |
| QuickJS raytrace | −0.08% ±0.01 | +0.00% |
| zstd -T1 | +0.26% ±0.27 | −0.12% |
| mean of Sightglass's 29 programs | +0.40% ±0.02 | −0.01% |

- None of the 32 programs gets slower by more than 0.1%.
- Code size falls by 0.3% for Sightglass's gcc-loops, and no program grows as a whole. Two functions of tinygo-regex grow, by at most 28 bytes. Compile time was not measured.

## Using spilled values without reloading them (2026-12-20)

`patches/wasmtime-spill-operands.patch`. When registers run out, values are spilled to the stack. Cranelift reloaded a spilled value into a free register for every use. Two things change:

- **x86_64: read it straight from the stack** (`GREENT_CRANELIFT_SPILL_OPERANDS=0` turns it off). Many x86_64 instructions can read one input from memory. The register allocator is told that an integer input that is only read may be in a register or on the stack, and a value that stays spilled is read by the instruction itself, as in `xorq 0x8(%rsp), %rax`. `bt` with its bit index in a register is left out, since it means something else on memory.
- **Every architecture: use a register that still holds the value** (`GREENT_CRANELIFT_RELOAD_COPY=0` turns it off). A slot is sometimes read right after it was written, so within a block Cranelift tracks which registers hold the same value as which slot.

Increase in time with them off (+ means they help; 12 x86_64 CI runners, mean over 16 code positions, then mean ± standard error over the runners, against the mean of two measurements with them on; QuickJS, zstd and Sightglass's mean are from [a run of everything](https://github.com/azihsoyn/greent-wasmtime/actions/runs/50574094384), the rest from [a run](https://github.com/azihsoyn/greent-wasmtime/actions/runs/50581813588) of four programs with three times the repetitions):

| | both off | same settings |
| --- | ---: | ---: |
| keccak, Xeon 8573C (3 runners) | +142.6% ±0.4 | −1.0% |
| keccak, EPYC 7763 (4 runners) | +13.6% ±0.2 | −0.4% |
| keccak, other CPUs (5 runners) | +16.3% ±0.7 | −0.2% |
| tinygo-regex | +3.6% ±0.5 | −0.1% |
| xchacha20, EPYC 7763 (4 runners) | **−5.0% ±0.5** | +0.8% |
| xchacha20, other CPUs (8 runners) | −0.0% ±0.4 | −0.2% |
| hashset | +0.4% ±0.2 | +0.9% |
| QuickJS typescript | +0.76% ±0.12 | +0.08% |
| QuickJS raytrace | +0.87% ±0.09 | −0.04% |
| zstd -T1 | −0.30% ±0.29 | +0.27% |
| mean of Sightglass's 29 programs | +0.83% ±0.30 | +0.16% |

- **xchacha20 gets about 5% slower on the EPYC 7763 (Zen 3).** Most of that went away when only 8-byte instructions read the stack directly. Spills are written as 8 bytes, and reading 4 of them back seems to be slow on this CPU; what happens inside it was not checked. Limiting the change to 8 bytes costs tinygo-regex about 2%, so the width is not considered.
- On arm64 reading the stack directly does not apply. Reusing registers changes dotnet-raytracer by 0.8% and the mean of Sightglass's 29 programs by 0.03% ±0.01 (4 runners).
- On x86_64 code size falls by 7.0% for keccak, 4.7% for tinygo-regex and 2.4% for gcc-loops, and no program grows as a whole. 381 of 33,030 functions grow, by at most 568 bytes (in starlingmonkey).
- Compiling takes 0.7 to 5.1% fewer instructions on x86_64 (keccak, tinygo-regex, rust-json, gcc-loops), and the same on arm64.

## Calls through function tables that never change (2026-12-20)

`patches/wasmtime-static-table.patch`. `call_indirect` loads the function's description (`VMFuncRef`) from the table, checks its type, and loads the code's address and the callee's vmctx from it. The callee then loads the memory's base address from its vmctx. So the callee could not touch memory before the table, the description, the vmctx and the base address had been loaded one after another. In a program that calls one small function after another, that wait is a large part of the time (nearly 40% in richards below).

This is skipped for a table that meets all of these conditions (`GREENT_CRANELIFT_STATIC_TABLE=0` turns it off; it applies to the LLVM path too):

- It is defined in the same module and not exported.
- No function of the module uses `table.set`, `table.grow`, `table.fill`, `table.copy` or `table.init` on it.
- Its whole contents are known at compile time.
- It holds no imported function.

Functions in such a table run in the caller's own instance, so the caller passes its own vmctx instead of loading one. If all of them have the same type, the type is not checked either. The checks for the bounds and for null stay.

Sightglass's default suite of 29 programs, on 4 arm64 and 6 x86_64 GitHub runners, over 4 code positions. Change in run time (%, ± is the standard error over the runners):

| | arm64 Cranelift | arm64 LLVM | x86_64 Cranelift | x86_64 LLVM |
| --- | ---: | ---: | ---: | ---: |
| richards | −39.7 ± 4.1 | −38.5 ± 3.0 | −36.8 ± 1.9 | −37.6 ± 0.8 |
| rust-wasmprinter | −12.9 ± 1.9 | −11.9 ± 2.3 | −13.4 ± 0.9 | −14.6 ± 1.6 |
| dart-deltablue | −4.9 ± 0.8 | −4.9 ± 0.7 | −7.1 ± 0.4 | −6.7 ± 0.5 |
| libsodium-keygen | −2.0 ± 0.4 | −1.6 ± 0.2 | −5.0 ± 1.7 | −4.3 ± 2.1 |
| mean of 29 | −2.42 ± 0.22 | −2.46 ± 0.22 | −2.41 ± 0.21 | −2.70 ± 0.29 |

- The LLVM means are over 27 programs, without the two that use tail calls, which the program used for this measurement does not enable with LLVM.
- Two runs of the same setting differ by −0.04% on arm64 and +0.07% on x86_64 with Cranelift.
- Cranelift's code size changes by −0.07% on average on x86_64 and −0.03% on arm64. The change in compile time cannot be told from the difference between two runs of the same setting (up to 0.8%).
- heapsort came out 2.7 ± 0.7% slower with LLVM on x86_64, but 0.2 ± 0.1% in the run before, so this did not reproduce.

Comparing the index and calling directly when at most 4 functions have the type was measured too. richards went from 0.602 to 0.584 of the time on arm64 and from 0.634 to 0.654 on x86_64, and the mean from 0.976 to 0.974 and 0.979, so there was hardly a difference. The code grows by 0.6% to 0.7% on average, so this was left out.

## Storing a constant 0 (arm64, 2026-12-20)

`patches/wasmtime-store-zero.patch`. arm64 has a register that always reads as 0 (`wzr`, `xzr`). Cranelift still put a constant 0 into another register before storing it. It is now stored from `wzr` (`GREENT_CRANELIFT_STORE_ZERO=0` turns this off). The innermost loop of Sightglass's sieve goes from 7 instructions to 6.

Sightglass's default suite of 29 programs, on 8 arm64 GitHub runners, over 8 code positions. Change in run time (%, ± is the standard error over the runners):

| | arm64 |
| --- | ---: |
| sieve | −9.91 ± 0.12 |
| richards | −0.52 ± 0.04 |
| hashset | −0.40 ± 0.03 |
| heapsort | −0.22 ± 0.03 |
| switch | +1.58 ± 0.41 |
| mean of 29 | −0.38 ± 0.04 |

- Every program not in the table changed by less than 0.6%. Two runs of the same setting differ by +0.01% on average, and by +0.42 ± 0.32% on switch.
- switch is a short program that ends after 0.3 ms. Why it gets slower was not looked into.
- The code is 0.31% smaller on average.

Comparing the same loop's `i < 8193` as `i <= 8192`, whose constant fits in the instruction, was measured too. It saves an instruction, but sieve took 1.69 ± 0.16% longer and the mean was 0.11 ± 0.03% higher, so it was left out.

## A loop's shared tail in front of its header (2026-12-20)

`patches/wasmtime-loop-tail-first.patch`, `GREENT_CRANELIFT_TAIL_FIRST` (`=0` turns it off). Several places in a loop can jump to the block that ends an iteration, the one that advances the counter and decides whether to go on. With that block last in the loop, an iteration that jumps to it takes two jumps: one to the tail and one back to the header. In front of the header, the tail falls through to it, so one jump is left. The block that used to fall through to the tail now needs a jump, but the one back to the header is gone, so it takes as many as before. The outer loop of Sightglass's sieve has this shape, and its blocks now come in the same order as in Wasmer with LLVM.

Sightglass's default suite of 29 programs, on 8 arm64 and 8 x86_64 GitHub runners, over 8 code positions, measured twice. Change in run time (%, ± is the standard error over the runners):

| | arm64, run 1 | arm64, run 2 | x86_64, run 1 | x86_64, run 2 |
| --- | ---: | ---: | ---: | ---: |
| sieve | −25.1 ± 2.2 | −21.4 ± 2.4 | −16.7 ± 5.9 | −16.0 ± 7.0 |
| hashset | −1.7 ± 0.9 | −4.2 ± 1.1 | −0.4 ± 0.4 | −0.2 ± 0.8 |
| starlingmonkey | +0.6 ± 0.2 | +0.3 ± 0.2 | +2.4 ± 1.0 | −0.7 ± 0.4 |
| switch | +1.5 ± 0.5 | +1.0 ± 0.4 | +1.7 ± 0.7 | +2.2 ± 0.4 |
| mean of 29 | −0.97 ± 0.05 | −0.93 ± 0.05 | −0.58 ± 0.25 | −0.55 ± 0.27 |

- Two runs of the same setting differ by at most 0.1% on average, and by up to 1.3% on single programs on x86_64. No program outside the table changed by 0.5% or more, and by more than twice the standard error, in the same direction in both runs.
- switch is a short program that ends after 0.3 ms, and the code of its inner loop is unchanged on arm64. Why switch, and starlingmonkey on arm64, get slower is not known.
- A loop whose header's `br_table` was copied to its end has no jump back left, so it stays as it is. Moving its tail made switch 3.1% slower on arm64 and 4.7% on x86_64.
- Leaving out loops with calls, taking only loops of up to 16 blocks, and both together were measured too. Neither starlingmonkey nor the mean differed, so there is no such limit.
- The code is 0.1% larger on average.

## Sums made from nearby ones (arm64, 2026-12-20)

`patches/wasmtime-share-addend.patch`, `GREENT_CRANELIFT_SHARE_ADDEND` (`=0` turns it off). The constant in an arm64 `add` has 12 bits, or 12 bits shifted left by 12, so a sum like `x + 0x17104` takes two instructions. Code that reads or writes several elements of a static array computes sums that are close to each other, such as `x + 0x17100` and `x + 0x17104`. When the difference from a sum computed earlier in the same block can be added in one instruction, the sum is now made from that one. This runs after the egraph pass, so nothing folds it back. It covers 32-bit sums only, and remembers the latest four for each value added to.

In Sightglass's gcc-loops, the main loops go from 22 instructions to 17, from 40 to 33, and so on.

Sightglass's default suite of 29 programs, on 8 arm64 GitHub runners, over 8 code positions, with different numbers of sums remembered. Change in run time (%, ± is the standard error over the runners):

| sums remembered | 1 | 4 | 8 |
| --- | ---: | ---: | ---: |
| gcc-loops | −8.52 ± 0.21 | −10.58 ± 0.40 | −10.53 ± 0.35 |
| libsodium-hash3 | −0.62 ± 0.10 | −0.39 ± 0.19 | +0.26 ± 0.13 |
| switch | +0.18 ± 0.13 | +0.30 ± 0.15 | +0.24 ± 0.16 |
| mean of 29 | −0.32 ± 0.04 | −0.36 ± 0.05 | −0.36 ± 0.04 |

- With four, every program not in the table changed by less than 0.3%. Two runs of the same setting differ by +0.04% on average.
- The code is 0.10% smaller on average.
- x86_64 adds a 32-bit constant in one instruction, so it is left as it is.

## Masks of 32 bits and bit fields in one instruction (2026-12-20)

`patches/wasmtime-mask32.patch`, `GREENT_CRANELIFT_MASK32` (`=0` turns it off). Code that keeps 32-bit values in `i64` takes the low 32 bits with `x & 0xffffffff` again and again.

(When greent moved to upstream of 2026-12-24, the x86_64 `mov` was upstream too, so the patch keeps only the rules for a shift and a mask.)

- x86_64: the constant in an `and` is a sign-extended 32-bit one, so `0xffffffff` was loaded from memory each time. It is now a 32-bit `mov`, which clears the upper half. `(x << k) & mask`, where the result is the low 32 bits of the shifted value, is one 32-bit shift.
- arm64: the same shift and mask become one 32-bit `lsl`. `(x >> k) & mask`, where the mask is a run of ones from bit 0, becomes one `ubfx`.

The main function of Sightglass's keccak had 535 `and`s with a constant from memory on x86_64, and has none now. It goes from 33,696 bytes to 30,944.

Sightglass's default suite of 29 programs, on 8 x86_64 and 8 arm64 GitHub runners, over 8 code positions. Change in run time (%, ± is the standard error over the runners):

| | x86_64 | arm64 |
| --- | ---: | ---: |
| keccak | −18.43 ± 2.60 | −5.63 ± 0.05 |
| mean of 29 | −0.52 ± 0.16 | −0.21 ± 0.01 |
| mean of 29, same setting twice | +0.10 ± 0.08 | −0.01 ± 0.01 |

- keccak gained between 8.9% and 24.2% on the x86_64 runners, which have several CPU models.
- On arm64 the other programs changed by less than 0.3%. The largest loss beyond the error is hoot-earley-boyer, +0.19 ± 0.05%.
- On x86_64 single programs differ by up to 1.3% between two runs of the same setting, so losses smaller than that cannot be ruled out. The largest increases are libsodium-siphashx24 at +1.45 ± 0.80% (+1.12 ± 0.77% with the same setting twice) and libsodium-hash3 at +1.32 ± 1.12% (+1.33 ± 0.61%).
- The code is 0.20% smaller on average on x86_64 and 0.14% on arm64.

## Compares with constants, computed where they are used (2026-12-21)

`patches/wasmtime-remat-cmp.patch`, `GREENT_CRANELIFT_REMAT_CMP` (`=0` turns it off). Cranelift moves computations that do not depend on a loop in front of it, and computes cheap ones, such as an addition with a constant, again in each block that uses them. Compares with constants were not among the cheap ones. Each result took a register or a stack slot for the whole loop, and had to be read and tested again at its branch. A compare next to its branch sets the flags the branch reads, so it is now computed again too, together with its extension to 32 bits where there is one.

Sightglass's tinygo-regex spends 57% of its time in one function, `(*regexp.machine).add`. On entry it compared a state with each of 1 to 7, and stored most of the results on the stack. The function goes from 2,868 bytes to 2,692 on arm64, and from 3,705 to 3,623 on x86_64.

Sightglass's default suite of 29 programs, on 8 x86_64 and 8 arm64 GitHub runners, over 8 code positions. Change in run time (%, ± is the standard error over the runners):

| | x86_64 | arm64 |
| --- | ---: | ---: |
| tinygo-regex | −6.60 ± 1.29 | −8.22 ± 0.42 |
| switch | +1.41 ± 0.59 | +0.45 ± 0.19 |
| mean of 29 | −0.15 ± 0.14 | −0.27 ± 0.04 |
| mean of 29, same setting twice | +0.18 ± 0.09 | −0.00 ± 0.02 |

- On x86_64 the mean does not differ from the noise. Single programs differ by up to 2.2% between two runs of the same setting there.
- switch is a short program that ends after 0.3 ms. Why it gets slower is not known.
- The code is 0.10% larger on average on x86_64 and 0.11% on arm64, and at most 2.4%.

## Not added: ordering instructions within a block (2026-12-21)

On arm64, siphash from Sightglass took 16% longer with Cranelift than with greent's LLVM. The main loop has 26 instructions in both, with dependencies of the same length. Only the order differs. Run on their own on Neoverse N2, one round took 3.31 ns in Cranelift's order and 2.69 ns in LLVM's.

Cranelift places a computation next to its first use and does not reorder it. A prototype sorted each block so that the instructions with the longest computation behind them came first. That took 2.81 ns, less than any of 400 random valid orders. Loads, stores and other instructions with effects kept their order, nothing moved over a call, and blocks that would have kept too many values at once stayed as they were.

Sightglass's default suite of 29 programs, on 8 arm64 GitHub runners, over 8 code positions, with only the blocks reordered in which many instructions use the result of the one before them. Change in run time (%, ± is the standard error over the runners):

| | arm64 |
| --- | ---: |
| siphash | −8.78 ± 1.58 |
| heapsort | −1.35 ± 0.12 |
| hash3 | −1.15 ± 0.14 |
| switch | +1.28 ± 0.46 |
| gcc-loops | +0.49 ± 0.10 |
| mean of 29 | −0.32 ± 0.06 |
| mean of the 28 without siphash | −0.02 |

- It depends on the CPU. Seven of the runners were Neoverse N2, where siphash took 10.8% less time. On the one Neoverse V3 it took 1.9% longer, and the mean of all programs was 0.11% higher.
- Compiling took 3.9% longer.
- On x86_64, with all blocks reordered, the mean did not differ from the noise (−0.05 ± 0.12%), and xchacha20 took 4.5% longer.

As the gain comes from one program on one CPU, it was not added.

## LLVM: no interleaving of scalar loops (2026-12-21)

Sightglass's sieve took 1.65 times as long on arm64 with greent's LLVM as with Cranelift. Its inner loop clears the multiples of a prime, one byte at a time, and often runs only a few times. LLVM's loop vectorizer could not use SIMD for it, but it interleaved it: four iterations at once, after computing the number of iterations with a division.

`-force-target-max-scalar-interleave=1` turns this off for loops without SIMD. Loops with SIMD are still interleaved. The inner loop becomes five instructions, with no division before it.

26 of the 29 programs of Sightglass's default suite, on 8 GitHub runners per architecture, over 4 code positions. Change in run time (%, ± is the standard error over the runners):

| | arm64 | x86_64 |
| --- | ---: | ---: |
| sieve | −36.6 ± 2.7 | −0.1 ± 1.0 |
| gcc-loops | −0.10 ± 0.08 | −1.6 ± 0.6 |
| tinygo-regex | −0.8 ± 0.7 | +0.6 ± 0.9 |
| mean of 26 | −1.75 ± 0.10 | +0.09 ± 0.10 |
| same setting measured twice, mean | +0.00 ± 0.02 | +0.01 ± 0.19 |

sieve took 38% less time on the seven Neoverse N2 runners and 23% less on the one Neoverse V3. Compile time does not change.

Tried on the same loop and not used:

- Turning off loop strength reduction (`-disable-lsr`): sieve −24.8 on arm64, but wat-bytecode-interp +13.2 and gcc-loops +3.7.
- `-lsr-drop-solution`, `-lsr-exp-narrow`, `-lsr-preferred-addressing-mode=none`, `-lsr-complexity-limit=64`: no gain on sieve.
- `-unroll-runtime=false`: no change; that is a different pass.

## Two compares joined by and/or, with ccmp (arm64, 2026-12-21)

`patches/wasmtime-ccmp.patch`, `GREENT_CRANELIFT_CCMP` (`=0` turns it off). `a < b && c < d` and `a < b || c < d` on 32/64-bit integers or 32/64-bit floats became two compares, two `cset`s, an `and` or `orr`, and a test of the result. arm64's `ccmp` and `fccmp` compare only when the flags of the first compare say so, and otherwise set the flags to a given value, so the pair is now a compare, a `ccmp`/`fccmp`, and one `b.cc`, `csel` or `cset`. A compare with 0 that Cranelift already tests as a zero/non-zero register is joined with `cmp #0`. A float condition that needs two tests of the flags, such as `ueq` and `one`, is left as it was. Wasmer (LLVM) makes the same code.

In Sightglass's gcc-loops, the inner loop of `example25` goes from 19 instructions to 16. The code of all 29 programs gets smaller, by 0.09% on average and at most 0.42%.

Sightglass's default suite of 29 programs, on 8 arm64 GitHub runners, over 8 code layouts (all code moved by 0 to 28 bytes, and each function moved by 0 to 60 bytes of its own, from a hash of its size). Change in run time (%, ± is the standard error over the layouts):

| | arm64 |
| --- | ---: |
| gcc-loops | −2.64 ± 0.04 |
| wat-bytecode-interp | −0.97 ± 0.09 |
| ocaml-raytrace | −0.15 ± 0.06 |
| tinygo-regex | +0.21 ± 0.47 |
| starlingmonkey | +0.19 ± 0.15 |
| rust-wasmprinter | +0.14 ± 0.13 |
| dotnet-raytracer | +0.12 ± 0.09 |
| mean of 29 | −0.08 ± 0.03 |
| mean of 29, same setting twice | +0.00 ± 0.02 |

- gcc-loops and wat-bytecode-interp are faster in all 8 layouts.
- An earlier run moved all code by the same amount only, and showed rust-wasmprinter at +0.30 ± 0.04% and dotnet-raytracer at +0.25 ± 0.07% (± over the runners). A per-function profile of both on an arm64 runner found that the functions whose time changed most have the same instructions with and without the change, at other addresses. Moving each function by its own amount, the increases are within the spread between layouts, which the spread over the runners does not include.
- x86_64 code does not change.
- Compiling takes 0.3% less time.

## A reload soon after its spill as a `mov` (arm64, 2026-12-22)

`patches/wasmtime-early-reload.patch`, `GREENT_CRANELIFT_EARLY_RELOAD` (`=0` turns it off). Cranelift sometimes stores a value to the stack (a spill) and reads it back into another register a few instructions later. The reload waits a few cycles for the stored value. keccak had 47 places that reload within 10 instructions (greent's LLVM and Wasmer have one each). If the register that reloads the value is free until then, the value is now copied there right after the spill, and the reload goes away. The number of instructions stays the same.

Sightglass on 8 arm64 GitHub runners, over 8 code positions. Change in run time (%, ± is the standard error between runners):

| | N2 (7 runners) | same setting twice | V3 (1 runner) | same setting twice |
| --- | ---: | ---: | ---: | ---: |
| keccak | −0.15 ± 0.03 | −0.06 ± 0.02 | −2.83 | −0.03 |
| cm-online-stats | −1.40 ± 0.04 | +0.04 ± 0.03 | +0.26 | +0.03 |
| starlingmonkey | +0.16 ± 0.16 | +0.00 ± 0.12 | +0.34 | −0.15 |
| rust-json | +0.02 ± 0.06 | +0.10 ± 0.12 | −0.65 | −0.21 |

- An earlier run of the whole default suite (6 N2 and 2 V3 runners) had a mean of −0.04 ± 0.01% on N2 and −0.05 ± 0.08% on V3, with keccak at −2.82 ± 0.06% on V3.
- cm-online-stats was slightly slower on V3 both times (+0.39 ± 0.15% and +0.26%).
- On x86_64 (8 runners with 5 kinds of CPU) no difference could be told from the noise, so it is on for arm64 only.
- Making one instruction of two spills (`GREENT_CRANELIFT_PAIR_SPILLS`) can move one of them down. The copy never goes to a register that such a spill still has to read. The first prototype missed this, and 1 of 320 random functions computed a wrong result. After the fix 1,280 of them are right. The function that found it is in `runtests/early-reload.clif`.

## In long blocks, the value to reload can go to another free register (arm64, 2026-12-22)

`patches/wasmtime-early-reload-long.patch`. The `mov` right after a spill only works when the register that reloads the value is free until the reload. If it is not, look for a register that nothing uses until then and that is next written, not read, and put the value there. The reload becomes a `mov` from that register. This adds one instruction. It is done only in blocks of at least 256 instructions, for reloads up to 80 instructions ahead (short blocks still look 32 ahead, and only at the register that reloads the value).

keccak's computation is one block of 4,710 instructions. Its estimated dependency chain goes from 444 to 404 cycles (greent's LLVM has 340, Wasmer 405), and the instruction count from 10,070 to 10,106. Change in run time (%, over 8 code positions, ± is the standard error between runners):

| keccak, how far it looks | V3 (6 runners) | N2 (10 runners) |
| --- | ---: | ---: |
| same setting twice | −0.00 ± 0.02 | −0.01 ± 0.02 |
| 8 ahead | −0.60 ± 0.00 | +0.26 ± 0.02 |
| 20 ahead | −1.25 ± 0.01 | +0.54 ± 0.02 |
| 80 ahead (adopted) | −2.21 ± 0.01 | +0.43 ± 0.02 |

- It is slower on N2. Looking 20 ahead adds 18 `mov`s and is slower than looking 80 ahead, which adds 36, so the number of instructions alone does not explain it. The reason is not known. The gain on V3 is larger, so it was adopted.
- At first it was done in every block. starlingmonkey then took +0.55 ± 0.20% on 5 V3 runners (against the mean of the same setting twice), which could not be put down to noise, so it was limited to long blocks. Of the 29 programs in Sightglass's default suite only keccak's machine code changes, and it is the code measured in the table above.

## In loops that only compute, what others wait for comes first (arm64, 2026-12-22)

`patches/wasmtime-schedule.patch`, `GREENT_CRANELIFT_SCHEDULE` (`=0` turns it off). Reordering whole programs was tried and not added (see "Not added: ordering instructions within a block" above). Comparing with Wasmer again showed that two of the largest gaps left, siphash on Neoverse N2 (14% slower) and xchacha20 on V3 (7%), are about the order: the main loop of xchacha20 has the same 99 instructions in greent's LLVM and in Cranelift. So the pass came back for a much smaller set of blocks:

- the block is a loop by itself, calls nothing and works on integers only,
- at most one in 16 of its instructions uses memory,
- the new order keeps at most 10 values at once.

An instruction's height is the length in cycles of the longest computation that starts with it. The block is sorted by height, highest first; heights that fall in the same 2 cycles count as equal and keep the old order. Instructions with effects keep their order among themselves.

Sightglass on 16 arm64 GitHub runners, over 8 code positions. Change in run time (%, ± is the standard error between runners):

| | N2 (14 runners) | same setting twice | V3 (2 runners) | same setting twice |
| --- | ---: | ---: | ---: | ---: |
| siphash | −3.37 ± 0.03 | +0.02 ± 0.02 | −0.55 ± 0.03 | +0.08 ± 0.06 |
| mean of 26 programs | −0.13 ± 0.02 | −0.01 ± 0.01 | −0.09 ± 0.02 | +0.02 ± 0.03 |

- The machine code of 6 of the 29 programs changes. In the 5 besides siphash (hex-simd, rust-json, rust-protobuf, starlingmonkey, dotnet-raytracer) such loops are few, and no difference could be told from the noise.
- Compile time changes by +0.14 ± 0.20% (same setting twice: +0.24 ± 0.24%).

What was left out, and why:

| | siphash, N2 | siphash, V3 | rust-json, V3 | xchacha20, N2 | xchacha20, V3 |
| --- | ---: | ---: | ---: | ---: | ---: |
| loops only, 1 cycle per step, any number of values | −5.4 | +1.8 | −0.4 | +1.4 | −3.7 |
| loops only, 3 cycles per step, any number of values | −2.0 | −0.2 | −0.0 | +8.1 | −6.4 |
| other blocks too, 1 cycle per step, at most 10 values | −10.3 | +2.9 | +2.2 | 0.0 | 0.0 |
| other blocks too, 2 cycles per step, at most 10 values | −3.4 | −0.7 | +2.3 | 0.0 | 0.0 |

- xchacha20 keeps more than 16 values. What makes it faster on V3 makes it slower on N2, so its order stays.
- In loops of SIMD table lookups (`tbl`, which needs neighbouring registers) another order added about 7 `mov`s to 76 instructions. Loops with values that are not integers are left alone.

## Moves between registers removed after register allocation (2026-12-22)

`patches/wasmtime-rename-moves.patch`, `GREENT_CRANELIFT_RENAME_MOVES` (`=0` turns it off). In keccak, Cranelift ran 2.7% more instructions than Wasmer and 10% more than greent's LLVM. The arithmetic was the same: the extra instructions moved values between registers and the stack. When the register allocator splits a value's live range, the parts can get different registers, with a `mov` between them, even when one of the two registers is free the whole time.

A pass after the allocator now looks at each such move within its block:

- If nothing touches the new register between the instruction that computes the value and the move, and the old register is not read afterwards, the value is computed in the new register at once.
- Otherwise, if the old register keeps the value until its last use, the uses read it from there.

The move is then dropped. The reuse of a register that still holds a spilled value, and the early copy for a reload that follows soon, moved from code emission into the same pass, so that their moves can be removed too. The pass runs before regalloc2's checker, so the checker covers it.

Sightglass on 16 arm64 GitHub runners, over 8 code positions. Change in run time (%, ± is the standard error between runners):

| | N2 (14 runners) | same setting twice | V3 (2 runners) | same setting twice |
| --- | ---: | ---: | ---: | ---: |
| keccak | −3.96 ± 0.02 | −0.00 ± 0.03 | −2.88 ± 0.04 | −0.03 ± 0.02 |
| mean of 29 programs | −0.14 ± 0.02 | +0.01 ± 0.01 | −0.11 ± 0.09 | +0.04 ± 0.08 |

- keccak has 2.6% fewer instructions. The other 28 programs have 0.1% to 1.0% fewer.
- Changes below 1% in the other programs mostly come from where the code ends up. switch took +0.73 ± 0.26% on N2 and +2.19 ± 0.17% on V3, although the function it spends its time in is the same, instruction for instruction. With 20 other positions on each runner that became +0.22 ± 0.09% and +0.44 ± 0.25%, and hashset's −0.39 ± 0.04% on N2 became −0.01 ± 0.03%.
- On x86_64 (8 runners, five kinds of CPU, the first four with an earlier form) keccak takes −2.2 ± 0.6% and the mean is +0.03 ± 0.14%.
- Compile time: +0.88 ± 0.21% (same setting twice: +0.27 ± 0.26%).
- Moves whose two ends are in different blocks stay. hashset's hottest functions have only those.

## The order of instructions depends on the CPU (arm64, 2026-12-23)

`patches/wasmtime-schedule-for.patch` adds the Cranelift setting `schedule_for` (`generic`, `neoverse_n2`, `neoverse_v3`), and greent sets it for the CPU it runs on (`src/cpu.rs`). In siphash and xchacha20, greent and Wasmer run about the same number of instructions, but greent was 9.9% slower in siphash on Neoverse-N2 and 6.7% slower in xchacha20 on V3. The order that helps one of them slows the other CPU down, so with one order for all CPUs only a small part of the gain was possible (see "In loops that only compute, what others wait for comes first" above).

| | step | outside loops too | blocks that keep more than 10 values |
| --- | ---: | --- | --- |
| `generic` | 2 cycles | no | keep their order |
| `neoverse_n2` | 1 cycle | yes, from 16 instructions, at most one in 8 using memory | keep their order |
| `neoverse_v3` | 2 cycles | no | 3 cycles per step |

Sightglass on arm64 GitHub runners, over 8 code positions. Change in run time (%, ± is the standard error between runners):

| | `neoverse_n2` on N2 (19 runners) | `neoverse_v3` on V3 (1 runner) |
| --- | ---: | ---: |
| siphash | −7.18 ± 0.04 | +0.05 |
| xchacha20 | +0.02 ± 0.03 | −6.42 |
| mean of 29 programs | −0.27 ± 0.02 | −0.27 |

- An earlier run with 5 V3 runners gave −6.34 ± 0.03% for xchacha20 with the same machine code.
- On the wrong CPU they cost time: siphash takes 3.6% more on V3 with `neoverse_n2`, and xchacha20 8.1% more on N2 with `neoverse_v3`.
- With `neoverse_v3` only the code of xchacha20, rust-json and starlingmonkey differs from `generic`. Programs with the same code still differed from `generic` by up to 1.1% on N2 and 1.8% on V3 in this run, by the same amount with both settings (hoot-earley-boyer, kotlin-richards), so changes of that size say nothing about the order.
- Compile time with `neoverse_n2`: +0.61 ± 0.11% (same setting twice: +0.14 ± 0.20%).

How greent chooses:

- On arm64 Linux it reads the CPU's id register from `/sys/devices/system/cpu/cpu0/regs/identification/midr_el1`, once. Neoverse-N2 (also in Azure Cobalt 100) and V3 get their order. Every other CPU and system, or one where the file is missing, gets `generic`, the order from before.
- `GREENT_CPU` or `Options::cpu` choose by hand: `host`, `generic`, `neoverse-n2` or `neoverse-v3`. This makes the same machine code on another machine, to look into a bug report.
- `Program::precompile` uses `generic` unless told otherwise, as the code may run on another CPU.
- The code does the same with every setting and runs on every CPU. The cache of compiled code keeps the settings apart.

### Long computations go in the order they can start (N2, 2026-12-24)

`patches/wasmtime-start-order.patch`, `GREENT_CRANELIFT_START_ORDER` (`=0` turns it off). The order above only looks at how long the computation is that waits for an instruction, so an instruction often comes right after the one it waits for. With the same number of instructions, siphash was still 4% slower on Neoverse-N2 than with greent's LLVM.

With `neoverse_n2`, blocks of at least 32 instructions outside loops now go in the order in which a CPU that starts 4 instructions per cycle could start them. Among those that can start, the one with the longest computation waiting for it comes first. If a block would keep more than 10 values at once, it gets the order from before.

Sightglass's default suite on 19 arm64 GitHub runners (N2), over 8 code positions. Change in run time (%, ± is the standard error between runners):

| | siphash | shootout-memmove | dotnet-raytracer | mean of the 25 programs whose code changes |
| --- | ---: | ---: | ---: | ---: |
| only blocks of 32 instructions or more (added) | −3.36 ± 0.03 | −0.01 ± 0.00 | +0.05 ± 0.02 | −0.13 ± 0.01 |
| 16 or more | −3.39 ± 0.03 | +0.06 ± 0.02 | −0.13 ± 0.01 | −0.13 ± 0.01 |
| same setting twice | −0.00 ± 0.03 | −0.01 ± 0.01 | +0.02 ± 0.02 | −0.00 ± 0.01 |

- Compile time: +0.15% (same setting twice: −0.09%).
- The machine code for `generic` and `neoverse_v3` does not change, as they never reorder code outside loops.

Not added (change in siphash's run time):

| | N2 | V3 |
| --- | ---: | ---: |
| one-block loops in the order they can start, too | +1.29 ± 0.02 (16 runners) | +1.66 ± 0.02 (4 runners) |
| in loops, what the next iteration computes counts as waiting, too | +5.52 ± 0.02 (17 runners) | +1.48 ± 0.19 (3 runners) |

The prototypes are `exp/list-order.patch` and `exp/loop-height.patch` on the `exp-runtimes` branch.

## Skipping a `select` whose answer is known (2026-12-23)

`patches/wasmtime-thread-select.patch`, `GREENT_CRANELIFT_THREAD_SELECT` (`=0` turns it off). When hashset puts a value into its table, it looks for a free slot and then picks "the deleted slot seen on the way, or this one". If the first slot is free, no deleted slot was seen. LLVM then goes straight to the store. Cranelift put a 0 into a register, jumped to the shared block and compared it with 0 there.

`cranelift-jump-threading.patch` already lets jumps skip a block that only branches on its parameter. A block that ends in a jump and holds at most two `select`s, each testing a parameter, is now skipped too, by the jumps that pass constants for these parameters.

Sightglass on arm64 GitHub runners, two runs. Change in run time (%, ± is the standard error between runners):

| | N2 (17 and 18 runners) | V3 (3 and 2 runners) |
| --- | ---: | ---: |
| hashset | −1.09 ± 0.04, −1.10 ± 0.04 | +0.23 ± 0.14, −0.43 ± 1.26 |
| same setting twice | +0.01 ± 0.03, −0.00 ± 0.03 | +0.40 ± 0.18, +0.16 ± 1.09 |

- Only four functions in the 29 programs change: two in hashset, one in dotnet-raytracer and one in starlingmonkey-markdown. The mean does not change: −0.01 ± 0.02% on N2.
- Compile time: +0.13 ± 0.12% (same setting twice: +0.49 ± 0.17%).
- Not timed on x86_64. The generated code was checked there with Cranelift's tests and random functions.

### Tried with it, not added

Three more changes make hashset's loops nearly the same as LLVM's. With all four, hashset takes 2.7 to 2.8% less time on N2, but 7% more on V3.

| hashset | N2 (17 runners) | V3 (3 runners) |
| --- | ---: | ---: |
| values moved back to a register outside the loop (added on 2026-12-23, see below) | −0.93 ± 0.04 | +0.75 ± 0.41 |
| the last uses of a loop variable before its next value | −0.64 ± 0.05 | +6.47 ± 0.41 |
| `x \| constant` and the like kept in a register instead of computed again in the loop | −0.06 ± 0.03 | +5.03 ± 0.32 |

- On V3 the last two make the CPU mispredict 38% and 28% more branches, counted on one runner. The mispredictions are at the same few branches as before, which depend on the data in the table. The number of instructions hardly changes (−0.8% and +0.1%).
- The prototypes are `exp/hashset.patch` on the `exp-runtimes` branch.

## Small functions do not cross a multiple of 2 KiB (arm64, 2026-12-22)

`patches/wasmtime-page-fit.patch`, `GREENT_CRANELIFT_PAGE_FIT` (`=0` turns it off). On Neoverse-V3, hashset's time depends on where its code is. In 256 positions, 64 bytes apart, the same 16 were slow on all five runners (13.2 to 13.8 million cycles instead of about 12.0 million), and they repeat every 2 KiB. In those positions the hot part of one function crosses a multiple of 2 KiB, and the CPU mispredicts more branches: 130,000 to 160,000 per run instead of about 90,000. The code greent made was in one of them.

A function of up to 1 KiB that would cross a multiple of 2 KiB now starts at that multiple. Only padding is added, and the instructions stay the same.

Sightglass on 20 arm64 GitHub runners. Change in run time where greent really puts the code (%, ± is the standard error between runners):

| | N2 (17 runners) | V3 (3 runners) |
| --- | ---: | ---: |
| hashset | +0.80 ± 0.13 | −13.80 ± 0.18 |
| kotlin-richards | −5.19 ± 0.05 | +0.12 ± 0.15 |
| dotnet-raytracer | +0.62 ± 0.10 | +1.36 ± 0.11 |
| mean of 29 programs | −0.11 | −0.33 |

- Over 8 positions the mean does not change: +0.00 ± 0.01% on N2 and −0.06 ± 0.05% on V3. The change avoids slow positions rather than making the code faster everywhere.
- Code is about 4% larger, at most 8.4%. Compile time did not measurably change.
- Only functions with a loop: 1.4% more code and the same gain in hashset on V3, but none in kotlin-richards.
- Functions of up to 2 KiB: 9% more code, and rust-json takes 7.5 ± 0.9% more time on V3 over the 8 positions.
- On x86_64 (4 runners) there was no clear effect, so it stays as it was.
- The code from LLVM is placed the same way. That was not measured separately.

## A loop computes its next value after the last use of the current one (2026-12-31)

`patches/wasmtime-next-value.patch`, `GREENT_CRANELIFT_NEXT_VALUE` (`=0` turns it off). aarch64 only, floats and vectors only.

The egraph pass places computations in the order in which a jump passes them. Mandelbrot's inner loop passes the next `x` and then the next `y`, which is computed from the current `x`. So both values of `x` were needed at once, in two registers, and every iteration copied one to the other. The copy was a part of the loop's longest computation and takes 2 cycles on Neoverse N2 and V3. Now the next `x` is computed after the last use of the current one and gets its register.

It came from comparing threads between runtimes: on Neoverse N2, Mandelbrot took 702 ms with greent and with Wasmtime 46, and 534 to 547 ms with Wasmer, V8's TurboFan and JavaScriptCore.

Change in run time:

| | N2 | V3 |
| --- | ---: | ---: |
| the loop in assembly, without the copy (5 runners each) | −24.5% | −25.6% |
| `guests/cbench` Mandelbrot on greent, 1, 4 and 8 threads (10 runners) | −26% | not measured |

- With it, greent takes about 2% less time than the native program there.
- It changes no function of Sightglass's default suite. So far only programs with a Mandelbrot loop are known to gain.
- Done for integers too, it changed 10 of 31 programs by a few instructions each, so it is left to floats and vectors. A copy between integer registers takes no time on most CPUs.
- On an Apple M5 the loop in assembly showed no clear difference (−5% to +8% between runs).

## A loop variable keeps its register through the loop (2026-12-31)

`patches/cranelift-regalloc-loop-vars.patch` and `patches/cranelift-regalloc-loop-vars-short.patch`, `GREENT_CRANELIFT_LOOP_VARS` (`=0` turns it off).

The change below keeps a value in its register through a loop only if a single live range covers the loop. A loop variable has several: its value goes from range to range through block parameters. When its live range was split, for example because a call after the loop needs it in a certain register, it was cut at its last use inside the loop. The loop that rehashes hashset's table then ran two moves and one more jump in every iteration. Now it is cut outside the loop, and if a certain register is needed only after the loop, the split goes there too.

Sightglass on 20 GitHub runners, change in run time (%, median over the runners):

| | N2 (7) | V3 (2) | EPYC 7763 (6) | EPYC 9V45 (2) | Intel (3 models, 1 each) |
| --- | ---: | ---: | ---: | ---: | ---: |
| hashset | −1.7 | −0.2 | −1.0 | −0.6 | −1.1 to −1.6 |
| dotnet-raytracer | +0.5 | +0.2 | +0.7 | −0.3 | −0.4 to −0.8 |
| mean of 29 programs | −0.03 | −0.01 | −0.11 | −0.01 | −0.65 to +0.65 |

- dotnet-raytracer was slower on all runners with an N2 or an EPYC 7763. The cause is not known: on N2 the functions that take most of its time have the same code at the same addresses.
- On V3, hashset gained between 0 and 4% in earlier runs with the same code for its two hot functions.
- Loops of any length: tinygo-regex takes 1.3% more time on N2, and xchacha20 3.4% more on V3.
- Loops of up to 128 instructions: xchacha20 takes 3.3% more time on Intel 6975P and 1.6% more on EPYC 9V74. Its loop has more values than there are registers.
- Loops with calls too: rust-wasmprinter takes about 1% less time on x86_64, but dotnet-raytracer 1.1 to 1.5% and rust-protobuf 0.8% more on Intel.

## Moving a value back to a register outside the loop (2026-12-22, added on 2026-12-23)

`patches/cranelift-regalloc-trim.patch`, `GREENT_CRANELIFT_REGALLOC_TRIM` (`=0` turns it off).

When Cranelift's register allocator (regalloc2) splits a value's live range, it cuts the parts after the last use and before the first one off into a range of their own, which may get another register. If the last use is inside a loop and the value is needed again in the next iteration, this puts a `mov`, or a spill and a reload, into every iteration. The inner loop of a sieve compiled by Ayu had 9 instructions, some of them moving values between registers; cutting outside the loop instead leaves 7.

Three forms, on arm64 and x86_64 GitHub runners. Change in run time on N2 (%, 9 runners each, over 8 code positions, ± is the standard error between runners):

| | cut after and before the loop | only if the range covers the whole loop | also cut the start again at every split |
| --- | ---: | ---: | ---: |
| hashset | −0.92 ± 0.04 | −0.78 ± 0.03 | −0.92 ± 0.04 |
| hash3 | +1.44 ± 0.04 | −0.57 ± 0.03 | −0.59 ± 0.04 |
| java-navier-stokes | +1.24 ± 0.04 | +1.24 ± 0.03 | +1.02 ± 0.02 |
| tinygo-regex | +0.02 ± 0.03 | +0.85 ± 0.05 | −0.03 ± 0.05 |
| switch | +0.82 ± 0.24 | +0.65 ± 0.30 | +0.98 ± 0.34 |
| mean of 26 programs | +0.06 ± 0.02 | +0.06 ± 0.02 | +0.01 ± 0.02 |

- On V3 (one runner each) hash3 is 2.5% faster with the third form, but hashset is 2 to 3% slower with all three. The mean changes by +0.26, −0.04 and +0.12%.
- On x86_64 (8 runners each) the mean of the third form is −0.06 ± 0.22%.
- java-navier-stokes is slower with the third form even though none of its innermost loops got longer. Why was not found.
- No form made the suite faster and each made some programs slower, so none was adopted at first. The prototype is `exp/trim-outside-loops.patch` on the `exp-runtimes` branch.

### Added after measuring again (2026-12-23)

The third form was measured again on all 29 programs, on top of the changes made since (the order of instructions per CPU, the placement of small functions, the skipped `select`s). Change in run time (%, over 8 code positions, ± is the standard error between runners):

| | N2 (18 runners) | V3 (2 runners) |
| --- | ---: | ---: |
| hashset | −1.08 ± 0.05 | −1.15 ± 1.01 |
| hash3 | −0.67 ± 0.02 | −2.47 ± 0.04 |
| java-navier-stokes | +1.06 ± 0.07 | −0.56 ± 0.08 |
| mean of 29 programs | −0.07 ± 0.01 | −0.11 ± 0.02 |

- The other 26 programs change by at most 0.25% on N2. So it is now on, for two programs that get faster and one that gets slower.
- On N2, all the added time of java-navier-stokes is in one loop (sampled on 4 runners). The loop has 46 instructions instead of 48: two reloads are gone, and the chain of floating-point operations is the same. It is slower in all 8 code positions. Why is not known; the N2 runners have no hardware counters.
- Compiling QuickJS and StarlingMonkey, which have very large functions, takes as long as before (within 0.4%). QuickJS's code is 0.5% smaller.

## The targets of a large switch in the table's order (2026-12-23)

`patches/wasmtime-table-order.patch`, `GREENT_CRANELIFT_TABLE_ORDER` (`=0` turns it off). Cranelift laid out the targets of a `br_table` from last to first. With 64 or more entries they now keep the table's order: each target once, where the table has it first, and the default last.

It came from comparing with Wasmer 7.6.0 (LLVM), whose code for Sightglass's switch took 12% less time on Neoverse-N2. The program jumps among about 2,600 targets of two instructions each. The same loop written in assembly, with one property changed at a time (change in run time against Cranelift's code, median of 400 runs, mean over the runners):

| | N2 (10 runners) | V3 (2 runners) |
| --- | ---: | ---: |
| targets in another order (LLVM's, Wasmer's, shuffled, by constant) | −9.1 to −9.5% | −3.5 to −3.6% |
| code moved by 4 to 28 bytes | −0.0 to +0.3% | −0.4 to +0.1% |
| table entries of 2 or 8 bytes, table away from the code | −0.1 to +0.2% | −0.3 to +0.2% |
| out-of-range check as a branch instead of a `csel` | −6.9% | −7.6% |

- Only the order from last to first is slow. The likely reason is that CPUs fetch ahead in address order; it was not confirmed with hardware counters.
- The check as a branch is what Wasmer does. It was not taken: the `csel` keeps a mispredicted check from reading past the table (Spectre).

Three forms on 24 of Sightglass's 29 programs (the code of the other 5 does not change), over 8 code positions. Change in run time (%, ± is the standard error between runners):

| | at the last place in the table | at the first place | first place, 64 or more entries (adopted) |
| --- | ---: | ---: | ---: |
| switch, N2 (17 runners) | −8.55 ± 0.20 | −10.47 ± 0.20 | −10.48 ± 0.19 |
| switch, V3 (3 runners) | −7.53 ± 0.58 | −8.49 ± 0.61 | −8.42 ± 0.62 |
| switch, x86_64 (6 runners) | −8.11 ± 0.92 | −8.96 ± 1.08 | −8.39 ± 0.75 |
| rust-wasmprinter, N2 | +0.58 ± 0.04 | +0.51 ± 0.04 | +0.56 ± 0.05 |
| rust-wasmprinter, V3 | +0.46 ± 0.09 | +0.36 ± 0.08 | +0.23 ± 0.04 |
| rust-protobuf, V3 | +0.56 ± 0.08 | +0.68 ± 0.21 | −0.11 ± 0.21 |
| mean of 24 programs, N2 | −0.34 ± 0.02 | −0.41 ± 0.02 | −0.42 ± 0.02 |

- switch is the only program that gets clearly faster. rust-wasmprinter gets slower; why is not known.
- On x86_64 two runs of the same code differ by up to 2% per program, so nothing but switch can be judged there.
- Every target of switch only picks a constant, so a table of constants would need no jump at all. Of the 28 programs searched, switch was the only one with a table that could be replaced as a whole, so this was not done.

## A table indexed by a byte has no bounds check (2026-12-24)

`patches/wasmtime-full-table.patch`, `GREENT_CRANELIFT_FULL_TABLE` (`=0` turns it off). A `br_table` replaces an index outside of the table with that of the default target before it jumps. Most interpreters choose the target by an opcode of one byte. A byte is 0 to 255, so with 256 entries, the rest of them filled with the default target, there is nothing to compare or replace. Every value is inside the table, so the CPU does not read outside of it when it speculates either, and the protection against Spectre stays the same.

This is for tables with 64 or more entries whose index is a byte, or a byte plus or minus a constant, which goes into the table. It removes the check at 434 of the 1,227 tables in QuickJS and at 506 of the 3,990 in StarlingMonkey.

Change in time against the change turned off, on GitHub's runners (6 code layouts for QuickJS, 8 for Sightglass):

| | Neoverse-N2 | Neoverse-V3 | x86_64 |
| --- | ---: | ---: | ---: |
| QuickJS, Octane's typescript | -2.99 ± 0.08% | -0.95 ± 0.14% | -3.18 ± 0.49% |
| QuickJS, Octane's raytrace | -1.59 ± 0.07% | -1.34 ± 0.05% | -1.69 ± 0.31% |
| rust-wasmprinter | -0.38 ± 0.04% | -0.20 ± 0.11% | not measurable |
| rust-json | -0.05 ± 0.13% | +0.31 ± 0.16% | not measurable |
| starlingmonkey-markdown | +0.33 ± 0.17% | +0.19 ± 0.10% | not measurable |

- QuickJS ran on 9 N2, 3 V3 and 8 x86_64 runners, Sightglass on 14, 6 and 6. These three are the only Sightglass programs whose machine code changes. "Not measurable": two runs of the same setting differed by more.
- Why starlingmonkey-markdown is slightly slower on arm64 has not been looked into. StarlingMonkey's compiled file grows by 0.05%.

## Functions without a frame record (2026-12-26)

`patches/cranelift-leaf-frame.patch`, `GREENT_CRANELIFT_LEAF_FRAME` (`=0` turns it off), aarch64 and x86_64.

Every wasm function saved the caller's frame pointer (and on aarch64 the return address) on entry and restored it on return, so that a backtrace can walk the stack. Wasmer's LLVM leaves this out in functions that call nothing, which is part of its lead in richards. Now a function that calls nothing and uses no stack (no spills, no saved registers, no arguments on the stack) does not do it either. The frame pointer stays the caller's, so the chain of frames is whole.

- **NOPs take the place of the instructions.** Without them the code after them moves, and that alone made wat-bytecode-interp 10 to 23% slower on the EPYC 7763 and hashset 3% slower on Neoverse V3. With them most of the gain stays.
- **Backtraces.** Walking from the frame pointer would leave out the function that called the one that trapped. The table of trapping instructions now says whether the function has no frame record, in an unused bit of the trap code, and the trap handler then takes the caller from the return address: the link register on aarch64, the top of the stack on x86_64. `tests/leaf_frame.rs` checks this.
- **Sampling profilers.** A profiler that samples by walking frame pointers also skips the caller of a function without a frame record. `leaf_without_frame` of `Module::functions` (`patches/wasmtime-leaf-samples.patch`) tells which functions those are. When the top of a sample is in one, the caller comes from the link register (aarch64) or the top of the stack (x86_64); in other functions neither need be a return address. `tests/leaf_samples.rs` checks this. Outside tools such as `perf record --call-graph fp` still miss the caller, so run with `GREENT_CRANELIFT_LEAF_FRAME=0` under them.
- **What still leaves the caller out:** the backtrace of a run that was stopped while the preemption signal had interrupted such a function (as before in the first and last instructions of any function), and profilers that walk frame pointers.
- A function that reads its frame pointer, stack pointer or return address, or switches stacks, keeps the frame record. So does one that may stop for a garbage collection, since that is a call.

Change in time on GitHub's runners, from having it off (in parentheses: the same code measured again):

| | Runners | dotnet-raytracer | ocaml-raytrace | richards | wat-bytecode-interp |
| --- | ---: | ---: | ---: | ---: | ---: |
| Neoverse N2 | 8 | -2.7% (0.0%) | -1.0% (0.0%) | -1.9% (-0.2%) | -6.3% (-0.1%) |
| Neoverse V3 | 2 | -1.6% (+0.2%) | -1.4% (0.0%) | -1.0% (-0.1%) | -0.8% (0.0%) |
| EPYC 9V74 | 7 | -8.8% (-0.4%) | -2.3% (0.0%) | -2.5% (-1.3%) | -0.1% (-0.5%) |
| EPYC 9V45 | 6 | -4.8% (-0.2%) | -1.4% (0.0%) | +0.5% (-1.0%) | -1.4% (-0.7%) |
| EPYC 7763 | 3 | -4.3% (-0.2%) | -0.4% (+0.1%) | -1.0% (+1.1%) | -0.7% (+6.3%) |
| Xeon 8573C | 4 | -1.0% (-0.3%) | -0.4% (-0.2%) | 0.0% (+0.9%) | -0.5% (-0.2%) |
| Xeon 6975P-C | 8 | -0.4% (0.0%) | -0.1% (+0.1%) | +1.9% (+0.1%) | 0.0% (+0.1%) |

Some programs that looked slower on x86_64 were timed again with 8 copies of each code file, which evens out where a file happens to land in memory (medians over the runners):

| | Runners | cm-online-stats | richards | hashset | rust-protobuf | wat-bytecode-interp |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| EPYC 9V74 | 15 | -2.1% | -2.4% | +0.8% | +0.3% | -2.0% |
| EPYC 7763 | 10 | -0.9% | -2.0% | +0.1% | 0.0% | +1.1% |
| EPYC 9V45 | 4 | +2.3% | +1.0% | +1.1% | +0.6% | -0.1% |
| Xeon 8573C | 4 | -1.1% | -0.1% | +0.6% | -0.2% | 0.0% |
| Xeon 6975P-C | 4 | -1.2% | +0.6% | -0.6% | -0.2% | 0.0% |
| Xeon 8370C | 2 | +3.5% | +1.4% | +0.4% | -0.1% | -5.7% |

cm-online-stats is slower on every EPYC 9V45 and Xeon 8370C, and richards on every 9V45. The cause is not known. The other increases vary in sign between runners or are about 1% or less.

## A pairwise addition is one addp (2026-12-26)

`patches/cranelift-aarch64-addp.patch`, `GREENT_CRANELIFT_ADDP` (`=0` turns it off), aarch64 only.

Wasm has no pairwise addition of two vectors, so a program writes `i8x16.add(i8x16.shuffle(a, b, even lanes), i8x16.shuffle(a, b, odd lanes))`. That was `uzp1`, `uzp2` and `add`; NEON's `addp` does the same in one instruction. The same shape on `i16x8` and `i32x4` is matched too, with the two shuffles in either order. Both shuffles must have the same two inputs.

JSON scanners use this to turn comparisons into bit masks: 64 bytes become one 64-bit mask with four pairwise additions, where `i8x16.bitmask` takes about a dozen instructions for each 16 bytes on aarch64. A loop that only makes five such masks per 64 bytes went from 0.272 s to 0.214 s (-21%) on an Apple M-series core (medians of 5 runs). In the Ayu language's JSON reader on the same kind of machine, the first stage takes 12 to 23% less time and reading and walking a document 3 to 18% less, over 11 files; none got slower. x86_64 has no such instruction for bytes, and its code does not change.

## Trailing zeros and set bits in one instruction (2026-12-27)

`patches/cranelift-aarch64-cssc.patch`, `GREENT_CRANELIFT_CSSC` (`=0` turns it off), aarch64 with FEAT_CSSC.

Arm had no instruction for trailing zeros or for the set bits of a general register: Cranelift reverses the bits and counts leading zeros, and moves the register to a vector, counts each byte's bits, adds them up and moves the sum back. FEAT_CSSC has `ctz` and `cnt`. An Apple M5 has it. On a CPU without it the code is what it was.

`is_aarch64_feature_detected!("cssc")` is not stable in Rust yet, so the CPU is asked with `sysctlbyname` (macOS) or `getauxval` (Linux).

The first pass of Ayu's JSON parser alone, on an Apple M5 Pro: milliseconds for 20 MB, median of 11 runs.

| File | Before | After | |
| --- | ---: | ---: | ---: |
| github_events | 2.11 | 1.97 | -7% |
| twitter | 2.48 | 2.28 | -8% |
| canada | 2.88 | 2.68 | -7% |
| citm_catalog | 2.28 | 2.19 | -4% |
| synthea_fhir | 2.77 | 2.59 | -6% |
| golang_source | 4.50 | 4.07 | -10% |
| string_unicode | 1.93 | 1.86 | -4% |
| random | 3.50 | 3.14 | -10% |
| gsoc-2018 | 2.83 | 2.71 | -4% |

## Constants are not made again in small loops (2026-12-30)

`patches/cranelift-aarch64-loop-const.patch`, aarch64. It has four parts, and `=0` turns each off.

greent's LLVM code ran Sightglass's rust-json in 7% less time than its Cranelift code on Neoverse N2, and 15% less on V3. Most of the difference was in two functions, in short loops that look through a string by 1 or 8 bytes. Cranelift made the same constants again in every round.

- `GREENT_CRANELIFT_TABLE_BASE`: the address of an entry of a static table indexed by a byte, `heap + zext(x + c)`, is `(heap + c) + zext(x)`, as the sum can't wrap. `heap + c` is computed once in front of the loop. The loop that writes JSON strings goes from 10 instructions a round to 7.
- `GREENT_CRANELIFT_LOOP_CONST`: a constant that takes two instructions or more is made once in front of the loop.
- `GREENT_CRANELIFT_SHORT_CONST`: a 64-bit constant such as `0x5c5c5c5c5c5c5c5c` or `0xfefefefefefefeff` takes two instructions, with the immediate of an `orr`, instead of four with `movz` and `movk`.
- `GREENT_CRANELIFT_ALL_BITS`: `x & c == c` is tested as `~x & c == 0`. `c` is then the immediate of a `tst` and needs no register.

A value made outside a loop keeps a register busy in it. Moving constants out of all loops, as the setting `hoist_large_constants` does, slowed some programs down. So this is only for innermost loops without calls and of 16 blocks at most, for up to 6 values in a loop, and until 20 integers are in use in it. In nested loops they are made right in front of the innermost one.

Sightglass's 29 programs, medians over 10 machines:

| | Neoverse N2 (6) | Neoverse V3 (4) |
| --- | --- | --- |
| rust-json | −12.2% | −18.4% |
| Mean of the 29 | −0.45% | −0.67% |

The other programs can't be told from the difference between two runs of the same code, which is within 0.5% for most, and −4.3 to +1.9% for hashset on V3. For rust-json, adding one part to the other three gives, on N2 and V3, −7.2% and −4.6% for the table's address, −2.7% and −1.6% for the constants, and −0.4% on both for the short constants. The code on x86_64 does not change.

## A loaded 32-bit value is a 64-bit one without a copy (2026-12-30)

`patches/cranelift-x64-zext-load.patch`, `GREENT_CRANELIFT_ZEXT_LOAD` (`=0` turns it off), x86_64.

On x86_64 an instruction that writes a 32-bit register clears the upper 32 bits. Cranelift relied on that for the results of additions and the like, but put in a `mov` only to clear the upper half when a loaded value, or one zero-extended from 8 or 16 bits, was used in an address. That `mov` is gone.

Mean over Sightglass's 29 programs (number of machines):

| | |
| --- | --- |
| Intel 6975P (7) | −0.80% |
| Intel 6973P (1) | −0.62% |
| Intel 8573C (2) | −0.22% |
| EPYC 9V74 (4) | −0.44% |
| EPYC 9V45 (4) | −0.39% |
| EPYC 7763 (2) | −0.30% |

For the 7763, with 2 machines, two runs of the same code also differed by −0.31%, so this shows no difference. ocaml-raytrace (1.8 to 3.4%, not on the 9V74), kotlin-richards (2.4 to 3.5% on Intel and the 9V45), dart-deltablue (2.4 to 3.5% on Intel) and rust-wasmprinter (1.7 to 2.7% on Intel) get faster. Some programs get slower: wat-bytecode-interp by 2 to 5% on Intel, dotnet-raytracer by about 0.4 to 1.9% except on the 9V74, and kotlin-richards on the 9V74 and dart-deltablue on the 7763 by about 1%. The main loop of wat-bytecode-interp only loses an instruction; why it takes longer was not looked into.

With only the 8- and 16-bit loads, the mean hardly changed.

## A value still in a register isn't reloaded in the next block (2026-12-30)

`patches/cranelift-aarch64-reload-across.patch` and `patches/cranelift-aarch64-wide-shift.patch`, aarch64 only.

This started from the function of starlingmonkey-markdown that runs a regular expression one instruction at a time. Cranelift stored the instruction it had read to the stack before each dispatch and reloaded it to the same register after it: what is known about the registers that still hold a spilled value (`GREENT_CRANELIFT_RELOAD_COPY`) was forgotten at the start of every block. Three changes:

- **One way in** (`GREENT_CRANELIFT_RELOAD_ACROSS`): a block that only one other leads to starts with what is known at the end of that one.
- **Merges** (`GREENT_CRANELIFT_RELOAD_MERGE`): if at least three quarters of the ways into a block have a value in the same register, and it is reloaded to that register further on, the other ways get a move or a reload. That nothing further on needs the register's old value is computed from the allocated code.
- **Shifts in addresses** (`GREENT_CRANELIFT_WIDE_SHL`): when an index has a known bound, as in `table[i & 63]`, the multiplication by 4 becomes part of the load's address.

The change in time on Sightglass's 29 programs with all three:

| | N2 (7 machines) | V3 (9) |
| --- | --- | --- |
| tinygo-regex | −2.8% | −0.2% |
| cm-online-stats | −2.3% | −0.7% |
| starlingmonkey-markdown | −0.6% | −0.3% |
| kotlin-richards | −0.5% | −0.2% |
| dotnet-raytracer | −0.4% | +0.4% |
| Mean | −0.22% | −0.03% |

hashset takes 1.2% more on V3: the function it measures only loses a second copy of a load, and what follows moves by 4 bytes, so this is its placement. dotnet-raytracer takes 0.4% more on V3, and libsodium-hash3 0.3% more on N2. Compiling a large module takes about 2% more CPU time.

The gap to LLVM on starlingmonkey-markdown (about 7.5% on N2) hardly closed, so the reloads are not its main cause.

x86_64 doesn't get this: the mean stayed within the noise, and kotlin-richards took 6 to 8% more on each of three EPYC 7763.

## A loaded 32-bit value is added to an address without extending it (2026-12-31)

`patches/cranelift-aarch64-add-loaded.patch`, `GREENT_CRANELIFT_ADD_LOADED` (`=0` turns it off), aarch64 only.

Pointers in wasm are 32 bits, so following one means extending the value that was read to 64 bits and adding it to the address of the memory. Cranelift did both in one instruction, `add x0, x20, w0, uxtw`. In LLVM's CPU models that takes two cycles on Neoverse N2 and V3, and `add x0, x20, x0`, which doesn't extend, takes one. `ldr w`, `ldrh` and `ldrb` clear the upper 32 bits, so a value that was just loaded needs no extension. Moves between registers and spills keep all 64 bits. Signed loads are left alone.

This came from comparing starlingmonkey-markdown with LLVM's code, which hardly has this form. 54,000 of its 108,000 such instructions change. The number of instructions stays the same, so no other code moves. Extending inside a load's address (`ldr w0, [x20, w0, uxtw]`) takes four cycles, the same as without, and stays as it was.

The change in time on Sightglass's 29 programs:

| | N2 (15 machines) | V3 (5) |
| --- | --- | --- |
| kotlin-richards | −3.3% | −4.3% |
| richards | −3.2% | −2.4% |
| dart-deltablue | −2.8% | −2.9% |
| starlingmonkey-markdown | −0.7% | −0.7% |
| rust-wasmprinter | −0.7% | −0.1% |
| hoot-earley-boyer | −0.4% | −0.9% |
| ocaml-raytrace | −0.5% | −0.7% |
| Mean | −0.43% | −0.50% |

Nothing gets slower beyond the noise.

### Nor are the results of 32-bit arithmetic extended

`patches/cranelift-aarch64-add-computed.patch`, `GREENT_CRANELIFT_ADD_COMPUTED` (`=0` turns it off). A 32-bit `iadd`, `isub`, `imul`, `band`, `bor`, `bxor`, `ishl` or `ushr` becomes a 32-bit instruction, which clears the upper 32 bits, so its result is added without extending it too. That changes half of the 54,000 adds that were left in starlingmonkey-markdown. Arguments, results of calls and of `select` are left alone.

The change in time from the change above:

| | N2 (14 machines) | V3 (6) |
| --- | --- | --- |
| richards | −0.8% | −1.0% |
| dart-deltablue | −0.6% | −0.8% |
| ocaml-raytrace | −0.2% | −0.8% |
| starlingmonkey-markdown | −0.2% | −0.5% |
| tinygo-regex | −0.4% | −0.2% |
| Mean of the 29 | −0.11% | −0.19% |

Only hex-simd is slower: measured again, it takes 0.26% more on N2 (48 machines) and 0.43% more on V3 (12), as medians, where two runs of the same code differ by 0.1%. In the function it measures only one instruction outside the loops changed, and the reason isn't known.

## Two float comparisons as masks (2026-12-26)

`patches/cranelift-x64-cmp-mask.patch`, `GREENT_CRANELIFT_CMP_MASK` (`=0` turns it off), x86_64 only.

When `a < b && c < d` is a value of 0 or 1 and not a branch, Cranelift made a `ucomiss` and a `seta` for each comparison and combined them in general registers. Now two `cmpltss` leave masks in float registers, an `andps` combines them, and one `movd` moves the result to a general register. It is 0 or 1 from the start, so it needs no `movzbl`. The answer for a NaN is the same. Comparisons that a branch uses are as before.

`example25` of gcc-loops is such a loop, and it had most of the difference on Intel that the section on addresses in loops mentions. On a Xeon 6975P-C it went from 584 to 334 thousand cycles (307 with Wasmer's default options).

Change in the time of gcc-loops on GitHub's runners, from having it off:

| | Runners | On | The same code | Wasmer's default |
| --- | ---: | ---: | ---: | ---: |
| Xeon 6975P-C | 3 | -9.7% | -0.4% | -10.0% |
| Xeon 8573C | 4 | -8.2% | -0.4% | -7.7% |
| Xeon 8370C | 1 | -2.4% | +0.4% | -1.4% |
| EPYC 9V45 | 4 | -4.4% | -0.3% | -2.8% |
| EPYC 9V74 | 3 | -3.3% | -0.2% | +1.7% |
| EPYC 7763 | 5 | -2.6% | -0.3% | +1.1% |

Of Sightglass's 29 programs the machine code changes only in gcc-loops, tinygo-regex and hoot-earley-boyer, and the times of the last two cannot be told from those of the same code measured again. hoot-earley-boyer took 16% longer on one EPYC 9V45. Measured again on 20 runners (2 of them 9V45) with 8 copies of each code file, that did not happen, and the medians differed by -0.4 to +0.5%. The cause of the slow result is not known.

## Addresses in loops that count between constants (2026-12-26)

`patches/cranelift-loop-address.patch`, `GREENT_CRANELIFT_LOOP_ADDRESS` (`=0` turns it off), aarch64 and x86_64.

A C loop over static arrays often becomes a wasm loop that counts from a negative number up to 0 and adds a constant for each array to make an address. The sum has 32 bits and might wrap, so Cranelift made it with an `add` or two for each access.

When the start, the step and the end are constants, the values of the count are known. If the sum does not wrap for any of them, `heap + zext(i + c)` is `(heap + c) + sext(i)` (`src/loop_address.rs`). On aarch64 `heap + c` is made once before the loop (6 for a loop at most), and on x86_64 `c` goes into the instruction. The loop of gcc-loops's `example1` goes from 16 instructions to 10 on aarch64. Wasmer's LLVM makes 11 with its default options.

Change in the time of gcc-loops on GitHub's runners, from having it off:

| | Runners | On | The same code | Wasmer's default |
| --- | ---: | ---: | ---: | ---: |
| Neoverse N2 | 10 | -13.3% | 0.0% | -14.0% |
| Neoverse V3 | 2 | -5.1% | 0.0% | -5.7% |
| EPYC 9V74 | 4 | -8.9% | +0.2% | -7.0% |
| EPYC 7763 | 1 | -6.6% | +0.2% | -5.0% |
| EPYC 9V45 | 1 | +0.8% | -0.6% | -1.8% |
| Xeon 8370C | 1 | -4.6% | +0.1% | -6.3% |
| Xeon 8573C | 1 | -0.2% | +0.4% | -7.6% |
| Xeon 6975P-C | 2 | +2.8% | -3.2% | -12.7% |

V3 was measured with a prototype that did not yet handle loops that compare `i` itself with the end. There were only 2 runners with a Xeon 6975P-C, where the same code differs by 3%, so nothing can be said about it. The section on two float comparisons explains what is left of the difference on Intel.

It applies only to loops whose start and end are constants. Of Sightglass's 29 programs on aarch64, the machine code changes in 16: apart from gcc-loops only in 1 to 5 functions such as `dlmalloc`, and their times cannot be told from those of the same code measured again.

## An atomic store is an xchg (2026-12-25)

`patches/cranelift-x64-store-xchg.patch`, `GREENT_CRANELIFT_STORE_XCHG` (`=0` turns it off), x86_64 only.

A later load must not overtake one of wasm's atomic stores. Cranelift put an `mfence` after the `mov`, which takes long. One `xchg` stores and keeps the same order, and is what LLVM and GCC use.

This is not only for programs that use threads a lot. Built for `wasm32-wasip1-threads`, wasi-libc's `malloc` and `free` take a lock on every call and release it with an atomic store, also when the program never starts a thread.

Change in time on GitHub's x86_64 runners from having it off (4 Intel, 8 AMD; from start to exit, compiling included):

| | Xeon 6975P-C | EPYC 7763 | EPYC 9V74 | EPYC 9V45 |
| --- | ---: | ---: | ---: | ---: |
| Build and sum a tree of a million boxes | −21.8% | −36.6% | −36.9% | −45.7% |
| Fill a `BTreeMap` with 400,000 strings | −20.1% | −22.5% | −26.7% | −34.9% |
| Build the tree, then read it in 8 threads | −19.5% | −34.4% | −35.7% | −43.9% |
| Build trees in 4 threads | −26.2% | −26.8% | −30.4% | −33.7% |
| Build the tree, built for `wasm32-wasip1` (no threads) | −0.1% | +0.2% | +0.3% | −0.1% |
| `stress sleepers 10000 30` | −0.2% | 0.0% | −1.0% | −2.0% |
| `stress spawn 10000` | −3.7% | −1.4% | −1.2% | −0.2% |

The same machine code measured again differed by up to 2.1% in the first five.

## Short jumps, the place of small loops, and the check on entry (2026-12-25)

x86_64 only. There are four switches, each turned off with `=0`.

- `patches/cranelift-tighten.patch`
  - `GREENT_CRANELIFT_SHORT_JUMPS`: a jump on x86_64 has a 2-byte form for targets within about 127 bytes. Cranelift always used the forms of 5 and 6 bytes.
  - `GREENT_CRANELIFT_FIT_LOOPS`: when an innermost loop that fits in 64 bytes (a cache line) would span two lines, padding in front of it puts it in one. A function with such a loop starts at a multiple of 64 bytes.
  - `GREENT_CRANELIFT_SHORT_ADD`: adding a constant that fits in a byte uses the form with a 1-byte constant. It took 4 bytes before.
- `patches/cranelift-x64-stack-check.patch`, `GREENT_CRANELIFT_X64_SLACK`: to check the stack on entry, a function with a frame of at most 4 KiB compares `rsp` with the limit in memory, instead of loading the limit and adding the size of the frame: two instructions instead of four. Going past the limit by that much is safe for the same reason as with `STACK_SLACK` on arm64.

The first two happen in one pass after all the code of a function is emitted (`MachBuffer::tighten`). Shorter jumps move the loops, and padding changes how far the jumps go, so they have to be decided together. The pass starts with every jump short, takes back those that do not reach, and repeats until nothing changes.

Change in time on GitHub's x86_64 runners against the same code with all four switches off (8 code layouts; 11 Intel and 9 AMD machines). "Same code" is the code with the switches off, measured again.

| | Intel | same code | AMD | same code |
| --- | ---: | ---: | ---: | ---: |
| mean of 31 programs | -0.99% | +0.02% | -1.25% | +0.07% |
| shootout-sieve | -10.33 ± 1.41% | +0.09 ± 0.44% | -19.47 ± 2.18% | -0.80 ± 0.50% |
| shootout-ackermann | -6.94 ± 1.07% | +0.07 ± 0.16% | -8.87 ± 0.59% | +0.17 ± 0.28% |
| wat-bytecode-interp | -2.22 ± 0.67% | +0.12 ± 0.51% | -4.20 ± 1.03% | +0.63 ± 1.31% |
| rust-json | -2.03 ± 0.32% | -0.04 ± 0.19% | -2.21 ± 0.17% | -0.37 ± 0.08% |
| shootout-heapsort | -1.63 ± 0.13% | -0.14 ± 0.10% | +1.91 ± 0.47% | -0.04 ± 0.06% |
| shootout-fib2 | +2.01 ± 0.35% | +0.70 ± 0.35% | -2.17 ± 0.96% | -0.54 ± 0.25% |

Some programs get slower. fib2 takes about 2% longer on Intel: the slowest of the 8 layouts takes the same time as before, but the fastest ones no longer occur. heapsort takes about 2% longer on AMD, about 3% on the EPYC 9V74 and 0.5% on the 7763; the cause is not known.

Machine code gets 4.0% smaller (28 programs in all, without starlingmonkey). Compile time grows by 1.25% (+0.24% between two runs of the same code).

## Multiplies by 3, 5 and 9 take a lea (2026-12-25)

`patches/cranelift-mul-lea.patch`, `GREENT_CRANELIFT_MUL_LEA` (`=0` turns it off), x86_64 only. An `imul` takes 3 cycles. `x * 9` is `x + x * 8`, which is one `lea`, and the same goes for 3 and 5. For one of these times a power of two (6, 10, 12, 24 and so on), a shift follows the `lea`. Such multiplies come from arrays with elements of 12 or 24 bytes, and from hash functions.

Change in time on GitHub's x86_64 runners against the same code with the switch off (8 code layouts; 10 Intel and 10 AMD machines). "Same code" is the code with the switch off, measured again.

| | Intel | same code | AMD | same code |
| --- | ---: | ---: | ---: | ---: |
| gcc-loops | -0.71 ± 0.18% | -0.31 ± 0.17% | -1.61 ± 0.74% | -0.11 ± 0.68% |
| hashset | -0.69 ± 0.25% | +0.27 ± 0.20% | +0.70 ± 1.08% | +0.81 ± 1.51% |
| shootout-sieve | +0.18 ± 0.14% | +0.24 ± 0.10% | +1.71 ± 0.69% | +0.52 ± 0.44% |

The machine code of all 29 Sightglass programs changes, but none of the other 26 clearly changes by more than two runs of the same code differ. In shootout-sieve, only the functions that format text and parse numbers changed, not the sieve itself. Compile time stays the same.

## The address of the next element takes one addition (2026-12-24)

`patches/cranelift-or-sum.patch`, `GREENT_CRANELIFT_OR_SUM` (`=0` turns it off). A heap compares elements `2i` and `2i + 1` of an array. `2i` is even, so compilers write the second index as `2i | 1`. Cranelift did not see an addition there and computed the second address from the start. When the low bits of `x` are known to be zero, `x | c` is now treated as `x + c`, and a constant is added to the address of element `x`: one instruction instead of three on x86_64, and instead of two on arm64.

This is done only if `x` is the result of a left shift, or is one on every way into its block.

Change in time on GitHub's runners against the same code with the switch off (8 code layouts; 6 Intel, 5 AMD, 7 N2 and 2 V3 machines):

| | Intel | AMD | Neoverse-N2 | Neoverse-V3 |
| --- | ---: | ---: | ---: | ---: |
| shootout-heapsort | -2.03 ± 0.20% | -2.09 ± 0.12% | -0.59 ± 0.12% | -2.34 ± 0.09% |

The machine code of two more Sightglass programs changes, tinygo-regex and starlingmonkey-markdown. Neither changes by more than two runs of the same code differ. Compile time stays the same (+0.04 ± 0.02%).

## Stack arguments are read with the size they were written with (2026-12-24)

`patches/cranelift-stack-arg-size.patch`, `GREENT_CRANELIFT_STACK_ARG` (`=0` turns it off), x86_64 only. A caller writes an `i32` argument that does not fit in the registers with 4 bytes, but the callee read it with 8. The CPU passes a write that is still on its way to the cache on to a later read only if the read is not larger, so the callee waited. In rust-protobuf, the function that grows a vector spent about half of its samples there on AMD (EPYC 7763 and 9V74). The same holds for return values on the stack. On x86_64, Wasm functions with about five or more integer arguments have some of them on the stack. arm64 already used the same size.

Change in time against the change turned off, on GitHub's x86_64 runners (8 code layouts; 7 Intel and 13 AMD runners):

| | All | Intel | AMD |
| --- | ---: | ---: | ---: |
| tinygo-regex | -1.12 ± 0.53% | -1.11 ± 1.11% | -1.13 ± 0.58% |
| libsodium-keygen | -0.99 ± 0.27% | -0.17 ± 0.34% | -1.43 ± 0.32% |
| starlingmonkey-markdown | -0.58 ± 0.29% | -0.77 ± 0.48% | -0.47 ± 0.37% |
| rust-wasmprinter | -0.48 ± 0.16% | -0.07 ± 0.31% | -0.69 ± 0.16% |
| dotnet-raytracer | -0.38 ± 0.10% | -0.49 ± 0.25% | -0.33 ± 0.10% |
| rust-protobuf | -0.31 ± 0.13% | +0.12 ± 0.29% | -0.54 ± 0.09% |

- Of the 29 programs, none is measurably slower. The largest increase is wat-bytecode-interp (+0.86 ± 0.40%), where two runs of the same setting differ by +0.88 ± 0.47%.
- Compile time does not change.

## The address of a static table is part of the load (2026-12-24)

`patches/cranelift-wide-sum.patch`, `GREENT_CRANELIFT_WIDE_SUM` (`=0` turns it off), x86_64 only. `TABLE[byte]` on a static table is `load(zero_extend(byte + TABLE))` in Wasm code, with a 32-bit sum. An x86_64 load can add a constant itself, but only to a 64-bit sum, and the 32-bit one could wrap around, so Cranelift used an extra instruction. When the largest value of the index is easy to see (a loaded byte or 16-bit value, a mask, a right shift, or a sum or left shift of these) and adding the constant can't wrap, the sum is now taken in 64 bits. arm64 loads can't add such a constant, and its code does not change.

Change in time against the change turned off, on GitHub's x86_64 runners (8 code layouts; 5 Intel and 15 AMD runners):

| | All | Intel | AMD |
| --- | ---: | ---: | ---: |
| rust-json | -1.27 ± 0.20% | -1.95 ± 0.56% | -1.04 ± 0.16% |
| hex-simd | +1.95 ± 0.36% | +0.21 ± 0.29% | +2.53 ± 0.36% |

- rust-json gains in serde_json's string escaping, which looks up every byte in a table: profiles on 8 runners show 3 to 37% fewer samples in that function.
- hex-simd loses in a loop that the change does not touch: its instructions are the same, in the same order, with other registers. The loop with the table lookup takes almost no time there. Why the other registers are slower on AMD has not been looked into.
- Of the other 12 programs measured, none changes by more than 0.25%, except libsodium-hash3 (+0.40 ± 0.40%), where two runs of the same setting differ by as much. Compile time does not change.

## A value from right before a branch is used after it too (2026-12-24)

`patches/cranelift-branch-values.patch`, `GREENT_CRANELIFT_BRANCH_VALUES` (`=0` turns it off). Cranelift computes cheap values such as `x | 1` or `x + 4` again in every block that uses them. That keeps registers free, but right after a mispredicted branch the next computation waits for that one instruction. heapsort branches on which of two children is larger, which is mispredicted about half of the time, and computed the right child's index `x | 1` again after the branch. In loops with up to 16 blocks, a value from the block that branches is now used as it is.

Change in time against the change turned off, on GitHub's runners (8 code layouts; 16 N2 and 4 V3 runners):

| | Neoverse-N2 | Neoverse-V3 |
| --- | ---: | ---: |
| shootout-heapsort | -0.91 ± 0.04% | -0.90 ± 0.06% |
| rust-json | -0.45 ± 0.12% | 0.00 ± 0.17% |
| dotnet-raytracer | -0.20 ± 0.04% | -0.09 ± 0.08% |
| mean of the 27 programs whose code changes | -0.04 ± 0.01% | -0.01 ± 0.05% |

- Nothing is measurably slower. On x86_64 (6 runners) two runs of the same setting differ by more than the change does.
- QuickJS's typescript and raytrace change by -0.20 ± 0.09% and -0.08 ± 0.05% on N2 and by +0.26 ± 0.14% and +0.09 ± 0.01% on V3 (2 runners), not much more than two runs of the same setting (up to 0.13%).
- In whole functions, not only in small loops, registers run out: QuickJS takes 4 to 9% more time on N2 and 7 to 9% more on V3, and xchacha20 3.2% more on V3.

## A loop's bound and next value stay in registers (2026-12-24)

`patches/cranelift-loop-keep.patch`. Cranelift computes cheap operations with a constant again in each block that uses them, to keep registers free. In a small loop that can cost an instruction per iteration. Comparing with Wasmer 7.6.0 on gcc-loops showed two cases, now left out:

- **The bound** (`GREENT_CRANELIFT_LOOP_BOUND=0` turns it off): in `i != (n & ~3)`, the `and` was done again in every iteration. A compare in a loop of at most 16 blocks now takes a value from outside of the loop from its register. Not with `GREENT_CPU` or a detected CPU of Neoverse-V3.
- **The next value** (`GREENT_CRANELIFT_LOOP_EXIT=0` turns it off): when `i + 4` is used right after the loop, computing it again there kept the old `i` too, which took a `mov` in every iteration. Only for innermost loops of at most 16 blocks. This is the change removed on 2026-12-19 ("Removed (2026-12-19)" below), which had not been timed on Neoverse then.

Change in run time (%, over 8 code positions, ± is the standard error between runners). The columns are the prototype with the settings that each CPU now gets:

| | N2, both (16 runners) | V3, next value only (4 runners) | x86_64, both (6 runners) |
| --- | ---: | ---: | ---: |
| gcc-loops | −1.62 ± 0.02 | −1.22 ± 0.10 | −1.51 ± 0.94 |
| libsodium-hash3 | −0.20 ± 0.03 | −0.08 ± 0.02 | −7.01 ± 1.00 |
| hex-simd | −0.72 ± 0.13 | +0.34 ± 0.33 | +0.99 ± 0.35 |
| tinygo-regex | +0.17 ± 0.07 | +0.62 ± 0.06 | −0.35 ± 1.71 |
| libsodium-core5 | +0.23 ± 0.02 | −0.16 ± 0.05 | +0.12 ± 0.34 |
| mean of 28 programs | −0.11 ± 0.01 | −0.02 ± 0.03 | −0.31 ± 0.12 |

- On V3 the bound makes gcc-loops 1.4% faster but libsodium-hash3 2.2% slower, although its loop has one instruction less per iteration. Why is not known.
- With outer loops included, the next value made shootout-xchacha20 0.9% slower on V3: its outer loop is short of registers, and more values went to the stack.
- On x86_64 the same setting twice differs by about 1% per program, so only libsodium-hash3 is clear there.
- An earlier form kept every logical operation with a constant from outside of a loop. It made hashset 5 to 7% slower on V3 through mispredicted branches. Limited to compares, hashset's change is within the noise (+0.2 ± 0.4% on V3).

## A multiply by 2^k + 1 as one add (arm64, 2026-12-22)

`patches/wasmtime-mul-add.patch`, `GREENT_CRANELIFT_MUL_ADD` (`=0` turns it off). A multiply by 2^k + 1, such as 3, 5, 9 or 17, is now `add w0, w0, w0, lsl #3` instead of `mov w1, #9` and `mul w0, w0, w1`, as LLVM does it. Sightglass's hashset multiplies by 9 in its hash.

6 programs, on 8 arm64 GitHub runners, over 8 code positions. Change in run time (%, ± on N2 is the standard error between runners). "Two-instruction forms too" also changes 6 or 24 (an add and a shift) and 7 or 31 (a shift and a subtract):

| | N2 (7 runners): as adopted | N2: two-instruction forms too | N2: same setting twice | V3 (1 runner): as adopted | V3: two-instruction forms too | V3: same setting twice |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| hashset | −0.98 ± 0.02 | −1.03 ± 0.02 | −0.04 ± 0.04 | −8.78 | −9.03 | −1.01 |
| gcc-loops | −0.52 ± 0.04 | −0.49 ± 0.04 | −0.03 ± 0.04 | −0.45 | −0.46 | +0.11 |
| starlingmonkey | +0.02 ± 0.12 | +0.26 ± 0.09 | −0.24 ± 0.09 | +0.03 | −0.04 | −0.47 |
| rust-json | +0.03 ± 0.13 | +0.11 ± 0.15 | +0.13 ± 0.19 | −0.11 | −0.23 | +0.21 |
| rust-protobuf | +0.12 ± 0.37 | −0.26 ± 0.21 | +0.05 ± 0.44 | −0.11 | −0.42 | −0.15 |
| rust-wasmprinter | +0.07 ± 0.06 | +0.10 ± 0.05 | −0.08 ± 0.04 | +0.35 | +0.16 | +0.18 |

- All 29 programs were timed with the two-instruction forms too (4 runners each of N2 and V3). The mean is −0.01 ± 0.03% on N2 and −0.26 ± 0.03% on V3; hashset on V3 is −7.13 ± 0.45%.
- The two-instruction forms do not save an instruction. They made no other program faster, and starlingmonkey a little slower on N2, so they were left out.
- Where the product is added to something, it is still one `madd`.
- In these measurements the bytes that move the code sit between functions. Before, they were `nop`s at the start of each function, which run, so hashset, which calls small functions many times, looked slower than it is.

## The low 32 bits of a value as a `mov` (arm64, 2026-12-22)

`patches/wasmtime-mask-mov.patch`, `GREENT_CRANELIFT_MASK_MOV` (`=0` turns it off). `x & 0xffffffff` is now `mov w0, w1` instead of `and x0, x1, #0xffffffff`, as LLVM does it. The result and the code size are the same, and it is faster on CPUs that do such a `mov` without an execution unit. The rules that make a shift and a mask one instruction (`GREENT_CRANELIFT_MASK32`) still come first.

Sightglass's 29 programs, on 8 arm64 GitHub runners, over 8 code positions. Change in run time (%, ± is the standard error between runners):

| | Neoverse N2 (4 runners) | Neoverse V3 (4 runners) |
| --- | ---: | ---: |
| keccak | −0.14 ± 0.04 | −1.99 ± 0.02 |
| mean of 29 | +0.02 ± 0.04 | −0.00 ± 0.04 |
| mean of 29 (same setting twice) | −0.01 ± 0.02 | +0.02 ± 0.02 |

- keccak's `keccak_core` has 249 of these masks.
- switch read +1.03 ± 0.59 (N2) and +2.11 ± 0.90 (V3), but the machine code of the function it times is the same with and without the change. Only `__multi3` differs, which is not called while timing. With the same setting twice, switch still varies by +0.71 ± 0.40 on V3.
- The difference in compile time (−0.3%) is smaller than between two runs of the same setting (+0.8%).

## A setting to build large constants once, in front of a loop (arm64, 2026-12-22, off by default)

`patches/wasmtime-hoist-large-constants.patch` adds the Cranelift setting `hoist_large_constants`; greent turns it on with `Options::hoist_large_constants`, or `GREENT_HOIST_LARGE_CONSTANTS=true` for the CLI. Cranelift builds integer constants again in each block that uses them. With the setting, a constant that does not fit in 16 bits (nor does its complement) is built once in front of a loop, like other computations that do not change in it. On arm64 such a constant often takes 2 to 4 instructions. In exchange it takes a register for the whole loop.

In Ayu's ayu-bench (Apple M5 Pro, median of 7, two alternated rounds), `results` went from 2.2 / 2.1 ms to 1.6 / 1.6 ms (−26%). No other program changed by more than the noise.

Sightglass's default suite of 29 programs, on 8 arm64 GitHub runners, over 8 code positions. Change in run time (%, ± on N2 is the standard error between runners):

| | Neoverse N2 (7 runners) | Neoverse V3 (1 runner) |
| --- | ---: | ---: |
| rust-json | −3.66 ± 0.17 | −1.20 |
| starlingmonkey | +1.63 ± 0.13 | +2.29 |
| tinygo-regex | +1.47 ± 0.03 | +1.92 |
| mean of 29 | −0.03 ± 0.01 | +0.24 |
| mean of 29 (same setting twice) | +0.01 ± 0.02 | +0.11 |

- Some programs get slower and the mean does not improve, so it is off by default.
- Compiling takes 0.6% longer.
- It is a Cranelift setting and not an environment variable, so an embedder can choose it in code, and it is part of the key of the cache of compiled code.
- Not rebuilding adds and subtracts of constants either was tried too. It made some of Ayu's benchmarks faster and others slower, so it was left out.

## `icmp (band a b), 0` as one `tst` (brought back, 2026-12-22)

`patches/wasmtime-test-band.patch`, `GREENT_CRANELIFT_TEST_BAND` (`=0` turns it off). The change dropped on 2026-12-19 as "no time difference" (see "Removed (2026-12-19)" below) is back: when `a & b` is compared with 0, arm64 uses `tst a, b` (signed conditions only) and x86_64 `test a, b`, instead of an `and` and a `cmp`.

When it was dropped, it had been measured on QuickJS and Sightglass. Ayu's standard library JSON tests byte classes as bit sets (`found.bit_and(...) != 0`), where it does help. Timing Ayu's JSON over the 31 greent changes between the greent Ayu used (c70033) and main narrowed the loss to the change that dropped it (#215), and its switches split that further. Ayu's ayu-bench (Apple M5 Pro, greent at #214, median of 7, two rounds):

| | on | `TEST_BAND=0` | `REMAT_LOOP_EXIT=0` |
| --- | --- | --- | --- |
| `arrays` | 4.0 / 3.9 ms | 4.1 / 4.1 ms | 3.9 / 4.0 ms |
| `json_twitter` | 13.7 / 13.1 ms | 14.6 / 14.5 ms | 13.2 / 13.5 ms |
| `json_github` | 13.3 / 13.2 ms | 13.9 / 13.9 ms | 13.0 / 13.1 ms |

`REMAT_LOOP_EXIT`, dropped at the same time, makes no difference for Ayu either and stays out.

## The signed overflow check as `adds` and `b.vs` by default (arm64, 2026-12-22)

`patches/wasmtime-sadd-overflow-default.patch`. `GREENT_CRANELIFT_SADD_OVERFLOW` (see "Function entry and exit on aarch64, and signed overflow checks" below) is now on by default; `=0` turns it off.

The slowdown of Ayu's `arrays` that turned it off on 2026-12-07 no longer happens with today's greent. Ayu's ayu-bench (Apple M5 Pro, `AYU_NO_CACHE=1`, one run per setting, about ±3% noise):

| | off | on |
| --- | --- | --- |
| `arrays` | 4.3 ms | 3.8 ms |
| `json_twitter` | 14.3 ms | 13.2 ms |
| `json_github` | 14.1 ms | 13.6 ms |
| `fib` | 85.0 ms | 86.6 ms |

The other benchmarks did not change. None of the 29 Sightglass programs has a check of this shape, so their machine code is byte-identical with it on (checked on 8 GitHub arm64 runners).

## Two spills to adjacent stack slots as one stp (arm64, 2026-12-22)

`patches/wasmtime-pair-spills.patch`, `GREENT_CRANELIFT_PAIR_SPILLS` (`=0` turns it off). When a spill that the register allocator inserted (a store of a register to a stack slot) is emitted, it is joined with another spill to the adjacent slot within the next 8 items of the same block into one `stp`: either the earlier spill moves down to the later one, or the later one moves up. They are not joined when a call, a safepoint or the end of the block is in between, or when an instruction in between touches the register or the slot. x86_64 has no such instruction, and its code does not change.

A `ldr` of one 8-byte half of a `stp` right after it does not take the stored value and waits for the store. A profile on an arm64 runner showed libsodium-hash3 1% to 3% slower from this in some layouts. So two spills are not joined when either slot is reloaded within 24 items after them, or when the block ends within 24 items (the next block may reload it).

In Sightglass's keccak, `keccak_core` goes from 4,811 instructions to 4,720 (Wasmer: 4,588). The code of 24 of the 29 programs changes, and is 0.04% smaller on average and at most 0.9%.

GitHub's arm64 runners are now a mix of Neoverse-N2 and Neoverse-V3. Sightglass's default suite of 29 programs, on 5 N2 and 3 V3 runners, over 8 code layouts. Change in run time (%, the mean over the 8 layouts on each runner; ± is the standard error over the runners):

| | Neoverse-N2 | Neoverse-V3 |
| --- | ---: | ---: |
| keccak | −2.00 ± 0.04 | +0.26 ± 0.05 |
| hashset | −0.13 ± 0.05 | −1.33 ± 0.38 |
| hex-simd | −0.29 ± 0.17 | −1.14 ± 0.51 |
| hoot-earley-boyer | −0.32 ± 0.01 | +0.01 ± 0.04 |
| libsodium-hash3 | +0.03 ± 0.04 | −0.15 ± 0.10 |
| tinygo-regex | +0.13 ± 0.03 | −0.19 ± 0.11 |
| rust-json | −0.04 ± 0.05 | +0.13 ± 0.03 |
| mean of 29 | −0.11 ± 0.01 | −0.05 ± 0.03 |

- keccak is 0.26% slower on V3. A profile on V3 shows less time in the spill and reload instructions, and the added time spread thinly over the other instructions; no single place was found.
- tinygo-regex (N2) and rust-json (V3) are 0.13% slower.
- Compile time does not change (−0.04%).

Tried and not used:

- Two reloads from adjacent slots as one `ldp`: a `ldp` of slots written one at a time just before waits for the stores, and in a loop, a slot written at the end of one pass is read at the start of the next. Avoiding both left no reload pairs in keccak, and nothing was faster. Before that, keccak was 2.9% faster on N2 and 1.2% slower on V3.
- Moving the later spill up only, never the earlier one down: keccak (N2) was only 0.57% faster.

## Cranelift code generation fixes (2026-12-06)

`patches/wasmtime-cranelift-codegen.patch`. Each change has an environment variable to turn it off (`=0`) for comparison.

- `GREENT_CRANELIFT_EDGE_SINK`: QuickJS's dispatch materialized JS_UNDEFINED (`0x3_0000_0000`) and stored it to a stack slot on every dispatch, because one of its ~250 targets takes it as a block argument and lowering defines every block-call argument in the predecessor. Constant and single-use integer ALU arguments of a critical edge are now lowered in the edge block.
- `GREENT_CRANELIFT_SMALL_BR_TABLE`: a `br_table` whose targets form at most 3 runs before the default becomes compares and branches instead of a jump table (indirect branches in qjs: 852 to 457; LLVM: 393). All ISAs.
- `GREENT_CRANELIFT_CMP_CONST` (aarch64): compare against the neighbouring constant when it is cheaper to materialize (`x >= 0xfffffff700000000` becomes `x > 0xfffffff6ffffffff`, one `movn`).
- `GREENT_CRANELIFT_MASK_CMP`: `(x & -(1<<s)) cmp k` became `(x >> s) cmp (k >> s)` when `k >> s < 4096` (removed on 2026-12-19, below).
- `GREENT_CRANELIFT_CMN` (aarch64): compares against `-n` use `cmn #n`.
- `GREENT_CRANELIFT_LICM_MAX_BLOCKS=N` (off by default): hoist nothing out of loops with more than N blocks.

The compile cache key includes every `GREENT_CRANELIFT_*` variable (2026-12-07), so a module compiled with other switches is not reused. Code precompiled with `Program::precompile` keeps the switches it was compiled with; they are not read when it is loaded.

Apple M5 Pro, one worker, instructions retired (cycles were noisy; min of 5):

| | raytrace ×40 | typescript ×4 | zstd -12 -T1 |
| --- | --- | --- | --- |
| before | 28.23 G | 100.23 G | 12.41 G |
| defaults | -4.9% (cycles -0.9%) | -7.4% (cycles -1.3%) | -0.8% |
| + LICM_MAX_BLOCKS=1000 + THREADED=post-shared | -6.1% (cycles -3.5%) | -9.2% (cycles -4.3%) | -0.9% |
| LLVM | -12.8% (cycles -11.0%) | -16.7% (cycles -12.7%) | -21.2% |

- Turning LICM off altogether made zstd +26% instructions, hence the limit on loop size only.
- What remains against LLVM is mostly register allocation (about 2.5 times as many stack reloads), block layout (about 12k more unconditional branches) and missing aarch64 fusions (`subs`, `tbz`).

## Function entry and exit on aarch64, and signed overflow checks (2026-12-07)

Also in `patches/wasmtime-cranelift-codegen.patch`. `ONE_SP` is on by default and off with `=0`; `SADD_OVERFLOW` is on by default since 2026-12-22 and off with `=0` (see "The signed overflow check as `adds` and `b.vs` by default" above; the history is in "Why SADD_OVERFLOW is off by default" below).

- `GREENT_CRANELIFT_ONE_SP` (aarch64): the prologue stored the frame record (FP, LR) and then each pair of callee-saved registers with a pre-indexed push (`stp ..., [sp, #-16]!`), and the epilogue popped them the same way. Each push or pop writes `sp`, the next one waits for it, and every call goes through them. The prologue now makes room for all of them with one `sub sp` and stores them at offsets, and the epilogue ends with one `add sp`; the frame layout is unchanged. Not with a tail call that resized the argument area, nor with `PreserveAll`. The CFI is stale for the two instructions between `sub sp` and `add x29`. From right after `add x29` the CFA is given by x29 (fixed on 2026-12-19: it was off by the size of the saved registers until the stack limit was checked, so a profiler or debugger that stopped there could not find the caller). Going back to a pre-indexed push for FP and LR alone also gets the CFI right, but a recursive `fib` then takes 33% more cycles, as many as with `ONE_SP` off, so that was not done (QuickJS and Sightglass showed no difference).
- `GREENT_CRANELIFT_SADD_OVERFLOW` (aarch64): the signed overflow check of `s = a + b` written as `((a ^ s) & (b ^ s)) < 0` (how Ayu writes it in wasm, which has no overflow flag) becomes `adds` and `b.vs`; the `adds` also gives `s`.

A recursive `fib` in assembly on an Apple M5 Pro: Cranelift's code took 28 ms, the same code with one `sp` update each way 19 ms, and LLVM's 21 ms.

Ayu's `parallel` (`fib(35)` in 8 tasks), medians of 30 runs:

| | 1 worker | 18 workers |
| --- | --- | --- |
| before | 245.9 ms | 34.4 ms |
| SADD_OVERFLOW | 236.6 ms | 30.5 ms |
| both | 179.8 ms | 24.7 ms |
| LLVM | 173.9 ms | 24.0 ms |
| Go | 154.9 ms | 20.0 ms |

Other guests, medians of 5 runs including compilation (code cache off):

| | before | after |
| --- | --- | --- |
| zstd -12 -T1 | 1281 ms | 1159 ms (-9.5%) |
| zstd -12 -T8 | 409 ms | 392 ms (-4.3%) |
| qjs typescript ×4 | 4410 ms | 4318 ms (-2.1%) |
| qjs raytrace ×20 | 626 ms | 594 ms (-5.2%) |
| qjs richards ×20 | 128 ms | 122 ms (-4.2%) |
| qjs deltablue ×20 | 153 ms | 154 ms (+0.8%) |

### Why SADD_OVERFLOW is off by default

Ayu's `arrays` (`push`, `map`, a filter on `x % 2 == 0`, a sum in reverse order) became about 2x slower. Measured part by part, the best of 9 runs (Apple M5 Pro, 1 worker):

| | Off | On |
| --- | --- | --- |
| `map` (closure `x * 3 + r`) | 4.0 ms (IPC 6.1) | 8.0 to 13.8 ms (IPC 2.4) |
| Sum in reverse order | 1.81 ms | 1.54 ms |

Only the closure changed in `map`: `mul; madd; eor; eor; and; cmp; b.lt` became `mul; adds; b.vs`, four instructions fewer. Cycles still roughly doubled, and the same machine code takes anywhere from 6 to 14 ms from run to run. Which part of the CPU causes it is not known yet. Function alignment (64-byte) does not change it, and neither checking with `cmn` nor leaving LR unreloaded in leaf-function epilogues fixes it. The same shape written in WAT (shared memory included) does not reproduce it.

## Atomic exchange as `swpal` on aarch64 (2026-12-08)

`GREENT_CRANELIFT_LSE_SWP` (aarch64, on by default, off with `=0`). With LSE, Cranelift turns add and the other read-modify-write operations into single instructions such as `ldaddal`, but left exchange (`atomic.rmw.xchg`) as an `ldaxr`/`stlxr` loop. LLVM uses `swpal`. wasi-libc's and Rust's locks use exchange to take and release a lock.

Ayu's `pipeline` on 1 worker was 15% slower than with LLVM (4.7 ms). In the profile the Wasm functions took about the same time; the difference was at the entry of the host function (notify), which waited for the loop just before it to complete. With `swpal` it is faster than LLVM.

Apple M5 Pro. Ayu's `tasks`: median of 6 runs; the C guest (`guests/stress`): values from 4 runs:

| | Off | On |
| --- | --- | --- |
| Ayu `pipeline`, 1 worker | 7.07 ms | 5.29 ms (-25%) |
| Ayu `pingpong`, 1 worker | 19.92 ms | 18.97 ms (-5%) |
| Ayu `spawn`, 18 workers | 9.12 ms | 7.41 ms (-19%) |
| C `pingpong 50 2000`, 18 workers | 2.6 to 3.0 ms | 2.4 to 2.7 ms |
| C `spawnloop 100 200`, 18 workers | 33.3 to 34.0 ms | 30.8 to 32.3 ms |
| zstd -12 -T8 | 0.39 s | 0.38 to 0.42 s |

The other Ayu tasks are within ±2% (`parallel` does not exchange).

## Cranelift inlining (2026-12-07)

`GREENT_INLINING=true` (`Options::inlining`) turns on Wasmtime's `compiler_inlining` (calls within the module are inlined). Off by default: on QuickJS and zstd it changes almost nothing and doubles the code. Apple M5 Pro, one worker:

| | off | on |
| --- | --- | --- |
| raytrace ×40, instructions | 26.93 G | 26.80 G (-0.5%) |
| typescript ×4, instructions | 93.05 G | 92.88 G (-0.2%) |
| zstd -12 -T1, instructions | 4.97-4.99 G | 4.98 G |
| time | | 1-3% slower |
| code size (qjs) | 3.0 MB | 6.0 MB |
| first run (compile) | 0.12 s | 0.32 s |

QuickJS spends its time inside one large function (`JS_CallInternal`), whose loop inlining does not shorten.

## Measuring the Cranelift changes again, one at a time (2026-12-13)

Most of the changes above were made looking at QuickJS or microbenchmarks. To see whether they help more broadly, each one that is on by default was turned off in turn. `.github/workflows/bench-sightglass.yml` measures two things:

- The execution phase of Sightglass's 29-benchmark default suite, with Wasmtime's bench API built from the vendored Wasmtime, counting instructions with callgrind. greent's own settings (the store context in a pinned register and so on) are not included.
- zstd (`-T1`, `-T8`) and QuickJS (Octane's typescript and raytrace) on greent, 7 interleaved rounds (`scripts/bench-ci.py 7 --switches`): instructions and cycles on arm64 (Neoverse-N2), time only on x86_64.

Numbers are the increase with the change off (+ means the change saves).

| change | Sightglass x86_64 | Sightglass arm64 | QuickJS instructions, 2 runs (arm64) | verdict |
| --- | ---: | ---: | ---: | --- |
| EDGE_SINK | +0.85% | +0.91% | +4.83%, +3.15% | fewer instructions broadly; saves 1–2% of QuickJS's time (2026-12-18, below) |
| EPILOGUE_ADD (x64) | +0.32% | — | — | helps broadly (same as upstream #15674, which replaces it since 2026-12-24) |
| STACK_SLACK (aarch64) | — | +0.34% | +0.32%, +0.64% | helps broadly |
| CMP_CONST (aarch64) | — | −0.00% | +1.76%, +1.30% | helps QuickJS |
| SMALL_BR_TABLE | +0.09% | +0.02% | +1.07%, +0.70% | helps QuickJS |
| MASK_CMP | +0.03% | −0.01% | +0.47%, +0.43% | helps QuickJS |
| CMN (aarch64) | — | +0.08% | +0.12%, +0.17% | small (hashset +2.27%) |
| ONE_SP (aarch64) | — | −0.51% | −0.63%, −1.28% | more instructions, but cycles −0.91% and −1.90% on QuickJS, −3.23% on zstd -T1 |
| DUP_RETURN | +0.07% | +0.02% | 0, 0 | only call-heavy code (fib −14.5% in upstream's measurement) |
| TEST_BAND | +0.03% | +0.00% | 0, 0 | too small to measure (shootout-switch only) |
| LSE_SWP (aarch64) | — | +0.03% | 0, 0 | not measurable here (it matters under lock contention) |

With all of them off, Sightglass executes +1.32% instructions on x86_64 and +0.87% on arm64.

- Nothing was removed then (TEST_BAND and MASK_CMP were, on 2026-12-19). DUP_RETURN does nothing for Sightglass but helps recursion through small functions, the shape of Ayu's benchmarks. TEST_BAND and LSE_SWP only remove instructions where they apply and add none.
- arm64 cycles move by a few percent even when instructions barely do: with CMN off, zstd took 3.5% fewer cycles, but on the M5, interleaved, turning it off was not faster (zstd +5.8%, QuickJS +1.2%, load around 8). That looks like a change in code layout, so cycles were used only for the change that does not save instructions (ONE_SP).
- The x86_64 runners have no counters and their times vary a lot (zstd -T1 was 3–9% slower with any change off), so they were not used for the verdicts.

## Weighing values behind a branch less in register allocation (2026-12-18)

regalloc2 picks what to spill by weight, and the weight goes only by the loop depth of the uses. In an interpreter's loop all ~250 handlers have the same depth, so values used on every dispatch, such as the bytecode position, were spilled in favor of values used in a single handler.

`cranelift-regalloc-frequency.patch` estimates the share of its loop's iterations each block runs in (a branch splits it evenly over the targets that stay in the loop) and scales the original weight by the square root of that share. `GREENT_CRANELIFT_REGALLOC_FREQ=0` turns it off.

Increase with the change off (+ means the change saves; Apple M5 Pro, 20 interleaved rounds, median of the per-round ratios, 99% interval in brackets):

| | time | cycles | instructions |
| --- | --- | --- | --- |
| QuickJS typescript | +3.40% [+2.53, +4.22] | +3.59% | +5.22% |
| QuickJS raytrace | +4.71% [+3.52, +5.59] | +4.69% | +2.97% |
| zstd -12 -T1 | inconclusive (+2.90% [−0.45, +7.54]) | +2.16% | +0.11% |

On the 29 programs of Sightglass's default suite the mean instruction count hardly changes (x86_64 −0.03%, arm64 −0.17%).

- Fewer: tinygo-regex +5.94% and rust-protobuf +1.00% on x86_64.
- More: hex-simd −6.05%, wat-bytecode-interp −2.01% and kotlin-richards −1.17% on x86_64; tinygo-regex −3.77% on arm64, all of it in one function.

Formulas tried and not used:

- Scaling whole weights by the share: priorities changed in code without branches too, and shootout-xchacha20 executed 5% more instructions on arm64.
- The share itself instead of its square root: QuickJS's savings shrank to 1.3% and 0.5% of instructions.
- A floor of 1/4 on the square root: better for tinygo-regex, but QuickJS's savings shrank to 1.0% and 0.6%.

## Fewer instructions is not always faster (2026-12-18)

This is the time EDGE_SINK makes. Turned off, QuickJS's typescript executes 3.02% more instructions but takes −0.49% [−1.11, +0.33] time; raytrace executes 2.23% more and takes +0.43% [−0.54, +1.13]. Neither difference is measurable with one code position. Averaged over eight, with REGALLOC_USES on, turning it off costs +1.24% (typescript) and +1.77% (raytrace) time on x86_64, and +2.37% and +1.64% on arm64, so it is a speedup. From now on changes are judged by time as well as instructions.

Moving the code alone changes the time too: with 0 to 3 nops at the start of every function, the cycles of shootout-sieve, shootout-switch and wat-bytecode-interp varied by around 11%. Small differences should be compared over several positions.

Starting loops at a multiple of 16 bytes was also tried and not kept. Averaged over four positions, cycles were −0.52% on Sightglass (mostly hex-simd's −17.2%; the same setting against itself gave +0.15%), +1.03% on QuickJS's typescript, and not measurably different on raytrace.

## Timing the Cranelift changes again, one at a time (2026-12-18)

The table of 2026-12-13 counts instructions. Every change that is on by default was turned off in turn again and judged by time and cycles (Apple M5 Pro, Cranelift). Each number averages four code positions (0 to 3 nops at the start of every function), in five rounds with positions and order mixed. + means slower with the change off, that is, the change helps.

Slower when turned off:

| change | time, QuickJS typescript and raytrace | cycles, mean of Sightglass's 28 programs without hex-simd | moved most |
| --- | --- | --- | --- |
| REGALLOC_FREQ | +4.87%, +5.90% | no difference | |
| ONE_SP | no difference, +4.21% | +1.78% | a recursive `fib` takes +34.8% time, rust-wasmprinter +19%, cm-online-stats +15% |
| INLINE_COPY | no difference | +1.49% | rust-wasmprinter +14%, tinygo-regex +9% |
| THREADED | +3.20% cycles on typescript, no difference on raytrace | no difference (+1.13% [−0.34, +3.63]) | wat-bytecode-interp +24% |
| DUP_RETURN | no difference | no difference | `fib` takes +4.1% time |
| STACK_SLACK | no difference | no difference | `fib` takes +4.4% time |

- No measurable difference alone: EDGE_SINK, SMALL_BR_TABLE, CMP_CONST, MASK_CMP, CMN, TEST_BAND, REMAT_LOOP_EXIT and JUMP_THREADING. QuickJS's time varies by about 1% with the same settings, so smaller effects are invisible here.
- Those eight plus DUP_RETURN and STACK_SLACK, all ten off together, made no measurable difference either: QuickJS's typescript took +1.26% [−0.64, +3.22] time and raytrace −1.83% [−6.27, +0.79], and Sightglass +0.15% [−0.57, +0.80] cycles, while QuickJS executed 6.23% and 4.92% more instructions.
- JUMP_THREADING took Ayu's JSON reader from 403.9 ms to 372.8 ms when it was added; the programs here rarely have that shape.
- With all 14 off, QuickJS takes +10.6% and +12.3% time, and Sightglass +3.94% cycles.
- Not measured: EPILOGUE_ADD (x64), LSE_SWP (it matters when locks are contended), and, until the next section, any time on x86_64.

## Keeping values with many uses in registers (2026-12-18)

With every earlier change on, QuickJS on x86_64 ran 4–8% faster when any one of REGALLOC_FREQ, JUMP_THREADING, MASK_CMP and EDGE_SINK was turned off. The cause is not those four but register allocation. A spill weight is the sum of the weights of a value's uses divided by the length of its live range. The base address of the Wasm memory is used over 1,000 times across the whole function, so its range is long and its weight small: it lost its register and was reloaded from the stack at 1,527 places in the interpreter's function. With any of the four off it happened to keep the register.

`cranelift-regalloc-many-uses.patch` multiplies the weight of a value with more than 50 uses by the square of (uses ÷ 50), at most 1,024. `GREENT_CRANELIFT_REGALLOC_USES=0` turns it off.

Change in time with it (− is faster; CI runners, mean and standard error over eight code positions, made with nops at the start of every function):

| | x86_64 (AMD EPYC 7763) | arm64 (Neoverse-V3) |
| --- | --- | --- |
| the same setting twice (typescript, raytrace) | +0.01 ±0.36%, −0.88 ±0.60% | +0.50 ±0.15%, 0.00 ±0.11% |
| QuickJS typescript | −15.52 ±1.59% | −0.63 ±0.27% |
| QuickJS raytrace | −10.59 ±1.68% | −1.43 ±0.22% |
| zstd -T1 | inconclusive (+0.09 ±2.04%) | inconclusive (+1.13 ±1.05%) |

The mean instruction count of Sightglass's 29 programs changes by −0.23% on x86_64 and −0.24% on arm64.

- Fewer: tinygo-regex (−5.79% on x86_64, −7.10% on arm64) and starlingmonkey-markdown on x86_64 (−2.17%).
- More: at most +0.71%, shootout-xchacha20 on x86_64.

The cost is stack space. More values are spilled, so a call of QuickJS's interpreter function uses 880 bytes of native stack on x86_64 instead of 704, and 1,712 instead of 1,568 with preemption by epoch checks. With epoch checks a deep recursion in JavaScript then hit Wasmtime's limit (512 KiB) before its `RangeError`, so the limit is now 1 MiB. A fiber's stack is still 2 MiB; the remaining 1 MiB is for host functions.

A flat factor of 16 from 300 or 500 uses made QuickJS on x86_64 about as fast. The smooth formula was chosen because it also helps QuickJS on arm64 and tinygo-regex. Raising the limit on splits from 2 to 16 did not remove the reloads.

## Keeping a loop variable's next value at the loop exit (2026-12-13)

Cranelift's elaboration recomputes `x + 4` (an add of a constant, and other cheap values) in each block that uses it, when that block is not where it was defined. When `x` is a loop variable and `x + 4` its next value, recomputing it right after the loop keeps both `x` and `x + 4` live across the back edge, which costs register moves inside the loop. `cranelift-remat-loop-exit.patch` keeps the next value instead in that one case: the use is in a block immediately dominated by the loop (through blocks that only jump), and the value is computed from the loop header's parameters. It is the prototype `remat3` from the Cranelift return-path work (discussed on upstream's Zulip).

In a large loop, keeping the value live costs a spill: QuickJS's interpreter loop executed 2.6% more instructions (typescript) and 1.5% more (raytrace). So it applies only to loops of at most 16 blocks (`GREENT_CRANELIFT_REMAT_LOOP_EXIT_MAX_BLOCKS`; `GREENT_CRANELIFT_REMAT_LOOP_EXIT=0` turns it off).

Measured as in the section above (increase with the change off; + means it saves):

| | Sightglass x86_64 | Sightglass arm64 | QuickJS typescript / raytrace (arm64) | zstd (arm64) |
| --- | ---: | ---: | ---: | ---: |
| any loop | +0.33% | +0.44% | −2.59% / −1.46% | +0.23% |
| loops of at most 16 blocks | +0.34% | +0.48% | +0.00% / −0.01% | +0.23% |

Largest gains: libsodium-hash3 +5.0%, hex-simd +4.8% (arm64), keygen +2.2–2.5%, rust-protobuf +1.8–2.0%. Largest loss: shootout-switch −0.3%.

### Removed (2026-12-19)

(`TEST_BAND` came back on 2026-12-22; see "`icmp (band a b), 0` as one `tst`" above.)

`cranelift-remat-loop-exit.patch` and the change that lowers `icmp (band a b), 0` to `test a, b` or `tst a, b` (`GREENT_CRANELIFT_TEST_BAND`) are gone, as they made no difference in time. Fewer patches also make it less work to move to a newer Wasmtime. Increase with the change off (+ means it helps):

| | both off | the same settings against themselves |
| --- | ---: | ---: |
| QuickJS typescript, time, x86_64 (AMD EPYC 9V45, 16 positions) | −0.07% ±0.51 | +0.29% ±0.51 |
| QuickJS raytrace, time, x86_64 (same) | −0.54% ±0.52 | −0.06% ±0.35 |
| QuickJS typescript, time, arm64 (Apple M5 Pro, 4 positions) | −0.47% [−1.33, 0.00] | −0.24% [−0.59, +0.25] |
| QuickJS raytrace, time, arm64 (same) | −0.40% [−0.84, −0.02] | +0.05% [−0.58, +0.56] |
| Sightglass, cycles, arm64 (same; mean of 28 programs without hex-simd) | −0.26% [−1.16, +0.41] | −0.17% [−0.76, +0.36] |

The instructions they saved (the table above) did not show up in cycles: with `REMAT_LOOP_EXIT` off, libsodium-hash3 executes 5% more instructions and takes +0.4% cycles. hex-simd cannot be judged, as it varies by 5% with the same settings. On x86_64, Sightglass was only measured in instructions.

### MASK_CMP removed (2026-12-19)

`GREENT_CRANELIFT_MASK_CMP` (compare high bits by shifting instead of masking) is gone too: it saved 0.4% of QuickJS's instructions but made it slower on x86_64. Change in time with it off (− means it was slowing the program down; CI runners, mean over eight code positions, then mean ± standard error over the runners):

| | QuickJS typescript | QuickJS raytrace | zstd -T1 |
| --- | ---: | ---: | ---: |
| x86_64 (12 runners, 5 CPU models) | −1.25% ±0.17 | −1.40% ±0.16 | −0.35% ±0.43 |
| the same settings against themselves | −0.19% ±0.11 | +0.27% ±0.18 | −0.39% ±0.33 |
| arm64 (4 runners) | +0.23% ±0.25 | +0.27% ±0.04 | −0.55% ±0.95 |
| the same settings against themselves | −0.13% ±0.12 | 0.00% ±0.02 | −0.23% ±1.44 |

On arm64 it saved about 0.25%, which is not worth a patch.

JUMP_THREADING was measured in the same runs and stays. With MASK_CMP on, QuickJS on x86_64 looked about 1% slower with it; without MASK_CMP it is not. Change in time with JUMP_THREADING off, MASK_CMP off on both sides (+ means it helps). The JSON programs read and write an array of 400 structs 30,000 times with Ayu's `std/json`:

| | Ayu JSON read | Ayu JSON write | QuickJS typescript | QuickJS raytrace | zstd -T1 |
| --- | ---: | ---: | ---: | ---: | ---: |
| x86_64 (12 runners) | +26.73% ±0.81 | +6.44% ±0.15 | +0.03% ±0.26 | +0.77% ±0.16 | +0.06% ±0.40 |
| arm64 (4 runners) | +13.70% ±0.01 | +4.91% ±0.01 | +3.19% ±0.03 | +3.10% ±0.37 | −0.19% ±0.52 |

## Cranelift for the first run, LLVM for the next ones (`GREENT_TIER`, 2026-12-18)

LLVM's code is faster but slow to compile (about 17 s of CPU for QuickJS). So a greent built with `--features llvm` does this by default:

1. The first run compiles with Cranelift and starts at once.
2. The CLI starts another process (`greent __tier`). Once the first run ends (or after 10 seconds of a long one), it compiles the module with LLVM at low priority and puts the code in the cache.
3. Later runs use LLVM's code from the cache.

- `GREENT_TIER=false` turns it off. So does setting `GREENT_LLVM`: `true` uses LLVM from the start, `false` stays on Cranelift.
- Modules that use GC types or exceptions are left alone, since LLVM takes few of their functions. A module that the LLVM engine refuses, for instance for its tail calls, is marked (`.notier`) and not tried again.
- However many runs of a module start at once, one process compiles it (the `.tier` lock).
- An embedder calls `Program::tier_up` on a thread or in a process of its own when `Program::tier_pending` is true.
- Functions are not replaced while they run: a program that runs only once gets no faster.

Medians of 7 runs interleaved with native ones on an Apple M5 Pro (code cached, load 7–11):

| | native | Cranelift | LLVM |
| --- | ---: | ---: | ---: |
| zstd -12 -T1 | 1,020 ms | 1,550 ms (1.52x) | 1,306 ms (1.28x) |
| zstd -12 -T8 | 286 ms | 463 ms (1.62x) | 430 ms (1.51x) |
| QuickJS typescript | 3,886 ms | 4,868 ms (1.25x) | 4,055 ms (1.04x) |
| QuickJS raytrace | 771 ms | 1,110 ms (1.44x) | 1,015 ms (1.32x) |

pingpong, spawn and Mandelbrot do not change.

The process waits for the run to end because compiling at once slowed the first run, even at low priority (QuickJS raytrace, medians of 5):

| | first run | second run |
| --- | ---: | ---: |
| off | 1.21–1.26 s | 1.13 s |
| compiling at once | 1.73 s | 1.04 s |
| compiling after the run (kept) | 1.28 s | 1.03 s |

### Where a trap happened

LLVM's code had no table of wasm offsets, so a trap's report gave every frame the same wrong offset. With LLVM's code used by default, that had to be fixed:

- Each instruction's offset in the wasm module goes into LLVM's debug information as a "line number". After compiling, it is read back from the object's `.debug_line` and given to Wasmtime in `ExternalCode::srclocs` (`patches/wasmtime-external-srclocs.patch`).
- Each wasm instruction has its own trap instruction, so the report tells two divisions in one function apart.
- Code that LLVM merged from several instructions has no line, and its offset is reported as unknown.
- zstd and QuickJS execute the same number of instructions within 0.1%, and the differences in cycles and compile time were within the noise. The cached file grows from 2.13 to 2.46 MB for QuickJS and from 0.94 to 1.14 MB for zstd.

### Modules you do not trust

The weak points of LLVM's code listed under "Why it is safe" (NaN bit patterns, stores just before a trap, less verification than Cranelift) apply from the second run on. Set `GREENT_TIER=false` to run modules you do not trust.
