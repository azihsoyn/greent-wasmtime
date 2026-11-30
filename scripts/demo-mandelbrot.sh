#!/bin/sh
# Renders the Mandelbrot set natively and on mnwasm with 1..6 workers, checks
# that every image is byte-identical to the native one, and prints timings.
# usage: scripts/demo-mandelbrot.sh [OUT_DIR]   (default: target/demo)
set -eu
cd "$(dirname "$0")/.."
OUT=${1:-target/demo}
ARGS="1600 1200 2000 8"
mkdir -p "$OUT"
(cd guests/mandelbrot && cargo build --release --quiet && cargo build --release --quiet --target wasm32-wasip1-threads)
cargo build --release --quiet
NATIVE=guests/mandelbrot/target/release/mandelbrot
WASM=guests/mandelbrot/target/wasm32-wasip1-threads/release/mandelbrot.wasm
# shellcheck disable=SC2086
$NATIVE $ARGS > "$OUT/native.pgm" 2> "$OUT/native.log"
printf '%-12s %s\n' native "$(grep -o 'render=[^ ]*' "$OUT/native.log")"
for w in 1 2 4 6; do
  # shellcheck disable=SC2086
  ./target/release/mnwasm --workers "$w" "$WASM" $ARGS > "$OUT/workers$w.pgm" 2> "$OUT/workers$w.log"
  if cmp -s "$OUT/native.pgm" "$OUT/workers$w.pgm"; then same="identical to native"; else same="DIFFERS from native"; fi
  printf '%-12s %s  %s\n' "workers=$w" "$(grep -o 'render=[^ ]*' "$OUT/workers$w.log")" "$same"
done
