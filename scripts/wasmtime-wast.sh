#!/bin/sh
# Runs Wasmtime's own wast suite (spec, misc and component-model tests) on the
# patched Wasmtime with the store context in the pinned register (docs/09).
# usage: scripts/wasmtime-wast.sh   (after git submodule update --init vendor/wasmtime-src)
set -eu
cd "$(dirname "$0")/../vendor/wasmtime-src"
# The test suites at the commits Wasmtime pins (the vendored tree leaves out
# its submodules).
suite() {
  [ -e "$1/.git" ] && return 0
  mkdir -p "$1"
  git -C "$1" init --quiet
  git -C "$1" fetch --quiet --depth 1 "$2" "$3"
  git -C "$1" -c advice.detachedHead=false checkout --quiet FETCH_HEAD
}
suite tests/spec_testsuite https://github.com/WebAssembly/testsuite 92a3d806c7d70f5b63f125e6155b8d76304509f1
suite tests/component-model https://github.com/WebAssembly/component-model d230073ce81c6634f175b4d0c5ad900b5253f1f4
cargo test --release --test wast --no-run

# fuel/costs.wast expects lazy table initialisation, which pinned_store_context
# turns off; it is checked below instead.
GREENT_WAST_PINNED=1 cargo test --release --test wast -- --skip fuel/costs.wast

# The same test fails without the pinned register once lazy table
# initialisation is off, so the difference is not the pinned register's. If
# this ever passes, run costs.wast with GREENT_WAST_PINNED again.
if GREENT_WAST_NO_LAZY=1 cargo test --release --test wast -- fuel/costs.wast > /dev/null 2>&1; then
  echo "fuel/costs.wast now passes with table_lazy_init(false); stop skipping it" >&2
  exit 1
fi
echo "wast suite passed with the pinned store context"
