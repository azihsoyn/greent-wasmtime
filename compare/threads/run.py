#!/usr/bin/env python3
"""Runs compare/threads on Node.js, Deno, Bun, greent (QuickJS) and Go, and
prints a Markdown table of the medians.

    python3 compare/threads/run.py [--runs 3] [--workers 6]

greent and Go get --workers threads (greent --workers, GOMAXPROCS); Node.js,
Deno and Bun start an OS thread per Worker. Every mode runs on every runtime in
turn, --runs times. Memory is the peak RSS of `hold K` minus that of `hold 0`,
divided by K.
"""
import argparse
import os
import pathlib
import re
import statistics
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
WORKERS_K = 100      # Workers held at once
TASKS_K = 10000      # goroutines / greent tasks held at once

MODES = [
    # (row, args, unit)
    ("start a Worker (spawn)", ["spawn", "50"], "us"),
    ("postMessage round trip", ["pingpong", "100000"], "us"),
    ("Atomics.wait/notify round trip", ["atomics", "100000"], "us"),
    ("fib(30) x4 on one thread", ["fib1", "30", "4"], "ms"),
    ("fib(30) x4 on each of 6 Workers", ["fib", "6", "30", "4"], "ms"),
]
TASK_MODES = [
    ("start a task / goroutine", ["spawn", "10000"], "us"),
    ("channel round trip", ["pingpong", "200000"], "us"),
    ("fib(30) x4 on each of 6 tasks", ["fib", "6", "30", "4"], "ms"),
]


def runtimes(workers, go_bin):
    greent = [str(ROOT / "target/release/greent"), "--workers", str(workers), "--dir", ".",
              str(ROOT / "guests/quickjs/out/qjs.wasm")]
    return {
        "node": ["node", "main.ts"],
        "deno": ["deno", "run", "-A", "main.ts"],
        "bun": ["bun", "main.ts"],
        "greent": greent + ["main.ts"],
    }, {
        "greent": greent + ["tasks.ts"],
        "go": [go_bin],
    }


def run(cmd, args, workers):
    env = {**os.environ, "GOMAXPROCS": str(workers)}
    p = subprocess.run(["/usr/bin/time", "-l"] + cmd + args, cwd=HERE, env=env,
                       capture_output=True, text=True, timeout=600)
    if p.returncode != 0:
        sys.exit(f"{' '.join(cmd + args)} failed:\n{p.stdout}{p.stderr}")
    number = float(re.search(r" ([\d.]+) (?:us|ms)", p.stdout.strip().splitlines()[-1]).group(1))
    rss = int(re.search(r"(\d+)\s+maximum resident set size", p.stderr).group(1))
    return number, rss


def table(title, rows, cmds, runs, workers, hold_k):
    names = list(cmds)
    print(f"\n### {title}\n")
    print("| | " + " | ".join(names) + " |")
    print("| --- |" + " ---: |" * len(names))
    for row, args, unit in rows:
        got = {n: [] for n in names}
        for _ in range(runs):
            for n in names:
                got[n].append(run(cmds[n], args, workers)[0])
        print(f"| {row} | " + " | ".join(f"{statistics.median(got[n]):g} {unit}" for n in names) + " |")
    per = {}
    for n in names:
        base = statistics.median(run(cmds[n], ["hold", "0"], workers)[1] for _ in range(runs))
        held = statistics.median(run(cmds[n], ["hold", str(hold_k)], workers)[1] for _ in range(runs))
        per[n] = (held - base) / hold_k / 1024
    print(f"| memory each ({hold_k} at once) | " + " | ".join(f"{per[n]:.1f} KB" for n in names) + " |")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--runs", type=int, default=3)
    ap.add_argument("--workers", type=int, default=6)
    a = ap.parse_args()
    go_bin = str(HERE / "go" / "threads-go")
    subprocess.run(["go", "build", "-o", go_bin, "."], cwd=HERE / "go", check=True)
    workers, tasks = runtimes(a.workers, go_bin)
    table("Workers: the same TypeScript", MODES, workers, a.runs, a.workers, WORKERS_K)
    table("Tasks and channels: greent's go() against goroutines", TASK_MODES, tasks, a.runs, a.workers, TASKS_K)


main()
