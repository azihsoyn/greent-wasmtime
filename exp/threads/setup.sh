#!/bin/bash
# Compiles the program ahead of time where a runtime can, builds WAMR's iwasm with wasi-threads (x86_64 only: there is
# no wamrc for arm64), and writes the commands for threads.py to $GITHUB_ENV.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; T="$RUNNER_TEMP/thr"; mkdir -p "$T"
B="$PWD/greent/guests/cbench/out/bench-wasip1-threads.wasm"
W="$RUNNER_TEMP/wasmer/bin/wasmer"
"$WASMTIME46" compile -W threads=y,shared-memory=y "$B" -o "$T/b.cwasm"
"$W" compile --llvm --enable-threads "$B" -o "$T/b.wasmu" || "$W" compile --llvm "$B" -o "$T/b.wasmu"
wamr=
if [ "$(uname -m)" = x86_64 ]; then
  cd "$T"
  curl -fsSL -o wamrc.tar.gz https://github.com/bytecodealliance/wasm-micro-runtime/releases/download/WAMR-2.4.6/wamrc-2.4.6-x86_64-ubuntu-22.04.tar.gz
  echo "e80b2bae235264dd6f30c03b36b85d308de0433a3e8b5c6e3b646b337af923ff  wamrc.tar.gz" | sha256sum -c -
  mkdir -p wamrc && tar xf wamrc.tar.gz -C wamrc
  git clone -q --depth 1 -b WAMR-2.4.6 https://github.com/bytecodealliance/wasm-micro-runtime.git wamr
  test "$(git -C wamr rev-parse HEAD)" = 0fa421193212b3fb45c7f59ec53662cc2851fcc7
  cmake -S wamr/product-mini/platforms/linux -B iwasm -DCMAKE_BUILD_TYPE=Release -DWAMR_BUILD_LIB_WASI_THREADS=1 | tail -40
  cmake --build iwasm -j4 | tail -3
  "$(find "$T/wamrc" -type f -name wamrc)" --enable-multi-thread --opt-level=3 -o b.aot "$B"
  wamr=1
fi
{
  echo 'ENGINES<<EOF'
  python3 "$here/engines.py" "$B" "$T" "$here" "$W" "$wamr"
  echo EOF
} >> "$GITHUB_ENV"
