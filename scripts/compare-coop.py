#!/usr/bin/env python3
"""Same C pthread benchmark (guests/cbench) on: native, wasmtime 46 (wasi-threads,
1:1), greent (wasi-threads, M:N; also without fiber handoff), and wasmtime main with component-model
cooperative threads (WASIp3, wasi-libc experimental-coop-threads). Guest-reported
times, round-robin, median of N.

usage: scripts/compare-coop.py --wasmtime46 PATH --wasmtime-main PATH [--repeat N]
                               [--workers N] [--markdown]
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
    ["mandel", "800", "600", "2000", "1"],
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
    ap.add_argument("--workers", type=int, default=8, help="workers for the M:N greent run")
    ap.add_argument("--markdown", action="store_true", help="print one Markdown table")
    a = ap.parse_args()
    wasip1 = os.path.join(OUT, "bench-wasip1-threads.wasm")
    table = []
    for wl in WORKLOADS:
        cfgs = [
            ("native", [os.path.join(OUT, "bench-native"), *wl]),
            ("wasmtime46 1:1", [a.wasmtime46, "run", "-W", "threads=y,shared-memory=y", "-S", "threads=y", wasip1, *wl]),
            ("greent 1 worker", [GREENT, "--workers", "1", wasip1, *wl]),
            (f"greent {a.workers} workers", [GREENT, "--workers", str(a.workers), wasip1, *wl]),
            # The same without direct fiber handoff, to see what handoff is worth.
            (f"greent {a.workers} workers, no handoff",
             ["env", "GREENT_HANDOFF=false", GREENT, "--workers", str(a.workers), wasip1, *wl]),
            # The same with one register reserved, to see what a reserved
            # thread-context register costs.
            (f"greent {a.workers} workers, pinned reg",
             ["env", "GREENT_PINNED_REG=true", GREENT, "--workers", str(a.workers), wasip1, *wl]),
            ("wasmtime coop", [a.wasmtime_main, "run", *COOP_FLAGS, os.path.join(OUT, "bench-coop.wasm"), *wl]),
        ]
        res, err = {c: [] for c, _ in cfgs}, {}
        for _ in range(a.repeat):
            for c, cmd in cfgs:
                t, e = run(cmd)
                (res[c].append(t) if t is not None else err.__setitem__(c, e))
        cells = [f"{statistics.median(res[c]):.1f}" if res[c] else f"failed: {err.get(c)}" for c, _ in cfgs]
        table.append((" ".join(wl), [c for c, _ in cfgs], cells))
        if not a.markdown:
            print("== " + " ".join(wl))
            for (c, _), cell in zip(cfgs, cells):
                print(f"   {c:<17} " + (f"median {cell:>9} ms" if res[c] else cell))
    if a.markdown:
        print(f"Median of {a.repeat} runs, ms (guest-reported)\n")
        print("| workload | " + " | ".join(table[0][1]) + " |")
        print("| --- |" + " ---: |" * len(table[0][1]))
        for wl, _, cells in table:
            print(f"| {wl} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main()
