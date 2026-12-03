# Rust and LLVM 23 for building and checking greent with --features llvm on
# Linux x86_64, also under emulation on Apple Silicon (docs/12):
#
#   docker build --platform linux/amd64 -t greent-llvm-amd64 -f scripts/docker/llvm-amd64.Dockerfile scripts/docker
#   docker run --rm --platform linux/amd64 -v "$PWD":/src -w /src \
#     -e CARGO_TARGET_DIR=/src/target-linux-x86 -e GREENT_BIN=./target-linux-x86/release/greent \
#     greent-llvm-amd64 sh -c 'cargo build --release --features llvm && GREENT_LLVM=true scripts/check.sh 1'
#
# For the wast suite under emulation, keep CARGO_TARGET_DIR on a Docker volume
# (builds on the bind mount lost files) and set WASMTIME_TEST_NO_HOG_MEMORY=1
# (Rosetta cannot reserve terabytes of address space).
FROM rust:1.98
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates wget gnupg perl \
 && wget -qO- https://apt.llvm.org/llvm-snapshot.gpg.key | gpg --dearmor -o /usr/share/keyrings/llvm.gpg \
 && echo "deb [signed-by=/usr/share/keyrings/llvm.gpg] http://apt.llvm.org/trixie/ llvm-toolchain-trixie-23 main" \
      > /etc/apt/sources.list.d/llvm.list \
 && apt-get update \
 && apt-get install -y --no-install-recommends llvm-23-dev libpolly-23-dev libzstd-dev zlib1g-dev \
      libclang-23-dev libclang-common-23-dev \
 && rm -rf /var/lib/apt/lists/*
ENV LLVM_SYS_231_PREFIX=/usr/lib/llvm-23
# bindgen (valgrind-requests, in Wasmtime's tests) needs libclang.
ENV LIBCLANG_PATH=/usr/lib/llvm-23/lib
# llvm-sys looks for llvm-config-23 first; under emulation a missing binary is
# not reported as NotFound, which stops its search.
RUN ln -s llvm-config /usr/lib/llvm-23/bin/llvm-config-23
# Wasmtime's test programs are built for these, as in CI's wast job.
RUN rustup target add wasm32-unknown-unknown wasm32-wasip1 wasm32-wasip1-threads
