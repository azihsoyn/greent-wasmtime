#!/bin/sh
# Copies wasmtime and wasmtime-internal-fiber 51.0.0 and cranelift-codegen
# 0.138.0 from the cargo registry into vendor/ and applies patches/ (Cargo.toml's [patch.crates-io] points there).
# Refuses to overwrite an existing copy: move it away first to re-vendor.
# usage: scripts/vendor-wasmtime.sh [DEST_DIR]   (default: vendor)
set -eu
cd "$(dirname "$0")/.."
VERSION=51.0.0
DEST=${1:-vendor}
# Fetch through a throwaway manifest: the repository's own Cargo.toml patches
# these crates to vendor/, which does not exist yet on a fresh clone.
FETCH=$(mktemp -d)
trap 'rm -rf "$FETCH"' EXIT
mkdir "$FETCH/src" && : > "$FETCH/src/lib.rs"
cat > "$FETCH/Cargo.toml" <<TOML
[package]
name = "greent-vendor-fetch"
version = "0.0.0"
edition = "2024"
[dependencies]
wasmtime = { version = "=$VERSION", default-features = false }
wasmtime-internal-fiber = "=$VERSION"
cranelift-codegen = { version = "=0.138.0", default-features = false }
TOML
cargo fetch --quiet --manifest-path "$FETCH/Cargo.toml"
REGISTRY=$(dirname "$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/wasmtime-$VERSION | head -n 1)")

vendor() { # crate, target dir name, patch glob[, version]
  src="$REGISTRY/$1-${4:-$VERSION}"
  dst="$DEST/$2"
  if [ -e "$dst" ]; then
    echo "$dst exists; leaving it as is" >&2
    return
  fi
  mkdir -p "$DEST"
  cp -R "$src" "$dst"
  for p in $3; do
    patch -d "$dst" -p1 --quiet < "$p"
  done
  echo "vendored $1 ${4:-$VERSION} into $dst"
}

vendor wasmtime wasmtime "patches/wasmtime-51-*.patch"
vendor wasmtime-internal-fiber wasmtime-internal-fiber-patched "patches/wasmtime-internal-fiber-51-*.patch"
# Backport of wasmtime#15331: tell regalloc2 which blocks are cold, so the
# epoch check's slow path no longer forces spills inside hot loops.
vendor cranelift-codegen cranelift-codegen "patches/cranelift-codegen-0.138-*.patch" 0.138.0
