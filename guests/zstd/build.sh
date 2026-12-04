#!/bin/sh
# Builds the unmodified zstd command-line tool (with multithreaded compression,
# `-T`) for wasm32-wasip1-threads: out/zstd.wasm, and out/zstd-prefetch.wasm
# with zstd's prefetches kept as calls to greent.prefetch
# (guests/include/greent-prefetch.h).
# The only stand-in is chown(), which wasi-libc lacks; it becomes a no-op.
# usage: WASI_SDK=/path/to/wasi-sdk-34.0-arm64-macos guests/zstd/build.sh
set -eu
cd "$(dirname "$0")"
: "${WASI_SDK:?set WASI_SDK to an unpacked wasi-sdk (>= 34)}"
TAG=v1.5.7
COMMIT=f8745da6ff1ad1e7bab384bd1f9d742439278e99
if [ ! -d src ]; then
  git -c advice.detachedHead=false clone --quiet --depth 1 --branch "$TAG" https://github.com/facebook/zstd.git src
fi
[ "$(git -C src rev-parse HEAD)" = "$COMMIT" ] || { echo "src is not zstd $TAG ($COMMIT)" >&2; exit 1; }
mkdir -p out
cd src
build() {
  out=$1
  shift
  "$WASI_SDK/bin/clang" "$@" --target=wasm32-wasip1-threads --sysroot="$WASI_SDK/share/wasi-sysroot" -pthread -O2 \
    -DZSTD_MULTITHREAD -DZSTD_NOBENCH -DZSTD_NODICT -DZSTD_NOTRACE -DBACKTRACE_ENABLE=0 \
    -D_WASI_EMULATED_SIGNAL -D_WASI_EMULATED_PROCESS_CLOCKS '-Dchown(path,uid,gid)=0' \
    -Ilib -Ilib/common lib/common/*.c lib/compress/*.c lib/decompress/*.c \
    programs/zstdcli.c programs/fileio.c programs/fileio_asyncio.c programs/util.c programs/timefn.c \
    -lwasi-emulated-signal -lwasi-emulated-process-clocks \
    -Wl,--import-memory,--export-memory,--max-memory=1073741824 -o "../out/$out"
}
build zstd.wasm
# The same with zstd's prefetches kept, as calls to greent.prefetch.
build zstd-prefetch.wasm -include ../../include/greent-prefetch.h
