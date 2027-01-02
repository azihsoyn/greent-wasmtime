#!/bin/sh
# Builds Wasmtime at a pinned commit of main with patches/ applied, in DEST_DIR/wasmtime-src.
# vendor/wasmtime-src is a submodule holding the result (one commit per patch,
# in the repository greent-wasmtime-vendor), so a clone normally needs only
# `git submodule update --init`. This script is how that repository's history
# is made, and how CI checks that the submodule matches patches/.
# Refuses to overwrite an existing checkout.
# usage: scripts/vendor-wasmtime.sh [DEST_DIR]   (default: vendor)
#   VENDOR_COMMIT=1: start from a root commit of Wasmtime's tree (without its
#   test-suite submodules) and commit each patch.
set -eu
cd "$(dirname "$0")/.."
# wasmtime main, 2026-12-24
WASMTIME_REV=2984ebe33cde25d67ea118063785fd101690c13b
PATCHES=$(pwd)/patches
DEST=${1:-vendor}
dst="$DEST/wasmtime-src"
if [ -e "$dst" ]; then
  echo "$dst exists; leaving it as is" >&2
  exit 0
fi
# Fixed author and dates, so the same patches always give the same commits.
export GIT_AUTHOR_NAME=greent GIT_AUTHOR_EMAIL=greent@invalid GIT_COMMITTER_NAME=greent GIT_COMMITTER_EMAIL=greent@invalid
export GIT_AUTHOR_DATE="2026-11-29T00:00:00Z" GIT_COMMITTER_DATE="2026-11-29T00:00:00Z"
commit() {
  if [ -n "${VENDOR_COMMIT:-}" ]; then
    git -C "$dst" add -A
    git -C "$dst" commit --quiet --no-verify -m "$1"
  fi
}
# apply DIR PATCH: applies patches/PATCH with paths relative to DIR in the checkout.
apply() {
  patch -d "$dst/$1" -p1 --quiet < "$PATCHES/$2"
  commit "greent: $2"
}
mkdir -p "$dst"
git -C "$dst" init --quiet
git -C "$dst" fetch --quiet --depth 1 https://github.com/bytecodealliance/wasmtime.git "$WASMTIME_REV"
git -C "$dst" -c advice.detachedHead=false checkout --quiet FETCH_HEAD
if [ -n "${VENDOR_COMMIT:-}" ]; then
  # A root commit (the fetched one is shallow), without the test suites,
  # which scripts/fetch-wast-suites.sh fetches itself.
  git -C "$dst" checkout --quiet --orphan main
  git -C "$dst" rm --quiet --cached -f tests/spec_testsuite tests/wasi-testsuite tests/component-model
  git -C "$dst" rm --quiet -f .gitmodules
  # Nor upstream's CI and Dependabot settings, which would run in the
  # repository that holds this history.
  git -C "$dst" rm -r --quiet -f .github
  commit "Wasmtime $WASMTIME_REV"
fi
# The wasm-tools crates greent patches (the shared-everything-threads binary
# and text formats, docs/17), at the versions Wasmtime's Cargo.lock pins.
# `cargo vendor` downloads them and checks them against the crates.io index.
# [patch.crates-io] in both workspaces points at wasm-tools/.
WASM_TOOLS_CRATES="json-from-wast-0.264.0 wasm-encoder-0.264.0 wasm-mutate-0.264.0
  wasm-smith-0.264.0 wasmparser-0.264.0 wasmprinter-0.264.0 wast-264.0.0
  wit-component-0.264.0"
# vendor_crates DIR NAME-VERSION...: the crates' sources in DIR of the checkout.
vendor_crates() {
  to="$dst/$1"
  shift
  fetch=$(mktemp -d "${TMPDIR:-/tmp}/vendor.XXXXXX")
  mkdir "$fetch/src"
  : > "$fetch/src/lib.rs"
  {
    printf '[package]\nname = "fetch"\nversion = "0.0.0"\nedition = "2021"\n[dependencies]\n'
    for c in "$@"; do
      printf '%s = "=%s"\n' "${c%-*}" "${c##*-}"
    done
  } > "$fetch/Cargo.toml"
  cargo vendor --quiet --versioned-dirs --manifest-path "$fetch/Cargo.toml" "$fetch/out" > /dev/null
  mkdir -p "$to"
  for c in "$@"; do
    mv "$fetch/out/$c" "$to/${c%-*}"
    rm "$to/${c%-*}/.cargo-checksum.json"
  done
  rm -r "$fetch"
}
# shellcheck disable=SC2086
vendor_crates wasm-tools $WASM_TOOLS_CRATES
commit "wasm-tools 0.264.0 crates"
for p in "$PATCHES"/wasmtime-main-*.patch; do
  apply crates/wasmtime "$(basename "$p")"
done
apply crates/fiber wasmtime-fiber-main-handoff.patch
apply . wasmtime-store-memory.patch
apply . wasmtime-global-ptr.patch
apply . wasmtime-pinned-store-context.patch
apply . wasmtime-wast-pinned.patch
apply . wasmtime-pinned-resume.patch
apply . wasmtime-fiber-tsan.patch
apply . wasmtime-async-preemption.patch
apply . wasmtime-share-module-registry.patch
apply . wasmtime-external-compiler.patch
apply . wasmtime-greent-prefetch.patch
# tests/wast.rs can compile with LLVM (feature greent-llvm), through a path
# dependency on crates/greent-llvm that assumes the default DEST_DIR.
apply . wasmtime-wast-llvm.patch
apply . wasmtime-fixed-memory.patch
# Threaded dispatch for interpreter loops: a small block that ends in a jump
# table is copied into the blocks that jump to it as they are emitted, after
# regalloc, and the copies share its table (aarch64 and x86_64;
# GREENT_CRANELIFT_THREADED=0 turns it off).
apply . wasmtime-threaded-dispatch.patch
# Cranelift codegen tuning for interpreter loops (on by default, each off with
# GREENT_CRANELIFT_<NAME>=0): EDGE_SINK, SMALL_BR_TABLE, CMP_CONST, CMN,
# ONE_SP, LSE_SWP and SADD_OVERFLOW (aarch64; SADD_OVERFLOW is turned on by
# wasmtime-sadd-overflow-default.patch); and, off by default,
# GREENT_CRANELIFT_LICM_MAX_BLOCKS=N.
apply . wasmtime-cranelift-codegen.patch
apply . wasmtime-wast-hooks.patch
apply . wasmtime-bugpoint-pinned-reg.patch
apply . wasmtime-cranelift-prefetch.patch
apply . wasmtime-shareable-thread-globals.patch
# Cranelift: a jump to a block that only returns becomes the return
# (GREENT_CRANELIFT_DUP_RETURN=0 turns it off).
apply . wasmtime-cranelift-returns.patch
# Cranelift: on aarch64, a frame of at most 4 KiB checks the stack limit without
# adding its size (GREENT_CRANELIFT_STACK_SLACK=0 turns it off).
apply . wasmtime-cranelift-stack-check.patch
# A Store of an engine with the component model turned off does not allocate
# the component bookkeeping (about 400 bytes); greent turns it off for modules.
apply . wasmtime-lazy-component-store.patch
# A 64-bit shared memory reserves address space up to its maximum (at most
# 1 TiB), so it can grow past 4 GiB: a shared memory cannot move.
apply . wasmtime-shared-memory64-reservation.patch
# wasi-http's ProxyHandler starts each worker (an instance and its requests)
# through HandlerState::spawn_worker, so `greent serve` runs them on greent's
# executor; the default stays tokio::spawn.
apply . wasmtime-wasi-http-spawn.patch
# memory.grow on a shared memory asks the growing store's limiter first, as
# for a memory the store owns: greent shares every memory.
apply . wasmtime-shared-memory-limits.patch
# shared-everything-threads (docs/17): Config::wasm_shared_everything_threads
# again, shared types, globals and tables, the global, table, struct and array
# atomics, `pause` and `ref.i31_shared` in Cranelift, and the proposal's tests.
apply . wasmtime-shared-everything-threads.patch
# shared-everything-threads, the rest (docs/17): waitqueue, thread_local
# globals, shared element and data segments and the rest of the shared-function
# checks in wasm-tools; and in Wasmtime the waits, waitqueue.new/notify and
# thread_local globals.
apply wasm-tools wasm-tools-shared-everything-threads.patch
apply . wasmtime-shared-everything-threads-2.patch
# A GC heap shared by stores (docs/17 stages 2a and 2b): SharedGcHeap and
# Store::set_shared_gc_heap for the copying collector, the allocator state in
# VMStoreContext, machine atomics on references without barriers, exception
# tags on an instance shared by stores, and collection through an embedder's
# stop-the-world.
apply . wasmtime-shared-gc-heap.patch
# The component model's shared-everything-threads builtins (docs/17 stage 4):
# thread.spawn-ref and thread.spawn-indirect as cooperative threads, and
# thread.available-parallelism; wasm-tools reads their `shared` immediate and
# wast also reads thread.available-parallelism.
apply . wasmtime-component-spawn.patch
# A shared GC heap's collection copies with several threads (docs/17).
apply . wasmtime-parallel-gc.patch
# Writing a shared table keeps the module's tables shared by its threads
# (docs/17): only writes to unshared tables make them per thread.
apply . wasmtime-shared-table-writes.patch
# A GC safepoint site passes no argument: its trampoline reads the vmctx from
# the pinned store context (VMStoreContext::safepoint_vmctx, past the 255 bytes
# that u8 field offsets reached, so they are u16). A function that calls
# nothing has no site at its entry (docs/17).
apply . wasmtime-gc-safepoint-sites-light.patch
# Cranelift threads a jump through a block that only branches on constants
# and on the jump's arguments, as Wasm's `if (result i32)` makes for `&&` and
# `||`: the branch moves into the jumping block, so a constant picks the target
# there and a compare is lowered with its branch
# (GREENT_CRANELIFT_JUMP_THREADING=0 turns it off).
apply . cranelift-jump-threading.patch
# A memory.copy whose length is known only at run time and is at most 16
# bytes is done inline, as two loads and then two stores, instead of through
# the memory_copy libcall (GREENT_CRANELIFT_INLINE_COPY=0 turns it off).
apply . wasmtime-cranelift-inline-copy.patch
# A collection traces a thread global's slot in the store context once,
# not again as the instance's global, which would copy its object twice.
apply . wasmtime-thread-global-roots.patch
# Once collections keep finding the GC heap at one size, grow it first from
# a third full instead of a half, so a large live set is not copied again at
# every collection.
apply . wasmtime-gc-steady-growth.patch
# Code from the external compiler says which wasm offset each instruction came
# from, so traps and backtraces in it have the right offsets.
apply . wasmtime-external-srclocs.patch
# Jump threading copies what feeds a threaded branch's test too, as the branch
# may pass it to its targets (a compiler panic before, issue 209).
apply . cranelift-jump-threading-test-values.patch
# The register allocator, at the version Wasmtime's Cargo.lock pins: spill
# weights also come from the share of its loop's iterations a block is
# estimated to run in, not only from its loop depth (GREENT_CRANELIFT_REGALLOC_FREQ=0 turns it off).
vendor_crates . regalloc2-0.15.4
commit "regalloc2 0.15.4"
apply . cranelift-regalloc-frequency.patch
# The register allocator weighs a value with many uses more, by the square of
# their number, so a large function keeps the memory base in a register
# (GREENT_CRANELIFT_REGALLOC_USES=0 turns it off).
apply . cranelift-regalloc-many-uses.patch
# The store that collected a shared GC heap takes its next chunk before the
# others go on, which could fill the heap before it retries its allocation.
apply . wasmtime-shared-gc-reserve-chunk.patch
# A loop whose last block jumps back to its header is rotated as it is
# emitted, so that a block with a conditional exit comes last and an iteration
# takes one jump less (GREENT_CRANELIFT_LOOP_ROTATE=0 turns it off). Uses
# wasmtime-threaded-dispatch.patch.
apply . wasmtime-loop-rotate.patch
# `(y & ~x) ^ z` keeps its and-not, one instruction on many targets, instead of
# being rewritten to `(x & y) ^ (z ^ y)` (GREENT_CRANELIFT_AND_NOT=0 turns it
# off).
apply . wasmtime-and-not.patch
# A GC array element's address takes wrapping 32-bit arithmetic, without
# checking the object's size for overflow, when the GC heap's reservation and
# guard cover every 32-bit index (GREENT_CRANELIFT_ARRAY_ADDR=0 turns it off).
apply . wasmtime-gc-array-addr.patch
# A small function's calls of itself are inlined one level deep, where calls
# within a module are inlined at all (GREENT_CRANELIFT_INLINE_SELF=0 turns it
# off). The wast suite also inlines in every module when GREENT_WAST_PINNED is
# set.
apply . wasmtime-inline-self.patch
# On arm64 a rotate or right shift by a constant that one operand uses becomes
# part of the logical instruction using it (GREENT_CRANELIFT_SHIFT_LOGIC=0 turns
# it off).
apply . wasmtime-shift-logic.patch
# "Not (a < b)" on floats is one compare with the opposite condition, as it
# already was on integers (GREENT_CRANELIFT_FCMP_NOT=0 turns it off).
apply . wasmtime-fcmp-not.patch
# arm64: a 24-bit constant is added to a block parameter in two halves instead of
# going through a register (GREENT_CRANELIFT_ADD_IMM24=0 turns it off).
apply . wasmtime-add-imm24.patch
# x86_64: an instruction that can take an operand from memory reads a spilled
# value from its slot instead of after a reload
# (GREENT_CRANELIFT_SPILL_OPERANDS=0 turns it off). On every target, a register
# that still holds a slot's value is used instead of the slot
# (GREENT_CRANELIFT_RELOAD_COPY=0 keeps the reloads).
apply . wasmtime-spill-operands.patch
# An indirect call through a function table that nothing can write does not load
# the callee's vmctx, nor check the type if the whole table has it
# (GREENT_CRANELIFT_STATIC_TABLE=0 turns it off, also for greent-llvm).
apply . wasmtime-static-table.patch
# arm64 stores a constant 0 from the zero register instead of putting it into
# another one first (GREENT_CRANELIFT_STORE_ZERO=0 turns it off).
apply . wasmtime-store-zero.patch
# A block that ends the loop's iterations and is shared by several paths goes in
# front of the loop's header (GREENT_CRANELIFT_TAIL_FIRST=0 turns it off).
apply . wasmtime-loop-tail-first.patch
# arm64 makes a sum whose constant takes two instructions to add from a nearby
# one in the block (GREENT_CRANELIFT_SHARE_ADDEND=0 turns it off).
apply . wasmtime-share-addend.patch
# A shift and a mask to the low 32 bits in one instruction
# (GREENT_CRANELIFT_MASK32=0 turns it off).
apply . wasmtime-mask32.patch
# Compares with constants, computed again where they are used
# (GREENT_CRANELIFT_REMAT_CMP=0 turns it off).
apply . wasmtime-remat-cmp.patch
# arm64: two compares joined by and/or as a compare, ccmp/fccmp and one test of
# the flags (GREENT_CRANELIFT_CCMP=0 turns it off).
apply . wasmtime-ccmp.patch
# arm64: two spills to adjacent stack slots as one stp
# (GREENT_CRANELIFT_PAIR_SPILLS=0 turns it off).
apply . wasmtime-pair-spills.patch
# arm64: the signed overflow check ((a ^ s) & (b ^ s)) < 0 of s = a + b as
# adds and b.vs, on by default (GREENT_CRANELIFT_SADD_OVERFLOW=0 turns it off).
apply . wasmtime-sadd-overflow-default.patch
# `icmp (band a b), 0` as `tst a, b` on arm64 (signed conditions) and
# `test a, b` on x64 (GREENT_CRANELIFT_TEST_BAND=0 turns it off).
apply . wasmtime-test-band.patch
# The Cranelift setting hoist_large_constants (off by default; greent's
# `Options::hoist_large_constants`): on arm64, constants that do not fit in 16
# bits are built once, in front of a loop.
apply . wasmtime-hoist-large-constants.patch
# arm64: the low 32 bits of a 64-bit value as `mov wd, wn` instead of an `and`
# (GREENT_CRANELIFT_MASK_MOV=0 turns it off).
apply . wasmtime-mask-mov.patch
# arm64: multiplies by 2^k + 1 (3, 5, 9, ...) as one add of a shifted register
# (GREENT_CRANELIFT_MUL_ADD=0 turns it off).
apply . wasmtime-mul-add.patch
# arm64: a spill also copies the value to the register that soon reloads it, if
# that one is free until then (GREENT_CRANELIFT_EARLY_RELOAD=0 turns it off).
apply . wasmtime-early-reload.patch
# arm64: in a long block, the copy can also go to another free register.
apply . wasmtime-early-reload-long.patch
# In loops that only compute, the instructions that others wait for come first.
apply . wasmtime-schedule.patch
# Moves between registers that renaming one of them makes unneeded are removed
# after register allocation (GREENT_CRANELIFT_RENAME_MOVES=0 turns it off).
apply . wasmtime-rename-moves.patch
# arm64: a function of up to 1 KiB does not cross a multiple of 2 KiB
# (GREENT_CRANELIFT_PAGE_FIT=0 turns it off).
apply . wasmtime-page-fit.patch
# arm64: the Cranelift setting schedule_for, the CPU that wasmtime-schedule.patch
# orders instructions for (generic by default; greent sets it for the CPU it runs on).
apply . wasmtime-schedule-for.patch
# A jump that passes a constant to a block that only holds `select`s on its
# parameters skips the block (GREENT_CRANELIFT_THREAD_SELECT=0 turns it off).
apply . wasmtime-thread-select.patch
# When the register allocator splits a value's live range in a loop where the
# next iteration needs the value too, it cuts outside the loop
# (GREENT_CRANELIFT_REGALLOC_TRIM=0 turns it off).
apply . cranelift-regalloc-trim.patch
# A GC safepoint site is a branch that a collection patches in, to a cold block
# that spills and reloads the references live across it
# (GREENT_CRANELIFT_COLD_SITES=0 turns it off).
apply . wasmtime-cold-safepoints.patch
# The targets of a br_table with 64 or more entries are laid out in the table's
# order, not from last to first (GREENT_CRANELIFT_TABLE_ORDER=0 turns it off).
apply . wasmtime-table-order.patch
# Small loops keep the bound they compare with and their variable's next value in
# registers instead of computing them again (GREENT_CRANELIFT_LOOP_BOUND=0 and
# GREENT_CRANELIFT_LOOP_EXIT=0 turn these off).
apply . cranelift-loop-keep.patch
# A shared i31 is a (shared eq), and fields and elements of type (shared func)
# and (shared nofunc) can be read.
apply . wasmtime-shared-abstract-refs.patch
# arm64, for Neoverse N2: long computations outside loops go in the order in
# which the CPU could start their instructions (GREENT_CRANELIFT_START_ORDER=0
# turns it off).
apply . wasmtime-start-order.patch
# A br_table with 64 or more entries whose index comes from a byte gets an entry
# for each of the 256 bytes, and no bounds check (GREENT_CRANELIFT_FULL_TABLE=0
# turns it off).
apply . wasmtime-full-table.patch
# Winch, which shares the jump table instruction, keeps its bounds check.
apply . winch-table-check.patch
# In small loops, a value such as x + 1 or x | 1 from the block that branches to
# its user is not computed again after the branch
# (GREENT_CRANELIFT_BRANCH_VALUES=0 turns it off).
apply . cranelift-branch-values.patch
# x86_64: the address of a static table indexed by a byte or another small value
# becomes part of the load (GREENT_CRANELIFT_WIDE_SUM=0 turns it off).
apply . cranelift-wide-sum.patch
# x86_64: a 32-bit argument on the stack is read with 32 bits, as it was written,
# not with 64 (GREENT_CRANELIFT_STACK_ARG=0 turns it off).
apply . cranelift-stack-arg-size.patch
# The address of element x | 1 of an array, where x is even, is computed from
# that of element x (GREENT_CRANELIFT_OR_SUM=0 turns it off).
apply . cranelift-or-sum.patch
# x86_64: multiplies by 3, 5 and 9, and by those times a power of two, take a lea
# and a shift instead of an imul (GREENT_CRANELIFT_MUL_LEA=0 turns it off).
apply . cranelift-mul-lea.patch
# x86_64: a function with a small frame compares the stack pointer with the limit
# in memory (GREENT_CRANELIFT_X64_SLACK=0 turns it off).
apply . cranelift-x64-stack-check.patch
# x86_64: near jumps take their 2-byte form, a loop that fits in a cache line does
# not span two, and adding a small constant has a 1-byte immediate
# (GREENT_CRANELIFT_SHORT_JUMPS=0, GREENT_CRANELIFT_FIT_LOOPS=0 and
# GREENT_CRANELIFT_SHORT_ADD=0 turn them off).
apply . cranelift-tighten.patch
# data.drop's atomic store, for threads sharing the instance, names what it
# writes like every other access; a debug build stops without it.
apply . wasmtime-data-drop-region.patch
# Engine::set_dense_memories: huge pages, and the first pages of what a memory
# grows by at once, for memories used from end to end.
apply . wasmtime-dense-memories.patch
# A dense memory that grows a little at a time gets its pages ahead, up to the
# end of a huge page.
apply . wasmtime-dense-growth.patch
# SharedMemory::end_dense_use: a shared memory is dense until its program
# starts a thread.
apply . wasmtime-dense-end.patch
# x86_64: an atomic store is an xchg instead of a mov and an mfence
# (GREENT_CRANELIFT_STORE_XCHG=0 turns it off).
apply . cranelift-x64-store-xchg.patch
# aarch64 and x86_64: addresses in a loop that counts between two constants
# (GREENT_CRANELIFT_LOOP_ADDRESS=0 turns it off).
apply . cranelift-loop-address.patch
# x86_64: two float comparisons that must both hold are combined as masks
# (GREENT_CRANELIFT_CMP_MASK=0 turns it off).
apply . cranelift-x64-cmp-mask.patch
# aarch64 and x86_64: a function that calls nothing and uses no stack runs
# without a frame record; traps add its caller to the backtrace
# (GREENT_CRANELIFT_LEAF_FRAME=0 turns it off).
apply . cranelift-leaf-frame.patch
# aarch64: the even lanes of two vectors plus their odd lanes is one addp
# (GREENT_CRANELIFT_ADDP=0 turns it off).
apply . cranelift-aarch64-addp.patch
# `Module::functions` says which functions keep no frame record
# (cranelift-leaf-frame.patch), for profilers that walk frame pointers.
apply . wasmtime-leaf-samples.patch
# aarch64: `ctz` and `popcnt` are one instruction where the CPU has FEAT_CSSC
# (GREENT_CRANELIFT_CSSC=0 turns it off).
apply . cranelift-aarch64-cssc.patch
# TLS of wasi:http and wasi:tls uses ring, as before Wasmtime moved to
# aws-lc-rs: with the latter the executable is larger and every start slower.
apply . wasmtime-tls-ring.patch
# x86_64: two code forms that upstream changed and that measured slower stay as
# they were: selects of floats on a float comparison (a branch), and 16- and
# 32-bit narrow stores of constants (from a register).
apply . cranelift-x64-known-forms.patch
# aarch64: constants of several instructions and the addresses of tables indexed
# by a byte are made once, in front of a small loop, constants that repeat a
# byte take two instructions, and `x & c == c` doesn't need `c` in a register
# (GREENT_CRANELIFT_LOOP_CONST, _TABLE_BASE, _SHORT_CONST and _ALL_BITS=0 turn
# them off).
apply . cranelift-aarch64-loop-const.patch
# x86_64: a 32-bit value that was loaded or zero-extended is used as a 64-bit
# one without a copy (GREENT_CRANELIFT_ZEXT_LOAD=0 turns it off).
apply . cranelift-x64-zext-load.patch
# aarch64: `table[i & 63]` shifts the index in the address
# (GREENT_CRANELIFT_WIDE_SHL=0 turns it off).
apply . cranelift-aarch64-wide-shift.patch
# aarch64: a value that a register still holds isn't reloaded in a later block
# (GREENT_CRANELIFT_RELOAD_ACROSS=0, or GREENT_CRANELIFT_RELOAD_MERGE=0 for
# blocks that several lead to, turns it off).
apply . cranelift-aarch64-reload-across.patch
# aarch64: a 32-bit value that was loaded is added to an address without
# extending it (GREENT_CRANELIFT_ADD_LOADED=0 turns it off).
apply . cranelift-aarch64-add-loaded.patch
# aarch64: the same for the results of 32-bit arithmetic
# (GREENT_CRANELIFT_ADD_COMPUTED=0 turns it off).
apply . cranelift-aarch64-add-computed.patch
# A variable of a short loop without calls keeps its register through the whole
# loop when its live range is split (GREENT_CRANELIFT_LOOP_VARS=0 turns it off).
apply . cranelift-regalloc-loop-vars.patch
# Only in loops of up to 80 instructions, and not for a value that a longer
# loop around it carries too.
apply . cranelift-regalloc-loop-vars-short.patch
# aarch64: a loop computes the next value of a float or vector variable after the
# last use of the current one (GREENT_CRANELIFT_NEXT_VALUE=0 turns it off).
apply . wasmtime-next-value.patch
# A shared GC heap has a young part, and most collections copy only the live
# objects of that (GREENT_GENERATIONAL_GC=false turns it off).
apply . wasmtime-generational-gc.patch
# While more than half of the young objects survive, the young part is not used.
apply . wasmtime-generational-gc-survival.patch
# It is tried again without a collection of the whole heap in between.
apply . wasmtime-generational-gc-retry.patch
# A large array with many marked cards has its start recorded once, not for each.
apply . wasmtime-generational-gc-large-array.patch
# A generational heap for a run's only store, collected without stopping others.
apply . wasmtime-generational-gc-one-store.patch
# Inlining within a module: outside loops only callees of up to 600 CLIF
# instructions (GREENT_CRANELIFT_INLINE_MAX; 0 for no limit).
apply . wasmtime-inline-outside-loops.patch
# Start on code that is quick to compile and continue in the usual code for
# some functions (Module::new_quick, new_part, continue_in).
apply . wasmtime-quick-start.patch
# Leave out extensions whose upper half nothing uses (GREENT_CRANELIFT_LOW_BITS),
# and compute before a check what the program does (GREENT_CRANELIFT_KEEP_PLACE).
apply . cranelift-low-bits.patch
# The threads stopped for a shared heap's collection share it, and get the young
# chunks they had before it back.
apply . wasmtime-gc-together.patch
echo "vendored wasmtime $WASMTIME_REV into $dst"
