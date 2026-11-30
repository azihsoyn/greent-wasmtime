#!/usr/bin/env python3
"""Run mnwasm several times per (env, workers) and print medians.

usage: scripts/bench.py [--bin PATH ...] [--repeat N] [--workers 1,2,8] [--env 'A=1 B=2' ...] -- <guest.wasm> [guest args]
"""
import argparse
import os
import re
import statistics
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.path.join(ROOT, "target", "release", "mnwasm")
TIMEOUT_S = 120

STAT_RE = re.compile(r"(\w+)=(\d+)")
TIME_RE = re.compile(r"^\s*(\d+)\s+(voluntary context switches|involuntary context switches|maximum resident set size)")
CPU_RE = re.compile(r"([\d.]+) real\s+([\d.]+) user\s+([\d.]+) sys")
ELAPSED_RE = re.compile(r"elapsed=([\d.]+)(ms|µs|s)\b")
UNIT = {"ms": 1.0, "µs": 1e-3, "s": 1e3}


def run_once(binary, env_extra, workers, guest):
    env = dict(os.environ, **env_extra)
    cmd = ["/usr/bin/time", "-l", binary, "--workers", str(workers), "--stats", *guest]
    p = subprocess.run(cmd, env=env, capture_output=True, text=True, timeout=TIMEOUT_S)
    if p.returncode != 0:
        sys.exit(f"failed ({p.returncode}): {' '.join(cmd)}\n{p.stdout}\n{p.stderr}")
    r = {}
    for line in p.stderr.splitlines():
        if line.startswith("mnwasm:") and "elapsed=" in line:
            m = ELAPSED_RE.search(line)
            r["ms"] = float(m.group(1)) * UNIT[m.group(2)]
            for k, v in STAT_RE.findall(line):
                if k in ("preemptions", "parks"):
                    r[k] = int(v)
        elif (m := TIME_RE.match(line)):
            key = {"voluntary context switches": "vcsw", "involuntary context switches": "ivcsw",
                   "maximum resident set size": "rss_mb"}[m.group(2)]
            r[key] = int(m.group(1)) / (1 << 20) if key == "rss_mb" else int(m.group(1))
        elif (m := CPU_RE.search(line)):
            r["user_ms"] = float(m.group(2)) * 1e3
            r["sys_ms"] = float(m.group(3)) * 1e3
    return r


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", action="append", default=[])
    ap.add_argument("--repeat", type=int, default=5)
    ap.add_argument("--workers", default="1,2,4,8")
    ap.add_argument("--env", action="append", default=[""])
    ap.add_argument("guest", nargs="+")
    a = ap.parse_args()
    cols = ["ms", "preemptions", "parks", "vcsw", "ivcsw", "user_ms", "sys_ms", "rss_mb"]
    print(f"{'bin / env':<44} {'w':>2} " + " ".join(f"{c:>11}" for c in cols))
    configs = [
        (binary, env_s)
        for binary in (a.bin or [BIN])
        for env_s in (a.env if len(a.env) == 1 else a.env[1:])
    ]
    for w in map(int, a.workers.split(",")):
        # Round-robin over configs so they all see the same background load;
        # running one config's repeats back to back measured load drift instead.
        runs = {c: [] for c in configs}
        for _ in range(a.repeat):
            for binary, env_s in configs:
                env_extra = dict(kv.split("=", 1) for kv in env_s.split())
                runs[(binary, env_s)].append(run_once(binary, env_extra, w, a.guest))
        for binary, env_s in configs:
            label = f"{os.path.basename(binary)} {env_s}".strip()
            med = {c: statistics.median(r[c] for r in runs[(binary, env_s)]) for c in cols}
            print(f"{label:<44} {w:>2} " + " ".join(f"{med[c]:>11.1f}" for c in cols))


if __name__ == "__main__":
    main()
