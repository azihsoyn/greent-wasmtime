#!/usr/bin/env python3
"""Where zstd -T1 spends its cycles, natively and on greent (Cranelift / LLVM),
for CI runners. Prints, per variant, counts of a few hardware events
(`perf stat`), then per function the share of cycles and instructions and the
cycles per instruction (`perf record`; greent's functions are named through
its perf map). Leaves the profiles, perf maps and compiled code in
bench/profile/ for a closer look.
usage: WASI_SDK=... scripts/profile-ci.py [TOP]   (greent built with --features llvm,perf-map)"""
import glob, importlib.util, os, re, shutil, subprocess, sys

spec = importlib.util.spec_from_file_location("bench_ci", os.path.join(os.path.dirname(os.path.abspath(__file__)), "bench-ci.py"))
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)
B, G, ROOT = bench.B, bench.G, bench.ROOT
P = os.path.join(B, "profile")
TOP = int(sys.argv[1]) if len(sys.argv) > 1 else 25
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
    args = ["-q", "-f", "-12", "-c", "-T1"]
    for name in NATIVE:
        yield name, [f"{P}/zstd-{name}", *args, f"{B}/zstd-in"], {}
    for v in ("cranelift", "llvm", "llvm-prefetch"):
        wasm = "zstd-prefetch.wasm" if v == "llvm-prefetch" else "zstd.wasm"
        yield v, [G, "--dir", f"{B}::/b", f"{ROOT}/guests/zstd/out/{wasm}", *args, "/b/zstd-in"], {
            "GREENT_LLVM": str(v != "cranelift").lower(), "GREENT_PERF_MAP": "true",
            "GREENT_SAVE_CODE": f"{P}/{v}.cwasm"}


def run(cmd, env, **kw):
    return subprocess.run(cmd, cwd=B, env={**os.environ, **env}, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
                          text=True, check=True, timeout=1200, **kw).stderr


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


def main():
    bench.build()
    os.makedirs(P, exist_ok=True)
    build_native()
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
