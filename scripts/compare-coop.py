#!/usr/bin/env python3
"""Same C pthread benchmark (guests/cbench) on: native, wasmtime 46 (wasi-threads,
1:1), greent (wasi-threads, M:N), and wasmtime main with component-model
cooperative threads (WASIp3, wasi-libc experimental-coop-threads). Guest-reported
times, round-robin, median of N.

usage: scripts/compare-coop.py --wasmtime46 PATH --wasmtime-main PATH [--repeat N]
"""
import argparse, os, re, statistics, subprocess

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "guests/cbench/out")
GREENT = os.path.join(ROOT, "target/release/greent")
WORKLOADS = [
    ["pingpong", "100", "1000"],
    ["spawn", "2000"],
    ["spawn", "10000"],
    ["mandel", "1600", "1200", "2000", "8"],
]
COOP_FLAGS = ["-W", "component-model-async=y,component-model-async-stackful=y,"
              "component-model-more-async-builtins=y,component-model-threading=y",
              "-S", "p3=y,max-fibers=100000"]


def run(cmd):
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=180)
    except subprocess.TimeoutExpired:
        return None, "timeout"
    m = re.search(r"elapsed=([\d.]+)ms", p.stdout)
    if p.returncode or not m:
        lines = [l for l in (p.stdout + p.stderr).splitlines() if l.strip()]
        return None, (lines[-1] if lines else f"exit {p.returncode}")[:90]
    return float(m.group(1)), None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--wasmtime46", required=True)
    ap.add_argument("--wasmtime-main", required=True)
    ap.add_argument("--repeat", type=int, default=5)
    a = ap.parse_args()
    wasip1 = os.path.join(OUT, "bench-wasip1-threads.wasm")
    for wl in WORKLOADS:
        cfgs = [
            ("native", [os.path.join(OUT, "bench-native"), *wl]),
            ("wasmtime46 1:1", [a.wasmtime46, "run", "-W", "threads=y,shared-memory=y", "-S", "threads=y", wasip1, *wl]),
            ("greent 1 worker", [GREENT, "--workers", "1", wasip1, *wl]),
            ("greent 8 workers", [GREENT, "--workers", "8", wasip1, *wl]),
            ("wasmtime coop", [a.wasmtime_main, "run", *COOP_FLAGS, os.path.join(OUT, "bench-coop.wasm"), *wl]),
        ]
        res, err = {c: [] for c, _ in cfgs}, {}
        for _ in range(a.repeat):
            for c, cmd in cfgs:
                t, e = run(cmd)
                (res[c].append(t) if t is not None else err.__setitem__(c, e))
        print("== " + " ".join(wl))
        for c, _ in cfgs:
            v = res[c]
            print(f"   {c:<17} " + (f"median {statistics.median(v):9.2f} ms" if v else f"failed: {err.get(c)}"))


if __name__ == "__main__":
    main()
