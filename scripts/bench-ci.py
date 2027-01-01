#!/usr/bin/env python3
"""Speed of zstd and QuickJS natively and on greent (Cranelift / LLVM), for CI
runners. Builds what it needs under bench/, then runs every variant in turn for
ROUNDS rounds and prints medians of time, and of instructions and cycles when
`perf` can count them.
usage: WASI_SDK=... scripts/bench-ci.py [ROUNDS]   (greent built with --features llvm)
       WASI_SDK=... scripts/bench-ci.py ROUNDS --switches
  --switches: zstd and QuickJS on greent (Cranelift) with every
  GREENT_CRANELIFT_* change on and with each one off in turn, against all on."""
import os, re, shutil, statistics, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
B = os.path.join(ROOT, "bench")
G = os.path.join(ROOT, "target/release/greent")
WASI = os.environ["WASI_SDK"]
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
    # Both without ENABLE_DUMPS, as guests/quickjs/build.sh builds it: it
    # checks a debug flag before every bytecode instruction.
    gt, sw = f"{B}/quickjs-goto.c", f"{B}/quickjs-switch.c"
    text = open(f"{q}/quickjs.c").read()
    assert "#define DIRECT_DISPATCH  1\n" in text and "#define ENABLE_DUMPS\n" in text
    text = text.replace("#define ENABLE_DUMPS\n", "/* ENABLE_DUMPS: off */\n")
    open(gt, "w").write(text)
    open(sw, "w").write(text.replace("#define DIRECT_DISPATCH  1\n", "#define DIRECT_DISPATCH  0\n"))
    if not os.path.exists(f"{B}/qjs-native"):
        sh(["cc", "-O2", "-D_GNU_SOURCE", f"-I{q}", *srcs, gt, "-lm", "-lpthread", "-o", f"{B}/qjs-native"])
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
    # Octane's raytrace the same way (property accesses and float math).
    with open(f"{B}/rt-fixed.js", "w") as f:
        for n in ["base.js", "raytrace.js"]:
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
        for v in ("cranelift", "cranelift (prefetch)", "llvm", "llvm (prefetch)"):
            wasm = "zstd-prefetch.wasm" if "prefetch" in v else "zstd.wasm"
            yield f"zstd -T{t}", v, [G, "--dir", f"{B}::/b", f"{ROOT}/guests/zstd/out/{wasm}", *zargs, f"-T{t}",
                                    "/b/zstd-in"], {"GREENT_LLVM": str(v.startswith("llvm")).lower()}
    ts = ["--script", "ts-fixed.js", "4"]
    yield "qjs typescript", "native (goto)", [f"{B}/qjs-native", *ts], {}
    yield "qjs typescript", "native (switch)", [f"{B}/qjs-native-switch", *ts], {}
    for v in ("cranelift", "llvm"):
        yield "qjs typescript", v, [G, "--dir", ".", f"{B}/qjs-switch.wasm", *ts], {"GREENT_LLVM": str(v == "llvm").lower()}


# greent's Cranelift changes that are on by default, with the value that turns
# each off, per architecture (the others do not touch its code).
SWITCHES = {
    "x86_64": ["EDGE_SINK", "SMALL_BR_TABLE", "DUP_RETURN",
               "REGALLOC_FREQ", "REGALLOC_USES", "THREADED", "LOOP_ROTATE", "TAIL_FIRST", "AND_NOT",
                "ARRAY_ADDR", "INLINE_SELF", "INLINE_MAX", "FCMP_NOT", "SPILL_OPERANDS", "RELOAD_COPY", "STATIC_TABLE", "MASK32", "REMAT_CMP", "TEST_BAND",
                "FULL_TABLE", "BRANCH_VALUES", "WIDE_SUM", "STACK_ARG",
                "OR_SUM", "MUL_LEA", "X64_SLACK", "SHORT_JUMPS", "FIT_LOOPS", "SHORT_ADD",
                "STORE_XCHG", "LOOP_ADDRESS", "CMP_MASK", "LEAF_FRAME", "ZEXT_LOAD", "LOOP_VARS", "LOW_BITS", "KEEP_PLACE"],
    "aarch64": ["EDGE_SINK", "SMALL_BR_TABLE", "DUP_RETURN", "CMP_CONST", "CMN",
                "ONE_SP", "LSE_SWP", "STACK_SLACK", "REGALLOC_FREQ", "REGALLOC_USES", "THREADED", "LOOP_ROTATE", "TAIL_FIRST", "AND_NOT",
                "ARRAY_ADDR", "INLINE_SELF", "INLINE_MAX", "SHIFT_LOGIC", "FCMP_NOT", "ADD_IMM24", "RELOAD_COPY", "STATIC_TABLE", "STORE_ZERO", "SHARE_ADDEND", "MASK32", "REMAT_CMP", "CCMP", "PAIR_SPILLS", "SADD_OVERFLOW", "TEST_BAND",
                "FULL_TABLE", "BRANCH_VALUES",
                "OR_SUM", "LEAF_FRAME", "ADDP", "CSSC",
                "LOOP_CONST", "TABLE_BASE", "SHORT_CONST", "ALL_BITS",
                "WIDE_SHL", "RELOAD_ACROSS", "RELOAD_MERGE", "ADD_LOADED", "ADD_COMPUTED", "LOOP_VARS",
                "NEXT_VALUE", "LOW_BITS", "KEEP_PLACE"],
}


def switch_variants():
    import platform
    zargs = ["-q", "-f", "-12", "-c"]
    work = [(f"zstd -T{t}", [G, "--dir", f"{B}::/b", f"{ROOT}/guests/zstd/out/zstd.wasm", *zargs, f"-T{t}",
                             "/b/zstd-in"]) for t in ("1", "8")]
    work += [(f"qjs {n}", [G, "--dir", ".", f"{B}/qjs-switch.wasm", "--script", js, i])
             for n, js, i in (("typescript", "ts-fixed.js", "4"), ("raytrace", "rt-fixed.js", "40"))]
    names = ["default"] + SWITCHES[platform.machine().replace("arm64", "aarch64")]
    for bench, cmd in work:
        for n in names:
            env = {"GREENT_LLVM": "false"}
            if n != "default":
                env[f"GREENT_CRANELIFT_{n}"] = "0"
            yield bench, n, cmd, env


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
    rounds = int(sys.argv[1]) if len(sys.argv) > 1 else 5
    build()
    perf = perf_works()
    cpu = subprocess.run("lscpu | grep -E '^(Model name|Vendor ID)'", shell=True, capture_output=True, text=True).stdout
    print(f"perf counters: {perf}\n{cpu}", flush=True)
    switches = "--switches" in sys.argv
    vs = list(switch_variants() if switches else variants())
    for _, _, cmd, env in vs:  # fills the compile cache
        if cmd[0] == G:
            run(cmd, env, False)
    res = {}
    for r in range(rounds):
        for bench, name, cmd, env in vs:
            res.setdefault((bench, name), []).append(run(cmd, env, perf))
        print(f"round {r + 1}/{rounds} done, load {os.getloadavg()[0]:.1f}", flush=True)
    keys = ["time", "instructions", "cycles"] if perf else ["time"]
    if switches:
        # With a change off, against everything on: + means the change saves.
        print("\nWith each change off, against all on (+ = the change saves; medians of", rounds, "rounds)\n")
        print("| benchmark | off | " + " | ".join(keys) + " |")
        print("| --- | --- | " + " | ".join("---:" for _ in keys) + " |")
        for (bench, name), rs in res.items():
            if name == "default":
                base = {k: statistics.median(x[k] for x in rs) for k in keys}
                print(f"| {bench} | (all on) | " + " | ".join(
                    f"{base[k]:.3f} s" if k == "time" else f"{base[k] / 1e9:.3f} G" for k in keys) + " |")
                continue
            cells = [f"{(statistics.median(x[k] for x in rs) / base[k] - 1) * 100:+.2f}%" for k in keys]
            print(f"| {bench} | {name} | " + " | ".join(cells) + " |")
        return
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
