#!/usr/bin/env python3
"""Compares greent binaries that differ only in their global allocator.

Runs each workload on each binary in turn (interleaved, so drift hits all
alike) and prints the medians of the guest-reported elapsed time and of the
process's peak resident memory as markdown tables.

usage: scripts/bench-alloc.py --repeat N --workers W name=path/to/greent ...
"""
import argparse
import os
import re
import statistics
import subprocess
import sys

STRESS = "guests/stress/target/wasm32-wasip1-threads/release/stress.wasm"
WORKLOADS = [
    ("spawn 10000", ["spawn", "10000"]),
    ("spawnloop 1000 x 20", ["spawnloop", "1000", "20"]),
    ("pingpong 100 x 1000", ["pingpong", "100", "1000"]),
]


def run(binary, workers, args):
    """Returns (elapsed ms, peak RSS MiB) of one run."""
    proc = subprocess.Popen(
        [binary, "--workers", str(workers), "--stats", STRESS, *args],
        stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True,
    )
    out = proc.stderr.read()
    _, status, usage = os.wait4(proc.pid, 0)
    proc.returncode = os.waitstatus_to_exitcode(status)
    if proc.returncode != 0:
        raise SystemExit(f"{binary} {args} exited {proc.returncode}:\n{out}")
    m = re.search(r"elapsed=([0-9.]+)(ms|s)\b", out)
    if not m:
        raise SystemExit(f"no elapsed in output of {binary} {args}:\n{out}")
    v = float(m.group(1))
    # ru_maxrss is in KiB on Linux, bytes on macOS.
    rss = usage.ru_maxrss / (1024 * 1024 if sys.platform == "darwin" else 1024)
    return (v * 1000 if m.group(2) == "s" else v), rss


def table(title, unit, names, results, index):
    print(f"| {title} | " + " | ".join(names) + " |")
    print("| --- |" + " --- |" * len(names))
    for wname, _ in WORKLOADS:
        base = statistics.median(r[index] for r in results[(wname, names[0])])
        cells = []
        for n in names:
            m = statistics.median(r[index] for r in results[(wname, n)])
            cells.append(f"{m:.1f} {unit}" + ("" if n == names[0] else f" ({(m / base - 1) * 100:+.0f}%)"))
        print(f"| {wname} | " + " | ".join(cells) + " |")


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
                results[(wname, name)].append(run(path, a.workers, args))
    names = [n for n, _ in bins]
    table(f"time ({a.workers} workers, median of {a.repeat})", "ms", names, results, 0)
    print()
    table(f"peak RSS ({a.workers} workers, median of {a.repeat})", "MiB", names, results, 1)


if __name__ == "__main__":
    main()
