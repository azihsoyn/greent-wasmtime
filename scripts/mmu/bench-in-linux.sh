#!/bin/sh
# Runs inside a Linux container: builds the wasmtime CLI from a checkout of
# wasmtime PR #12990 mounted at /src and times the single-threaded Mandelbrot
# guest (wasm32-wasip1, mounted at /guests) with no checks, epoch, and MMU
# interruption. MMU interruption is Linux-only.
#
#   docker run --rm -v <pr-checkout>:/src:ro -v <dir with mandelbrot.wasm>:/guests:ro \
#     -v $PWD/scripts/mmu/bench-in-linux.sh:/bench.sh:ro rust:1.98 /bench.sh
set -eu
cd /src
CARGO_TARGET_DIR=/tmp/t cargo build --release --quiet
W=/tmp/t/release/wasmtime
G=/guests/mandelbrot.wasm
for i in 1 2 3; do
  for mode in none epoch mmu; do
    case $mode in
      none) flags="" ;;
      epoch) flags="-W epoch-interruption=y,timeout=600s" ;;
      mmu) flags="-W mmu-interruption=y,timeout=600s" ;;
    esac
    # shellcheck disable=SC2086
    $W run $flags "$G" 1600 1200 2000 0 > /dev/null 2> /tmp/err || true
    printf '%-6s %s\n' "$mode" "$(grep -o 'render=[^ ]*' /tmp/err || tail -1 /tmp/err)"
  done
done
