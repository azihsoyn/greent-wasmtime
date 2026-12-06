#!/bin/sh
# Runs Wasmtime's own wast suite (spec, misc and component-model tests) on the
# patched Wasmtime with the store context in the pinned register (docs/09).
# usage: scripts/wasmtime-wast.sh   (after git submodule update --init vendor/wasmtime-src)
set -eu
"$(dirname "$0")/fetch-wast-suites.sh"
cd "$(dirname "$0")/../vendor/wasmtime-src"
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
