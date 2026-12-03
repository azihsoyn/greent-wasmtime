#!/bin/sh
# Runs Wasmtime's wast suite with defined functions compiled by LLVM where it
# can (docs/12), with and without the store context in the pinned register.
# usage: LLVM_SYS_231_PREFIX=/opt/homebrew/opt/llvm scripts/wasmtime-wast-llvm.sh
#        (after scripts/vendor-wasmtime.sh; needs LLVM 23)
set -eu
cd "$(dirname "$0")/../vendor/wasmtime-src"
git submodule update --init --depth 1 tests/spec_testsuite tests/component-model
cargo test --release --features greent-llvm --test wast --no-run

# fuel/costs.wast is skipped with the pinned register as in wasmtime-wast.sh.
GREENT_WAST_LLVM=1 GREENT_WAST_PINNED=1 \
  cargo test --release --features greent-llvm --test wast -- --skip fuel/costs.wast
GREENT_WAST_LLVM=1 cargo test --release --features greent-llvm --test wast
echo "wast suite passed with LLVM"
