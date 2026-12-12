#!/usr/bin/env python3
"""Compares Sightglass callgrind runs of greent's Cranelift switches
(.github/workflows/bench-sightglass.yml): for each architecture, how many more
(+) or fewer (-) instructions each benchmark executes with a change turned off
than with everything on, and the geomean over the suite.
usage: scripts/sightglass-summary.py DIR   (DIR/result-<os>-<variant>/<variant>.json)"""
import collections, json, math, os, statistics, sys

root = sys.argv[1]
# counts[os][variant][benchmark] = instructions
counts = collections.defaultdict(lambda: collections.defaultdict(dict))
for d in sorted(os.listdir(root)):
    if not d.startswith("result-"):
        continue
    for f in os.listdir(os.path.join(root, d)):
        variant = f.removesuffix(".json")
        osname = d.removeprefix("result-").removesuffix("-" + variant)
        per = collections.defaultdict(list)
        for m in json.load(open(os.path.join(root, d, f))):
            if m["phase"].lower() == "execution" and "instructions" in m["event"]:
                per[os.path.basename(os.path.dirname(m["wasm"])) + "/" + os.path.basename(m["wasm"])].append(m["count"])
        counts[osname][variant] = {b: statistics.median(c) for b, c in per.items()}


def pct(r):
    return f"{(r - 1) * 100:+.2f}%"


for osname, variants in sorted(counts.items()):
    base = variants.get("default")
    if not base:
        print(f"## {osname}: no default run\n")
        continue
    others = [v for v in variants if v != "default"]
    others.sort(key=lambda v: (v != "all-off", v))
    print(f"## {osname}\n")
    print("Instructions with the change off, against everything on (+ = the change saves instructions).\n")
    print("| benchmark | " + " | ".join(others) + " |")
    print("| --- | " + " | ".join("---:" for _ in others) + " |")
    geo = {v: [] for v in others}
    for b in sorted(base):
        cells = []
        for v in others:
            c = variants[v].get(b)
            if c is None:
                cells.append("—")
                continue
            r = c / base[b]
            geo[v].append(math.log(r))
            cells.append(pct(r) if abs(r - 1) >= 0.0005 else "0")
        print(f"| {b} | " + " | ".join(cells) + " |")
    print("| **geomean** | " + " | ".join(
        f"**{pct(math.exp(sum(g) / len(g)))}**" if g else "—" for g in geo.values()) + " |")
    print()
