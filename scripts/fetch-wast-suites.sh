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
suite tests/spec_testsuite https://github.com/WebAssembly/testsuite 9caf65f18b7769027564a44649a3c54ed7488d40
suite tests/component-model https://github.com/WebAssembly/component-model 79e3205ce5226dbe7dcd0ab9e6279624b9785c8c
