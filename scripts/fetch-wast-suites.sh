#!/bin/sh
# Fetches the wast test suites into vendor/wasmtime-src/tests at the commits
# Wasmtime pins (the vendored tree leaves out its submodules).
# usage: scripts/fetch-wast-suites.sh
set -eu
cd "$(dirname "$0")/../vendor/wasmtime-src"
suite() {
  [ -e "$1/.git" ] && return 0
  mkdir -p "$1"
  git -C "$1" init --quiet
  git -C "$1" fetch --quiet --depth 1 "$2" "$3"
  git -C "$1" -c advice.detachedHead=false checkout --quiet FETCH_HEAD
}
suite tests/spec_testsuite https://github.com/WebAssembly/testsuite 92a3d806c7d70f5b63f125e6155b8d76304509f1
suite tests/component-model https://github.com/WebAssembly/component-model d230073ce81c6634f175b4d0c5ad900b5253f1f4
