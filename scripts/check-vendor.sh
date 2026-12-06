#!/bin/sh
# Checks that the vendor/wasmtime-src submodule is exactly what patches/ give:
# rebuilds the history with scripts/vendor-wasmtime.sh (whose commits are
# reproducible) and compares the commit ids.
# usage: scripts/check-vendor.sh
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
VENDOR_COMMIT=1 scripts/vendor-wasmtime.sh "$tmp" > /dev/null
want=$(git -C "$tmp/wasmtime-src" rev-parse HEAD)
have=$(git ls-tree HEAD vendor/wasmtime-src | awk '{print $3}')
if [ "$want" != "$have" ]; then
  echo "vendor/wasmtime-src is at $have, but patches/ give $want." >&2
  echo "Push $tmp/wasmtime-src to greent-wasmtime-vendor and move the submodule to $want." >&2
  exit 1
fi
echo "vendor/wasmtime-src matches patches/ ($want)"
