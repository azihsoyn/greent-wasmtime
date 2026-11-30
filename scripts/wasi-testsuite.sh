#!/bin/sh
# Runs the official WASI test suite (WebAssembly/wasi-testsuite, preview 1
# tests) against greent. Fetches the suite at a pinned commit of its
# prod/testsuite-base branch, which carries prebuilt tests, into
# target/wasi-testsuite.
# usage: scripts/wasi-testsuite.sh   (GREENT_BIN overrides the binary)
set -eu
cd "$(dirname "$0")/.."
# prod/testsuite-base, 2026-11-20
SUITE_REV=de056c60895ff589996da758c91200cda41feebe
BIN=$(cd "$(dirname "${GREENT_BIN:-target/release/greent}")" && pwd)/$(basename "${GREENT_BIN:-target/release/greent}")
ADAPTER=$(pwd)/scripts/wasi-testsuite/greent.py
DIR=target/wasi-testsuite
if [ "$(git -C "$DIR" rev-parse HEAD 2>/dev/null)" != "$SUITE_REV" ]; then
  mkdir -p "$DIR"
  git -C "$DIR" init --quiet
  git -C "$DIR" fetch --quiet --depth 1 https://github.com/WebAssembly/wasi-testsuite.git "$SUITE_REV"
  git -C "$DIR" -c advice.detachedHead=false checkout --quiet --force FETCH_HEAD
fi
if [ ! -x "$DIR/.venv/bin/python" ]; then
  python3 -m venv "$DIR/.venv"
  "$DIR/.venv/bin/pip" install --quiet -r "$DIR/test-runner/requirements.txt"
fi
cd "$DIR"
GREENT="$BIN" .venv/bin/python run-tests --runtime-adapter "$ADAPTER" --disable-colors
