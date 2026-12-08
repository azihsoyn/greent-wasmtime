#!/usr/bin/env python3
"""Where zstd -T1 or QuickJS (Octane's typescript or raytrace) spends its cycles, natively
and on greent (Cranelift / LLVM), for CI runners. fib profiles guests/wat/fib.wat (shaped
like Ayu's recursive fib) on Cranelift and LLVM, to compare their code per instruction. qjs-chan profiles QuickJS's channels
(guests/quickjs, greent with LLVM only: native qjs has none): round trips between two
threads, and sends and receives on one thread. Prints, per variant, counts of a few hardware events
(`perf stat`), then per function the share of cycles and instructions and the
cycles per instruction (`perf record`; greent's functions are named through
its perf map). Leaves the profiles, perf maps and compiled code in
bench/profile/ for a closer look, with the wasm it ran.
usage: WASI_SDK=... scripts/profile-ci.py [zstd|qjs|qjs-raytrace|qjs-chan|fib] [TOP]   (greent built with --features llvm,perf-map)"""
import glob, importlib.util, os, re, shutil, subprocess, sys

spec = importlib.util.spec_from_file_location("bench_ci", os.path.join(os.path.dirname(os.path.abspath(__file__)), "bench-ci.py"))
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)
B, G, ROOT = bench.B, bench.G, bench.ROOT
P = os.path.join(B, "profile")
TARGET = sys.argv[1] if len(sys.argv) > 1 else "zstd"
TOP = int(sys.argv[2]) if len(sys.argv) > 2 else 25
# The function whose instructions are annotated.
HOT = {"zstd": "ZSTD_RowFindBestMatch_noDict_5_6", "qjs": "JS_CallInternal",
       "qjs-raytrace": "JS_CallInternal", "qjs-chan": "JS_CallInternal", "fib": "fib"}[TARGET]
STAT_EVENTS = ["cycles:u", "instructions:u", "branches:u", "branch-misses:u", "L1-dcache-loads:u",
               "L1-dcache-load-misses:u", "LLC-load-misses:u", "dTLB-load-misses:u", "iTLB-load-misses:u",
               "L1-icache-load-misses:u"]


# Native builds without what the wasm build cannot use: prefetching (wasm has
# no prefetch instruction) and SIMD (the wasm build has no simd128 path).
NATIVE = {"native": [], "native-noprefetch": ["-DNO_PREFETCH"], "native-nosimd": ["-DZSTD_NO_INTRINSICS"],
          "native-neither": ["-DNO_PREFETCH", "-DZSTD_NO_INTRINSICS"]}


def build_native():
    z = f"{ROOT}/guests/zstd/src"
    for name, flags in NATIVE.items():
        out = f"{P}/zstd-{name}"
        if not os.path.exists(out):
            bench.sh(f"cd {z} && cc -O2 -pthread {' '.join(flags)} -DZSTD_MULTITHREAD -DZSTD_NOBENCH -DZSTD_NODICT "
                     f"-DZSTD_NOTRACE -DBACKTRACE_ENABLE=0 -Ilib -Ilib/common lib/common/*.c lib/compress/*.c "
                     f"lib/decompress/*.c $(ls lib/decompress/*.S 2>/dev/null) programs/zstdcli.c programs/fileio.c "
                     f"programs/fileio_asyncio.c programs/util.c programs/timefn.c -o {out}")


def variants():
    if TARGET == "fib":
        # The switches of the change being measured (now the stack-check slack
        # and `test`/`tst` of `band`), all off, each alone, and all on.
        # cranelift-before runs again last to show the run-to-run noise.
        slack, test = {"GREENT_CRANELIFT_STACK_SLACK": "0"}, {"GREENT_CRANELIFT_TEST_BAND": "0"}
        for v, env in (("cranelift-before", {**slack, **test}), ("cranelift-slack-only", test),
                       ("cranelift-test-only", slack), ("cranelift", {}), ("llvm", {}),
                       ("cranelift-before-again", {**slack, **test})):
            yield v, [G, "--workers", "1", f"{ROOT}/guests/wat/fib.wat"], {
                **env, "GREENT_LLVM": str(v == "llvm").lower(),
                "GREENT_PERF_MAP": "true", "GREENT_SAVE_CODE": f"{P}/{v}.cwasm"}
        return
    if TARGET == "qjs-chan":
        chan = f"{ROOT}/guests/quickjs/js/chan"
        for mode, n in (("roundtrip", "300000"), ("local", "1000000")):
            yield f"llvm-{mode}", [G, "--workers", "2", "--dir", chan, f"{ROOT}/guests/quickjs/out/qjs.wasm",
                                   f"{chan}/bench.ts", mode, n], {
                "GREENT_LLVM": "true", "GREENT_PERF_MAP": "true", "GREENT_SAVE_CODE": f"{P}/llvm.cwasm"}
        return
    if TARGET.startswith("qjs"):
        ts = ["--script", "rt-fixed.js", "60"] if TARGET == "qjs-raytrace" else ["--script", "ts-fixed.js", "4"]
        yield "native-goto", [f"{B}/qjs-native", *ts], {}
        yield "native-switch", [f"{B}/qjs-native-switch", *ts], {}
        for v in ("cranelift", "llvm"):
            yield v, [G, "--dir", ".", f"{B}/qjs-switch.wasm", *ts], {
                "GREENT_LLVM": str(v == "llvm").lower(), "GREENT_PERF_MAP": "true", "GREENT_SAVE_CODE": f"{P}/{v}.cwasm"}
        return
    args = ["-q", "-f", "-12", "-c", "-T1"]
    for name in NATIVE:
        yield name, [f"{P}/zstd-{name}", *args, f"{B}/zstd-in"], {}
    for v in ("cranelift", "llvm", "llvm-prefetch"):
        wasm = "zstd-prefetch.wasm" if v == "llvm-prefetch" else "zstd.wasm"
        yield v, [G, "--dir", f"{B}::/b", f"{ROOT}/guests/zstd/out/{wasm}", *args, "/b/zstd-in"], {
            "GREENT_LLVM": str(v != "cranelift").lower(), "GREENT_PERF_MAP": "true",
            "GREENT_SAVE_CODE": f"{P}/{v}.cwasm"}


def run(cmd, env, **kw):
    p = subprocess.run(cmd, cwd=B, env={**os.environ, **env}, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
                       text=True, timeout=1200, **kw)
    if p.returncode != 0:
        raise SystemExit(f"{cmd} failed:\n{p.stderr[-3000:]}")
    return p.stderr


def usable_events():
    return [e for e in STAT_EVENTS
            if subprocess.run(["perf", "stat", "-x,", "-e", e, "true"], capture_output=True).returncode == 0]


def stat(cmd, env, events):
    out = run(["perf", "stat", "-x,", "-e", ",".join(events), *cmd], env)
    r = {}
    for line in out.splitlines():
        f = line.split(",")
        if len(f) > 2 and f[2] in events:
            r[f[2].split(":")[0]] = int(f[0]) if f[0].isdigit() else None
    return r


def record(name, cmd, env):
    data = f"{P}/{name}.data"
    run(["perf", "record", "-q", "-F", "2000", "-e", "cycles:u", "-e", "instructions:u", "-o", data, *cmd], env)
    for m in glob.glob("/tmp/perf-*.map"):  # perf report reads it by pid; keep a copy with the profile
        shutil.copy(m, P)
    rep = subprocess.run(["perf", "report", "-i", data, "--stdio", "--no-children", "--sort", "sym", "-g", "none",
                          "--percent-limit", "0.2"], capture_output=True, text=True, check=True).stdout
    funcs, event, totals = {}, None, {}
    for line in rep.splitlines():
        m = re.match(r"# Samples: .* of event '(\w+)", line)
        if m:
            event = m.group(1)
        m = re.match(r"# Event count \(approx\.\): (\d+)", line)
        if m:
            totals[event] = int(m.group(1))
        m = re.match(r"\s+([\d.]+)%\s+\[[.k]\]\s+(.+?)\s*$", line)
        if m and event:
            funcs.setdefault(m.group(2), {})[event] = float(m.group(1)) / 100
    return funcs, totals


def annotate(name, data, code, sym):
    """Disassembly of `sym` with the share of the function's cycles and
    instructions at each instruction, into {P}/{name}.annotate.txt; prints the
    hottest instructions."""
    out = subprocess.run(["perf", "script", "-F", "event,ip,sym,symoff", "-i", data], capture_output=True, text=True).stdout
    with open(f"{P}/{name}.script.txt", "w") as f:
        f.write(out)
    counts, totals = {}, {}
    for line in out.splitlines():
        ev = re.search(r"(cycles|instructions)", line)
        m = re.search(r"(\S+)\+0x([0-9a-f]+)", line)
        if ev and m and (m.group(1) == sym or m.group(1).startswith(sym + ".")):
            ev, off = ev.group(1), int(m.group(2), 16)
            counts[(ev, off)] = counts.get((ev, off), 0) + 1
            totals[ev] = totals.get(ev, 0) + 1
    od = shutil.which("llvm-objdump") or "/usr/lib/llvm-23/bin/llvm-objdump"
    dis = subprocess.run([od, "-d", "--no-show-raw-insn", code], capture_output=True, text=True).stdout
    lines, start = [], None
    for line in dis.splitlines():
        h = re.match(r"([0-9a-f]+) <(.+)>:", line)
        if h:
            if start is not None:
                break
            label = h.group(2)
            if label == sym or label.startswith(sym + ".") or label.endswith("::" + sym):
                start = int(h.group(1), 16)
            continue
        if start is not None:
            m = re.match(r"\s*([0-9a-f]+):\s*(.*)", line)
            if m:
                off = int(m.group(1), 16) - start
                c = counts.get(("cycles", off), 0) / max(totals.get("cycles", 1), 1) * 100
                i = counts.get(("instructions", off), 0) / max(totals.get("instructions", 1), 1) * 100
                lines.append((c, i, off, m.group(2).strip()))
    with open(f"{P}/{name}.annotate.txt", "w") as f:
        for c, i, off, ins in lines:
            f.write(f"{c:6.2f} {i:6.2f}  {off:5x}  {ins}\n")
    if not totals:
        print(f"\n{name}: no samples matched {sym}; perf script starts with:\n```\n" + "\n".join(out.splitlines()[:5]) + "\n```")
        return
    print(f"\n{name}: {sym}, {len(lines)} instructions; hottest by cycles (%, then % of instructions)\n```")
    for c, i, off, ins in sorted(lines, reverse=True)[:25]:
        print(f"{c:6.2f} {i:6.2f}  {off:5x}  {ins}")
    print("```")


def main():
    bench.build()
    os.makedirs(P, exist_ok=True)
    if TARGET == "zstd":
        build_native()
    if TARGET == "qjs-chan":
        bench.sh(f"{ROOT}/guests/quickjs/build.sh")
    # The guest that was profiled, to compile and look at elsewhere.
    for _, cmd, _ in variants():
        if cmd[0] == G:
            shutil.copy(next(a for a in cmd if a.endswith((".wasm", ".wat"))), P)
    events = usable_events()
    if "cycles:u" not in events:
        raise SystemExit(f"this runner's CPU cannot count cycles (usable events: {events})")
    cpu = subprocess.run("lscpu | grep -E '^(Model name|Vendor ID)'", shell=True, capture_output=True, text=True).stdout
    print(cpu, flush=True)
    vs = list(variants())
    for _, cmd, env in vs:  # fills the compile cache
        if cmd[0] == G:
            run(cmd, {**env, "GREENT_PERF_MAP": "false"})
    stats = {name: stat(cmd, {**env, "GREENT_PERF_MAP": "false"}, events) for name, cmd, env in vs}
    names = [n for n, _, _ in vs]
    print("| event | " + " | ".join(names) + " |")
    print("| --- | " + " | ".join("---" for _ in names) + " |")
    for e in events:
        k = e.split(":")[0]
        print(f"| {k} | " + " | ".join("n/a" if stats[n].get(k) is None else f"{stats[n][k] / 1e6:,.1f} M" for n in names) + " |")
    for name, cmd, env in vs:
        funcs, totals = record(name, cmd, env)
        annotate(name, f"{P}/{name}.data", env.get("GREENT_SAVE_CODE", cmd[0]), HOT)
        c, i = totals.get("cycles", 0), totals.get("instructions", 0)
        print(f"\n#### {name}: {c / 1e9:.2f} G cycles, {i / 1e9:.2f} G instructions (sampled)\n")
        print("| function | cycles | instructions | cycles % | CPI |")
        print("| --- | --- | --- | --- | --- |")
        rows = sorted(funcs.items(), key=lambda kv: -kv[1].get("cycles", 0))[:TOP]
        rows = [r for r in rows if r[1].get("cycles", 0) >= 0.002]
        for f, v in rows:
            fc, fi = v.get("cycles", 0) * c, v.get("instructions", 0) * i
            cpi = f"{fc / fi:.2f}" if fi else "-"
            print(f"| `{f[:60]}` | {fc / 1e9:.3f} G | {fi / 1e9:.3f} G | {v.get('cycles', 0) * 100:.1f} | {cpi} |")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
