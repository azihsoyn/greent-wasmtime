#!/bin/bash
# Downloads Wasmer 7.6.0 into $RUNNER_TEMP/wasmer, checks it, and builds run.c.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
if [ "$(uname -m)" = x86_64 ]; then a=amd64 h=82f7efcd2af16a79498d2edde4ea1b6588440c88e7ec82560feea92f6fd5c417
else a=aarch64 h=e9371a45b30661c78810119b2a130f76762b52562f5a50881d1096e6eb3f0f10; fi
mkdir -p "$RUNNER_TEMP/wasmer" && cd "$RUNNER_TEMP/wasmer"
curl -fsSL -o w.tar.gz "https://github.com/wasmerio/wasmer/releases/download/v7.6.0/wasmer-linux-$a.tar.gz"
echo "$h  w.tar.gz" | sha256sum -c -
tar xf w.tar.gz
ls -l bin lib include
gcc -O2 "$here/run.c" -o run -Iinclude -Llib -lwasmer -Wl,-rpath,"$PWD/lib"
echo "WASMER=$PWD" >> "$GITHUB_ENV"
