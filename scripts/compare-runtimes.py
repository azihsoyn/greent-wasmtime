#!/usr/bin/env python3
"""Run the same wasi-threads guests on mnwasm, other runtimes, and natively.

Times are the guests' own measurements (render= / elapsed printed by the
guest), so module compilation and runtime start-up are excluded. Runtimes are
run round-robin so they share the same background load.

usage: scripts/compare-runtimes.py [--repeat N] [--workers 6] [--wasmtime PATH]
"""
import argparse
import os
import re
import statistics
import subprocess

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MNWASM = os.path.join(ROOT, "target/release/mnwasm")
STRESS = os.path.join(ROOT, "guests/stress/target/wasm32-wasip1-threads/release/stress.wasm")
STRESS_NATIVE = os.path.join(ROOT, "guests/stress/target/release/stress")
MANDEL = os.path.join(ROOT, "guests/mandelbrot/target/wasm32-wasip1-threads/release/mandelbrot.wasm")
MANDEL_NATIVE = os.path.join(ROOT, "guests/mandelbrot/target/release/mandelbrot")
TIMEOUT_S = 120

WORKLOADS = [
    # name, wasm, native, args, regex for the guest's own time
    ("mandelbrot (8 threads)", MANDEL, MANDEL_NATIVE, ["1600", "1200", "2000", "8"], r"render=([\d.]+)(ms|µs|s)\b"),
    ("pingpong 100 pairs x 1000", STRESS, STRESS_NATIVE, ["pingpong", "100", "1000"], r"^pingpong .* ([\d.]+)(ms|µs|s)$"),
    ("spawn 2000 threads", STRESS, STRESS_NATIVE, ["spawn", "2000"], r"^spawn .* ([\d.]+)(ms|µs|s)$"),
    ("spawn 10000 threads", STRESS, STRESS_NATIVE, ["spawn", "10000"], r"^spawn .* ([\d.]+)(ms|µs|s)$"),
    ("timeouts 50 pairs x 200", STRESS, STRESS_NATIVE, ["timeouts", "50", "200"], r"^timeouts .* ([\d.]+)(ms|µs|s)$"),
]
UNIT = {"ms": 1.0, "µs": 1e-3, "s": 1e3}


def run(cmd, pattern):
    try:
        p = subprocess.run(cmd, capture_output=True, timeout=TIMEOUT_S)
    except subprocess.TimeoutExpired:
        return None, "timeout"
    out = (p.stdout.decode(errors="replace") if b"P5" not in p.stdout[:2] else "") + p.stderr.decode(errors="replace")
    m = re.search(pattern, out, re.MULTILINE)
    if p.returncode != 0 or not m:
        last = [l for l in out.strip().splitlines() if l.strip()][-1:] or [f"exit {p.returncode}"]
        return None, last[0][:100]
    return float(m.group(1)) * UNIT[m.group(2)], None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repeat", type=int, default=5)
    ap.add_argument("--workers", type=int, default=6)
    ap.add_argument("--wasmtime", help="wasmtime CLI with wasi-threads (<= 46)")
    a = ap.parse_args()

    for name, wasm, native, args, pattern in WORKLOADS:
        runtimes = [("native", [native, *args])]
        if a.wasmtime:
            runtimes.append(("wasmtime 1:1", [a.wasmtime, "run", "-W", "threads=y,shared-memory=y", "-S", "threads=y", wasm, *args]))
        runtimes.append((f"mnwasm {a.workers}w", [MNWASM, "--workers", str(a.workers), wasm, *args]))
        results = {r: [] for r, _ in runtimes}
        errors = {}
        for _ in range(a.repeat):
            for label, cmd in runtimes:
                t, err = run(cmd, pattern)
                if t is None:
                    errors[label] = err
                else:
                    results[label].append(t)
        print(f"== {name}")
        for label, _ in runtimes:
            v = results[label]
            if v:
                print(f"   {label:<14} median {statistics.median(v):9.1f} ms  (n={len(v)})")
            else:
                print(f"   {label:<14} failed: {errors.get(label)}")


if __name__ == "__main__":
    main()
