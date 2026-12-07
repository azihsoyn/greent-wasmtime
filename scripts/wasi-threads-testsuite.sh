#!/bin/sh
# Runs the wasi-threads proposal tests of the official WASI test suite
# (WebAssembly/wasi-testsuite, prod/testsuite-all, tests/proposals/wasi-threads)
# against greent: each test must exit with the code its .json names (0 when
# it names none). Fetched at a pinned commit into target/wasi-testsuite-all.
# usage: scripts/wasi-threads-testsuite.sh   (GREENT_BIN overrides the binary)
set -eu
cd "$(dirname "$0")/.."
# prod/testsuite-all, 2026-06-07
SUITE_REV=3db7f5d1bf71ef31024aa153807e2f243b2e6d24
BIN=$(cd "$(dirname "${GREENT_BIN:-target/release/greent}")" && pwd)/$(basename "${GREENT_BIN:-target/release/greent}")
DIR=target/wasi-testsuite-all
if [ "$(git -C "$DIR" rev-parse HEAD 2>/dev/null)" != "$SUITE_REV" ]; then
  mkdir -p "$DIR"
  git -C "$DIR" init --quiet
  git -C "$DIR" fetch --quiet --depth 1 https://github.com/WebAssembly/wasi-testsuite.git "$SUITE_REV"
  git -C "$DIR" -c advice.detachedHead=false checkout --quiet --force FETCH_HEAD
fi
cd "$DIR/tests/proposals/wasi-threads"
# The *_wasi_read tests park a thread in a read of stdin while another thread
# exits or returns, so stdin must block, not end (CI gives /dev/null): a FIFO
# this script holds open for writing and never writes.
fifo=$(mktemp -u "${TMPDIR:-/tmp}/greent-stdin.XXXXXX")
mkfifo "$fifo"
trap 'rm -f "$fifo"' EXIT
exec 3<>"$fifo"
runs=0 fails=0
for wasm in *.wasm; do
  t=${wasm%.wasm}
  want=0
  if [ -f "$t.json" ]; then
    want=$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1])).get("exit_code", 0))' "$t.json")
  fi
  runs=$((runs + 1))
  set +e
  # perl's alarm: macOS has no timeout(1).
  out=$(perl -e 'alarm 60; exec @ARGV' "$BIN" "$wasm" 2>&1 <"$fifo")
  got=$?
  set -e
  if [ "$got" != "$want" ]; then
    fails=$((fails + 1))
    echo "FAIL $t: exit $got, want $want"
    printf '%s\n' "$out" | tail -5
  fi
done
echo "wasi-threads tests: runs=$runs failures=$fails"
[ "$fails" -eq 0 ]
