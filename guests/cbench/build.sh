#!/bin/sh
# Builds bench.c three ways with wasi-sdk >= 34 (which ships the
# experimental-coop-threads sysroot):
#   out/bench-wasip1-threads.wasm  wasi-threads (greent, wasmtime <= 46)
#   out/bench-coop.wasm            WASIp3 component-model cooperative threads
#   out/bench-native               host build (FMA contraction off, so the
#                                  Mandelbrot image matches the wasm builds)
# and echo.c (a thread-per-connection TCP echo server) for wasi-threads and the host.
# usage: WASI_SDK=/path/to/wasi-sdk-34.0-arm64-macos guests/cbench/build.sh
set -eu
cd "$(dirname "$0")"
: "${WASI_SDK:?set WASI_SDK to an unpacked wasi-sdk (>= 34)}"
mkdir -p out
"$WASI_SDK/bin/clang" --target=wasm32-wasip1-threads --sysroot="$WASI_SDK/share/wasi-sysroot" \
  -pthread -O2 -Wl,--import-memory,--export-memory,--max-memory=1073741824 bench.c -o out/bench-wasip1-threads.wasm
"$WASI_SDK/bin/clang" --target=wasm32-wasip3 --sysroot="$WASI_SDK/share/wasi-sysroot/experimental-coop-threads" \
  -pthread -O2 bench.c -o out/bench-coop.wasm
cc -O2 -ffp-contract=off -pthread bench.c -o out/bench-native
# Thread-per-connection echo server; 4 GiB of memory for tens of thousands of 64 KiB stacks.
"$WASI_SDK/bin/clang" --target=wasm32-wasip1-threads --sysroot="$WASI_SDK/share/wasi-sysroot" \
  -pthread -O2 -Wl,--import-memory,--export-memory,--max-memory=4294967296 echo.c -o out/echo-wasip1-threads.wasm
cc -O2 -pthread echo.c -o out/echo-native
