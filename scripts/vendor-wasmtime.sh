#!/bin/sh
# Fetches Wasmtime at a pinned commit of main into vendor/wasmtime-src and
# applies patches/ (Cargo.toml depends on that checkout).
# Refuses to overwrite an existing checkout: move it away first to re-vendor.
# usage: scripts/vendor-wasmtime.sh [DEST_DIR]   (default: vendor)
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
mkdir -p "$dst"
git -C "$dst" init --quiet
git -C "$dst" fetch --quiet --depth 1 https://github.com/bytecodealliance/wasmtime.git "$WASMTIME_REV"
git -C "$dst" -c advice.detachedHead=false checkout --quiet FETCH_HEAD
for p in "$PATCHES"/wasmtime-main-*.patch; do
  patch -d "$dst/crates/wasmtime" -p1 --quiet < "$p"
done
patch -d "$dst/crates/fiber" -p1 --quiet < "$PATCHES/wasmtime-fiber-main-handoff.patch"
patch -d "$dst" -p1 --quiet < "$PATCHES/wasmtime-store-memory.patch"
patch -d "$dst" -p1 --quiet < "$PATCHES/wasmtime-global-ptr.patch"
patch -d "$dst" -p1 --quiet < "$PATCHES/wasmtime-pinned-store-context.patch"
patch -d "$dst" -p1 --quiet < "$PATCHES/wasmtime-wast-pinned.patch"
patch -d "$dst" -p1 --quiet < "$PATCHES/wasmtime-pinned-resume.patch"
patch -d "$dst" -p1 --quiet < "$PATCHES/wasmtime-fiber-tsan.patch"
patch -d "$dst" -p1 --quiet < "$PATCHES/wasmtime-async-preemption.patch"
patch -d "$dst" -p1 --quiet < "$PATCHES/wasmtime-share-module-registry.patch"
patch -d "$dst" -p1 --quiet < "$PATCHES/wasmtime-external-compiler.patch"
patch -d "$dst" -p1 --quiet < "$PATCHES/wasmtime-greent-prefetch.patch"
# tests/wast.rs can compile with LLVM (feature greent-llvm), through a path
# dependency on crates/greent-llvm that assumes the default DEST_DIR.
patch -d "$dst" -p1 --quiet < "$PATCHES/wasmtime-wast-llvm.patch"
patch -d "$dst" -p1 --quiet < "$PATCHES/wasmtime-fixed-memory.patch"
# Experimental threaded dispatch for interpreter loops: GREENT_CRANELIFT_THREADED=1 (CLIF pass),
# =post or =post-shared (copy at emission, after regalloc; aarch64 only).
patch -d "$dst" -p1 --quiet < "$PATCHES/wasmtime-threaded-dispatch.patch"
# Cranelift codegen tuning for interpreter loops (on by default, each off with
# GREENT_CRANELIFT_<NAME>=0): EDGE_SINK, SMALL_BR_TABLE, CMP_CONST and CMN
# (aarch64), MASK_CMP; and GREENT_CRANELIFT_LICM_MAX_BLOCKS=N (off by default).
patch -d "$dst" -p1 --quiet < "$PATCHES/wasmtime-cranelift-codegen.patch"
echo "vendored wasmtime $WASMTIME_REV into $dst"
