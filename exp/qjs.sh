#!/bin/bash
# qjs.sh OUT: QuickJS as single-threaded wasm (switch dispatch, as scripts/bench-ci.py builds it) and the two Octane programs.
set -euo pipefail
out=$1; mkdir -p "$out"; cd "$out"
git -c advice.detachedHead=false clone -q --depth 1 --branch v0.18.0 https://github.com/quickjs-ng/quickjs.git q
git clone -q https://github.com/chromium/octane.git o
git -C o -c advice.detachedHead=false checkout -q 570ad1c
python3 - <<'P'
t = open("q/quickjs.c").read()
for a, b in (("#define ENABLE_DUMPS\n", "\n"), ("#define DIRECT_DISPATCH  1\n", "#define DIRECT_DISPATCH  0\n")):
    assert a in t
    t = t.replace(a, b)
open("q/quickjs.c", "w").write(t)
driver = """
var ITER = +scriptArgs[1];
for (var s of BenchmarkSuite.suites) for (var b of s.benchmarks) {
  b.Setup(); for (var i = 0; i < ITER; i++) b.run(); b.TearDown();
}
print("done " + ITER);
"""
for name, files in (("ts", ["base", "typescript", "typescript-input", "typescript-compiler"]), ("rt", ["base", "raytrace"])):
    open(name + "-fixed.js", "w").write("".join(open(f"o/{f}.js").read() for f in files) + driver)
P
cd q
"$WASI_SDK/bin/clang" --target=wasm32-wasip1 --sysroot="$WASI_SDK/share/wasi-sysroot" -O2 -D_GNU_SOURCE \
  -D_WASI_EMULATED_PROCESS_CLOCKS -D_WASI_EMULATED_SIGNAL -I. dtoa.c libregexp.c libunicode.c quickjs.c quickjs-libc.c \
  qjs.c gen/repl.c gen/standalone.c -lwasi-emulated-process-clocks -lwasi-emulated-signal -Wl,-z,stack-size=2097152 -o ../qjs.wasm
