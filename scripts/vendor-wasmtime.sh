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
# wasmtime main, 2026-11-29 ("cranelift: reject big-endian atomic_cas.i128 on x64 (#15464)")
WASMTIME_REV=88b8d15bf0b2ff02fe31848da1376fa3d0c927fe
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
  # which scripts/wasmtime-wast.sh fetches itself.
  git -C "$dst" checkout --quiet --orphan main
  git -C "$dst" rm --quiet --cached -f tests/spec_testsuite tests/wasi-testsuite tests/component-model
  git -C "$dst" rm --quiet -f .gitmodules
  commit "Wasmtime $WASMTIME_REV"
fi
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
# Experimental threaded dispatch for interpreter loops: GREENT_CRANELIFT_THREADED=1 (CLIF pass),
# =post or =post-shared (copy at emission, after regalloc; aarch64 only).
apply . wasmtime-threaded-dispatch.patch
# Cranelift codegen tuning for interpreter loops (on by default, each off with
# GREENT_CRANELIFT_<NAME>=0): EDGE_SINK, SMALL_BR_TABLE, CMP_CONST and CMN
# (aarch64), MASK_CMP; and GREENT_CRANELIFT_LICM_MAX_BLOCKS=N (off by default).
apply . wasmtime-cranelift-codegen.patch
echo "vendored wasmtime $WASMTIME_REV into $dst"
