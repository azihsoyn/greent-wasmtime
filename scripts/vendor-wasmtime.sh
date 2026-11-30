#!/bin/sh
# Copies wasmtime 51.0.0 from the cargo registry into vendor/ and applies patches/*.patch.
# Cargo.toml's [patch.crates-io] points at vendor/wasmtime. Re-run after changing a patch.
set -eu
cd "$(dirname "$0")/.."
VERSION=51.0.0
cargo fetch --quiet
SRC=$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/wasmtime-$VERSION | head -n 1)
rm -rf vendor/wasmtime
mkdir -p vendor
cp -R "$SRC" vendor/wasmtime
for p in patches/wasmtime-51-*.patch; do
  patch -d vendor/wasmtime -p1 --quiet < "$p"
done
echo "vendored wasmtime $VERSION with $(ls patches/wasmtime-51-*.patch | wc -l | tr -d ' ') patch(es)"
