#!/usr/bin/env python3
"""Speed of zstd and QuickJS natively and on greent (Cranelift / LLVM), for CI
runners. Builds what it needs under bench/, then runs every variant in turn for
ROUNDS rounds and prints medians of time, and of instructions and cycles when
`perf` can count them.
usage: WASI_SDK=... scripts/bench-ci.py [ROUNDS]   (greent built with --features llvm)"""
import os, re, shutil, statistics, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
B = os.path.join(ROOT, "bench")
G = os.path.join(ROOT, "target/release/greent")
WASI = os.environ["WASI_SDK"]
ROUNDS = int(sys.argv[1]) if len(sys.argv) > 1 else 5
QJS_TAG, QJS_COMMIT = "v0.18.0", "d7215b0"
OCTANE_COMMIT = "570ad1c"


def sh(cmd, **kw):
    print("+", cmd if isinstance(cmd, str) else " ".join(cmd), flush=True)
    subprocess.run(cmd, check=True, shell=isinstance(cmd, str), **kw)


def build():
    os.makedirs(B, exist_ok=True)
    wcc = [f"{WASI}/bin/clang", "--target=wasm32-wasip1-threads", f"--sysroot={WASI}/share/wasi-sysroot",
           "-pthread", "-O2"]
    # zstd: the wasm from guests/zstd/build.sh, and the same sources natively.
    if not os.path.exists(f"{ROOT}/guests/zstd/out/zstd-prefetch.wasm"):
        sh([f"{ROOT}/guests/zstd/build.sh"])
    z = f"{ROOT}/guests/zstd/src"
    if not os.path.exists(f"{B}/zstd-native"):
        sh(f"cd {z} && cc -O2 -pthread -DZSTD_MULTITHREAD -DZSTD_NOBENCH -DZSTD_NODICT -DZSTD_NOTRACE "
           f"-DBACKTRACE_ENABLE=0 -Ilib -Ilib/common lib/common/*.c lib/compress/*.c lib/decompress/*.c $(ls lib/decompress/*.S 2>/dev/null) "
           f"programs/zstdcli.c programs/fileio.c programs/fileio_asyncio.c programs/util.c programs/timefn.c "
           f"-o {B}/zstd-native")
    for name, extra in (("nosimd", "-DZSTD_NO_INTRINSICS"), ("neither", "-DZSTD_NO_INTRINSICS -DNO_PREFETCH")):
        if not os.path.exists(f"{B}/zstd-native-{name}"):
            sh(f"cd {z} && cc -O2 -pthread {extra} -DZSTD_MULTITHREAD -DZSTD_NOBENCH -DZSTD_NODICT -DZSTD_NOTRACE "
               f"-DBACKTRACE_ENABLE=0 -Ilib -Ilib/common lib/common/*.c lib/compress/*.c lib/decompress/*.c $(ls lib/decompress/*.S 2>/dev/null) "
               f"programs/zstdcli.c programs/fileio.c programs/fileio_asyncio.c programs/util.c programs/timefn.c "
               f"-o {B}/zstd-native-{name}")
    if not os.path.exists(f"{B}/zstd-in"):
        # Wasmtime's Rust sources, concatenated (about 140 MB).
        sh(f"find {ROOT}/vendor/wasmtime-src -name '*.rs' | LC_ALL=C sort | xargs cat > {B}/zstd-in")
    # QuickJS (quickjs-ng) with switch dispatch, natively and as wasm, and
    # natively with computed goto.
    q = f"{B}/quickjs"
    if not os.path.exists(q):
        sh(["git", "-c", "advice.detachedHead=false", "clone", "--quiet", "--depth", "1", "--branch", QJS_TAG,
            "https://github.com/quickjs-ng/quickjs.git", q])
    assert subprocess.run(["git", "-C", q, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.startswith(QJS_COMMIT)
    srcs = [f"{q}/{f}" for f in ["dtoa.c", "libregexp.c", "libunicode.c", "quickjs-libc.c", "qjs.c", "gen/repl.c",
                                  "gen/standalone.c"]]
    sw = f"{B}/quickjs-switch.c"
    text = open(f"{q}/quickjs.c").read()
    assert "#define DIRECT_DISPATCH  1\n" in text
    open(sw, "w").write(text.replace("#define DIRECT_DISPATCH  1\n", "#define DIRECT_DISPATCH  0\n"))
    if not os.path.exists(f"{B}/qjs-native"):
        sh(["cc", "-O2", "-D_GNU_SOURCE", f"-I{q}", *srcs, f"{q}/quickjs.c", "-lm", "-lpthread", "-o", f"{B}/qjs-native"])
        sh(["cc", "-O2", "-D_GNU_SOURCE", f"-I{q}", *srcs, sw, "-lm", "-lpthread", "-o", f"{B}/qjs-native-switch"])
        sh(wcc + ["-D_GNU_SOURCE", "-D_WASI_EMULATED_PROCESS_CLOCKS", "-D_WASI_EMULATED_SIGNAL", f"-I{q}", *srcs, sw,
                  "-lwasi-emulated-process-clocks", "-lwasi-emulated-signal", "-Wl,-z,stack-size=2097152",
                  "-Wl,--import-memory,--export-memory,--max-memory=1073741824", "-o", f"{B}/qjs-switch.wasm"])
    # Octane's typescript, run a fixed number of times.
    o = f"{B}/octane"
    if not os.path.exists(o):
        sh(["git", "clone", "--quiet", "https://github.com/chromium/octane.git", o])
        sh(["git", "-C", o, "-c", "advice.detachedHead=false", "checkout", "--quiet", OCTANE_COMMIT])
    driver = """
var ITER = typeof scriptArgs !== "undefined" && scriptArgs.length > 1 ? +scriptArgs[1] : 10;
for (var s of BenchmarkSuite.suites) {
  for (var b of s.benchmarks) {
    b.Setup();
    for (var i = 0; i < ITER; i++) b.run();
    b.TearDown();
  }
}
print("done " + ITER);
"""
    with open(f"{B}/ts-fixed.js", "w") as f:
        for n in ["base.js", "typescript.js", "typescript-input.js", "typescript-compiler.js"]:
            f.write(open(f"{o}/{n}").read())
        f.write(driver)


def perf_works():
    if not shutil.which("perf"):
        return False
    p = subprocess.run(["perf", "stat", "-x,", "-e", "instructions:u", "true"], capture_output=True, text=True)
    return p.returncode == 0 and "not supported" not in p.stderr and "not counted" not in p.stderr


def variants():
    zargs = ["-q", "-f", "-12", "-c"]
    for t in ("1", "8"):
        yield f"zstd -T{t}", "native", [f"{B}/zstd-native", *zargs, f"-T{t}", f"{B}/zstd-in"], {}
        for v in ("cranelift", "llvm", "llvm (prefetch)"):
            wasm = "zstd-prefetch.wasm" if "prefetch" in v else "zstd.wasm"
            yield f"zstd -T{t}", v, [G, "--dir", f"{B}::/b", f"{ROOT}/guests/zstd/out/{wasm}", *zargs, f"-T{t}",
                                    "/b/zstd-in"], {"GREENT_LLVM": str(v != "cranelift").lower()}
    # EXPERIMENT: native zstd without SIMD (the wasm build has none), -T1.
    yield "zstd -T1 x", "native (no SIMD)", [f"{B}/zstd-native-nosimd", *zargs, "-T1", f"{B}/zstd-in"], {}
    yield "zstd -T1 x", "native (no SIMD, no prefetch)", [f"{B}/zstd-native-neither", *zargs, "-T1", f"{B}/zstd-in"], {}
    ts = ["--script", "ts-fixed.js", "4"]
    yield "qjs typescript", "native (goto)", [f"{B}/qjs-native", *ts], {}
    yield "qjs typescript", "native (switch)", [f"{B}/qjs-native-switch", *ts], {}
    for v in ("cranelift", "llvm"):
        yield "qjs typescript", v, [G, "--dir", ".", f"{B}/qjs-switch.wasm", *ts], {"GREENT_LLVM": str(v == "llvm").lower()}


def run(cmd, env, perf):
    full = (["perf", "stat", "-x,", "-e", "instructions:u,cycles:u"] if perf else []) + cmd
    p = subprocess.run(["/usr/bin/time", "-f", "real %e", *full], cwd=B, env={**os.environ, **env},
                       stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, timeout=1200)
    if p.returncode != 0:
        raise SystemExit(f"{cmd} failed:\n{p.stderr[-2000:]}")
    r = {"time": float(re.search(r"real ([\d.]+)", p.stderr).group(1))}
    for line in p.stderr.splitlines():
        f = line.split(",")
        if len(f) > 2 and f[0].isdigit() and f[2].startswith(("instructions", "cycles")):
            r[f[2].split(":")[0]] = int(f[0])
    return r


def main():
    build()
    perf = perf_works()
    cpu = subprocess.run("lscpu | grep -E '^(Model name|Vendor ID)'", shell=True, capture_output=True, text=True).stdout
    print(f"perf counters: {perf}\n{cpu}", flush=True)
    vs = list(variants())
    for _, _, cmd, env in vs:  # fills the compile cache
        if cmd[0] == G:
            run(cmd, env, False)
    res = {}
    for r in range(ROUNDS):
        for bench, name, cmd, env in vs:
            res.setdefault((bench, name), []).append(run(cmd, env, perf))
        print(f"round {r + 1}/{ROUNDS} done, load {os.getloadavg()[0]:.1f}", flush=True)
    keys = ["time", "instructions", "cycles"] if perf else ["time"]
    print("\n| benchmark | variant | " + " | ".join(keys) + " |")
    print("| --- | --- | " + " | ".join("---" for _ in keys) + " |")
    for (bench, name), rs in res.items():
        cells = []
        for k in keys:
            m = statistics.median(x[k] for x in rs)
            cells.append(f"{m:.3f} s" if k == "time" else f"{m / 1e9:.2f} G")
        print(f"| {bench} | {name} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main()
