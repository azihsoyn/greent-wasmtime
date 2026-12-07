#!/usr/bin/env python3
"""Compares greent binaries that differ only in their global allocator.

Runs each workload on each binary in turn (interleaved, so drift hits all
alike) and prints the medians of the guest-reported elapsed time as a
markdown table.

usage: scripts/bench-alloc.py --repeat N --workers W name=path/to/greent ...
"""
import argparse
import re
import statistics
import subprocess

STRESS = "guests/stress/target/wasm32-wasip1-threads/release/stress.wasm"
WORKLOADS = [
    ("spawn 10000", ["spawn", "10000"]),
    ("spawnloop 1000 x 20", ["spawnloop", "1000", "20"]),
    ("pingpong 100 x 1000", ["pingpong", "100", "1000"]),
]


def elapsed_ms(binary, workers, args):
    out = subprocess.run(
        [binary, "--workers", str(workers), "--stats", STRESS, *args],
        capture_output=True, text=True, check=True,
    ).stderr
    m = re.search(r"elapsed=([0-9.]+)(ms|s)\b", out)
    if not m:
        raise SystemExit(f"no elapsed in output of {binary} {args}:\n{out}")
    v = float(m.group(1))
    return v * 1000 if m.group(2) == "s" else v


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--repeat", type=int, default=7)
    p.add_argument("--workers", type=int, required=True)
    p.add_argument("binaries", nargs="+", help="name=path")
    a = p.parse_args()
    bins = [b.split("=", 1) for b in a.binaries]
    results = {(w, n): [] for w, _ in WORKLOADS for n, _ in bins}
    for _ in range(a.repeat):
        for wname, args in WORKLOADS:
            for name, path in bins:
                results[(wname, name)].append(elapsed_ms(path, a.workers, args))
    names = [n for n, _ in bins]
    print(f"| workload ({a.workers} workers, median of {a.repeat}) | " + " | ".join(names) + " |")
    print("| --- |" + " --- |" * len(names))
    for wname, _ in WORKLOADS:
        base = statistics.median(results[(wname, names[0])])
        cells = []
        for n in names:
            m = statistics.median(results[(wname, n)])
            cells.append(f"{m:.1f} ms" + ("" if n == names[0] else f" ({(m / base - 1) * 100:+.0f}%)"))
        print(f"| {wname} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main()
