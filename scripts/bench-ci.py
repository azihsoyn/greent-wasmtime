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
    "x86_64": ["EDGE_SINK", "SMALL_BR_TABLE", "MASK_CMP", "DUP_RETURN", "TEST_BAND", "EPILOGUE_ADD", "REMAT_LOOP_EXIT",
               "REGALLOC_FREQ"],
    "aarch64": ["EDGE_SINK", "SMALL_BR_TABLE", "MASK_CMP", "DUP_RETURN", "TEST_BAND", "CMP_CONST", "CMN",
                "ONE_SP", "LSE_SWP", "STACK_SLACK", "REMAT_LOOP_EXIT", "REGALLOC_FREQ", "THREADED"],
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
                env[f"GREENT_CRANELIFT_{n}"] = "1" if n == "EPILOGUE_ADD" else "0"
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


def positions(rounds):
    """QuickJS with each change off, over `rounds` code positions (GREENT_CRANELIFT_SHIFT), paired by round."""
    import platform, random
    build()
    perf = perf_works()
    print(subprocess.run("lscpu | grep -E '^(Model name|Vendor ID)'", shell=True, capture_output=True, text=True).stdout)
    arch = platform.machine().replace("arm64", "aarch64")
    every = [n for n in SWITCHES[arch] if n != "EPILOGUE_ADD"] + ["JUMP_THREADING", "INLINE_COPY"]
    off = {"default": [], "default again": [], "everything": every}
    if arch == "x86_64":
        four = ["EDGE_SINK", "MASK_CMP", "REGALLOC_FREQ", "JUMP_THREADING"]
        for n in four:
            off[n] = [n]
        for i, a in enumerate(four):
            for b in four[i + 1:]:
                off[f"{a} {b}"] = [a, b]
        off["those four"] = four
        for n in four:
            off[f"everything but {n}"] = [x for x in every if x != n]
    else:
        g = ["TEST_BAND", "REMAT_LOOP_EXIT"]
        for more in (["LSE_SWP", "DUP_RETURN"], ["SMALL_BR_TABLE"], ["CMN"], ["MASK_CMP"], ["CMP_CONST"]):
            off[" ".join(g)] = list(g)
            g += more
        off[" ".join(g)] = list(g)
    names = list(off)
    work = [(f"qjs {n}", [G, "--dir", ".", f"{B}/qjs-switch.wasm", "--script", js, i])
            for n, js, i in (("typescript", "ts-fixed.js", "2"), ("raytrace", "rt-fixed.js", "40"))]
    work.append(("zstd -T1", [G, "--dir", f"{B}::/b", f"{ROOT}/guests/zstd/out/zstd.wasm", "-q", "-f", "-12", "-c", "-T1",
                              "/b/zstd-in"]))
    def env(n, r):
        e = {"GREENT_LLVM": "false", "GREENT_TIER": "false", "GREENT_CRANELIFT_SHIFT": str(r)}
        for x in off[n]:
            e[f"GREENT_CRANELIFT_{x}"] = "0"
        return e
    res, rnd = {}, random.Random(1)
    for r in range(rounds):
        for n in names:  # fills the compile cache
            run([*work[0][1][:-1], "1"], env(n, r), False)
            run(work[2][1], env(n, r), False)
        todo = [(b, n, cmd) for b, cmd in work for n in names] * 2
        rnd.shuffle(todo)
        for b, n, cmd in todo:
            res.setdefault((b, n, r), []).append(run(cmd, env(n, r), perf))
        print(f"position {r + 1}/{rounds} done, load {os.getloadavg()[0]:.1f}", flush=True)
    keys = ["time", "instructions", "cycles"] if perf else ["time"]
    print("\nWith each change off, against all on (+ = the change saves; mean over positions +- standard error)\n")
    print("| benchmark | off | " + " | ".join(keys) + " | by position |")
    print("| --- | --- | " + " | ".join("---:" for _ in keys) + " | --- |")
    for b, _ in work:
        for n in names[1:]:
            cells = []
            for k in keys:
                d = [(min(x[k] for x in res[b, n, r]) / min(x[k] for x in res[b, "default", r]) - 1) * 100 for r in range(rounds)]
                cells.append(f"{statistics.mean(d):+.2f}% +- {statistics.stdev(d) / rounds ** .5:.2f}")
            print(f"| {b} | {n} | " + " | ".join(cells) + " | " + " ".join(f"{x:+.1f}" for x in d) + " |")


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


def function_bytes(path, size_):
    """(name, code) of the first symbol of `size_` bytes, from an ELF64 file that may follow a header."""
    import struct
    d = open(path, "rb").read()
    d = d[d.index(b"\x7fELF"):]
    shoff, = struct.unpack_from("<Q", d, 0x28)
    size, num = struct.unpack_from("<HH", d, 0x3A)
    sh = [struct.unpack_from("<IIQQQQIIQQ", d, shoff + i * size) for i in range(num)]
    for s in sh:
        if s[1] == 2:
            names = sh[s[6]][4]
            for o in range(s[4], s[4] + s[5], 24):
                n, _, _, sec, val, sz = struct.unpack_from("<IBBHQQ", d, o)
                name = d[names + n:d.index(b"\0", names + n)].decode()
                if sz == size_:
                    return name, d[sh[sec][4] + val - sh[sec][3]:][:sz]
    raise SystemExit(f"no function of {size_} bytes in {path}")


def profile():
    """CPU-clock samples per instruction of JS_CallInternal (function 231) with each change off, with its code."""
    import base64, collections, glob, json, zlib
    build()
    sh("cd %s && cargo build --release --locked --features perf-map" % ROOT)
    res = {}
    for v in ["default", "REGALLOC_FREQ", "JUMP_THREADING", "MASK_CMP", "EDGE_SINK"]:
        e = {**os.environ, "GREENT_LLVM": "false", "GREENT_TIER": "false", "GREENT_CACHE": "false", "GREENT_PERF_MAP": "true",
             "GREENT_WORKERS": "1", "GREENT_SAVE_CODE": f"/tmp/{v}.cwasm"}
        if v != "default":
            e[f"GREENT_CRANELIFT_{v}"] = "0"
        p = subprocess.Popen(["perf", "record", "-q", "-F", "4000", "-e", "cpu-clock:u", "-o", "/tmp/perf.data",
                              G, "--dir", ".", f"{B}/qjs-switch.wasm", "--script", "ts-fixed.js", "6"], cwd=B, env=e, stdout=subprocess.DEVNULL)
        assert p.wait() == 0
        m = max(glob.glob("/tmp/perf-*.map"), key=os.path.getmtime)
        start, size = next((int(a, 16), int(b, 16)) for a, b, n in (l.rstrip("\n").split(" ", 2) for l in open(m)) if n == "JS_CallInternal")
        out = subprocess.run(["perf", "script", "-i", "/tmp/perf.data", "-F", "ip"], capture_output=True, text=True).stdout
        ips = collections.Counter(int(l, 16) - start for l in out.split() if start <= int(l, 16) < start + size)
        name, code = function_bytes(f"/tmp/{v}.cwasm", size)
        print(v, "samples", sum(ips.values()), "size", size, name, flush=True)
        res[v] = (sorted(ips.items()), name, code.hex())
        os.remove(m)
    t = base64.b64encode(zlib.compress(json.dumps(res).encode(), 9)).decode()
    for i in range(0, len(t), 4000):
        print("DATA " + t[i:i + 4000])


if __name__ == "__main__":
    import platform
    if platform.machine() == "x86_64":
        profile()
