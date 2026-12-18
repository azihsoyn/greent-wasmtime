#!/usr/bin/env python3
"""Runs test262 through greent-tsc and greent, and says how much passes and
why the rest does not.

    git clone --depth 1 https://github.com/tc39/test262.git target/test262
    cargo build --release -p greent-tsc --bin greent-tsc
    cargo build --release --bin greent
    python3 scripts/tsc-test262.py built-ins/Math language/expressions

Each directory is under test262's test/. A test is compiled with a small
harness written in what greent-tsc compiles: `assert(...)`,
`assert.sameValue(...)` and `assert.notSameValue(...)` become calls of
functions appended after the test (so line numbers stay), and
`Test262Error` is a class. A test passes when it compiles and runs to the
end; a negative test passes when it fails where it says it should.

The reasons for failing are grouped: a compile error's message with
numbers taken out (names stay, as they say what is missing), or how the run
failed.
"""

import argparse
import collections
import concurrent.futures
import os
import re
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

HARNESS = """
class Test262Error extends Error {
  constructor(message: string) {
    super(message);
  }
}
function assert__(mustBeTrue: boolean, message: string = ""): void {
  if (!mustBeTrue) throw new Test262Error("assert: " + message);
}
function assert__sameValue<T>(actual: T, expected: T, message: string = ""): void {
  if (actual === expected) return;
  if (actual !== actual && expected !== expected) return;
  throw new Test262Error("sameValue: " + message);
}
function assert__notSameValue<T>(actual: T, unexpected: T, message: string = ""): void {
  if (actual === unexpected) throw new Test262Error("notSameValue: " + message);
}
"""

# The harness files the harness above stands in for.
PROVIDED = {"assert.js", "sta.js", "doneprintHandle.js"}
SKIP_FLAGS = {"async", "module", "CanBlockIsTrue"}


def frontmatter(src):
    m = re.search(r"/\*---(.*?)---\*/", src, re.S)
    meta = {"flags": [], "includes": [], "features": [], "negative": None}
    if not m:
        return meta
    text = m.group(1)
    for key in ("flags", "includes", "features"):
        inline = re.search(rf"^{key}:\s*\[(.*?)\]", text, re.M)
        if inline:
            meta[key] = [x.strip() for x in inline.group(1).split(",") if x.strip()]
            continue
        block = re.search(rf"^{key}:\s*\n((?:\s+-.*\n?)+)", text, re.M)
        if block:
            meta[key] = re.findall(r"-\s*(\S+)", block.group(1))
    neg = re.search(r"^negative:\s*\n\s+phase:\s*(\w+)\s*\n\s+type:\s*(\w+)", text, re.M)
    if neg:
        meta["negative"] = (neg.group(1), neg.group(2))
    return meta


def rewrite(src):
    src = re.sub(r"\bassert\.(sameValue|notSameValue)\(", r"assert__\1(", src)
    return re.sub(r"(?<![\w.$])assert\(", "assert__(", src)


def reason_of_compile(err):
    msg = err.strip().splitlines()[0] if err.strip() else "no message"
    msg = re.sub(r"^.*?:\d+:\d+: ", "", msg)
    return "compile: " + re.sub(r"\d+", "N", msg)


def reason_of_run(out, err):
    text = err + out
    if "thrown Wasm exception" in text:
        return "run: an exception nothing caught (most often a failed assertion)"
    for line in text.splitlines():
        line = line.strip()
        if line and not line.startswith(("greent:", "0:", "1:", "2:", "Caused by")):
            return "run: " + re.sub(r"\d+", "N", line)[:100]
    return "run: failed without a message"


def run_one(path, compiler, runtime, work):
    src = open(path, encoding="utf-8").read()
    meta = frontmatter(src)
    if SKIP_FLAGS & set(meta["flags"]):
        return path, "skip", "flags: " + ",".join(sorted(SKIP_FLAGS & set(meta["flags"])))
    missing = [i for i in meta["includes"] if i not in PROVIDED]
    if missing:
        return path, "fail", "harness file not provided: " + missing[0]
    raw = "raw" in meta["flags"]
    body = src if raw else rewrite(src) + HARNESS
    name = re.sub(r"[^\w]", "_", os.path.relpath(path, ROOT))
    ts = os.path.join(work, name + ".ts")
    wasm = os.path.join(work, name + ".wasm")
    with open(ts, "w", encoding="utf-8") as f:
        f.write(body)
    neg = meta["negative"]
    try:
        c = subprocess.run([compiler, ts, "-o", wasm], capture_output=True, text=True, timeout=30)
    except subprocess.TimeoutExpired:
        return path, "fail", "compile: timed out"
    if c.returncode != 0:
        if neg and neg[0] in ("parse", "early", "resolution"):
            return path, "pass", None
        return path, "fail", reason_of_compile(c.stderr)
    if neg and neg[0] in ("parse", "early", "resolution"):
        return path, "fail", f"compiled a test that must not ({neg[1]})"
    try:
        r = subprocess.run([runtime, wasm], capture_output=True, text=True, timeout=30)
    except subprocess.TimeoutExpired:
        return path, "fail", "run: timed out"
    finally:
        for p in (ts, wasm):
            if os.path.exists(p):
                os.remove(p)
    if neg:
        return (path, "pass", None) if r.returncode != 0 else (path, "fail", f"ran a test that must throw ({neg[1]})")
    if r.returncode == 0:
        return path, "pass", None
    return path, "fail", reason_of_run(r.stdout, r.stderr)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("dirs", nargs="+", help="directories under test262's test/")
    ap.add_argument("--test262", default=os.path.join(ROOT, "target", "test262"))
    ap.add_argument("--compiler", default=os.path.join(ROOT, "target", "release", "greent-tsc"))
    ap.add_argument("--runtime", default=os.path.join(ROOT, "target", "release", "greent"))
    ap.add_argument("-j", "--jobs", type=int, default=4)
    ap.add_argument("--top", type=int, default=25, help="how many reasons to list")
    ap.add_argument("--passed", help="write the passing tests' paths to this file")
    args = ap.parse_args()

    files = []
    for d in args.dirs:
        base = os.path.join(args.test262, "test", d)
        for dirpath, _, names in os.walk(base):
            files += [os.path.join(dirpath, n) for n in names if n.endswith(".js") and "_FIXTURE" not in n]
    files.sort()
    if not files:
        sys.exit("no tests found; is test262 cloned at " + args.test262 + "?")

    results = []
    with tempfile.TemporaryDirectory() as work, concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        for r in pool.map(lambda p: run_one(p, args.compiler, args.runtime, work), files):
            results.append(r)

    def area(path):
        rel = os.path.relpath(path, os.path.join(args.test262, "test"))
        return "/".join(rel.split("/")[:2])

    by_area = collections.defaultdict(collections.Counter)
    reasons = collections.Counter()
    example = {}
    for path, status, reason in results:
        by_area[area(path)][status] += 1
        if status == "fail":
            reasons[reason] += 1
            example.setdefault(reason, os.path.relpath(path, args.test262))

    total = collections.Counter(s for _, s, _ in results)
    ran = total["pass"] + total["fail"]
    print(f"{'area':40} {'pass':>6} {'of':>6} {'%':>6} {'skipped':>8}")
    for a in sorted(by_area):
        c = by_area[a]
        n = c["pass"] + c["fail"]
        print(f"{a:40} {c['pass']:6} {n:6} {100 * c['pass'] / max(n, 1):6.1f} {c['skip']:8}")
    print(f"{'total':40} {total['pass']:6} {ran:6} {100 * total['pass'] / max(ran, 1):6.1f} {total['skip']:8}")
    print()
    print("why tests fail, most first:")
    for reason, n in reasons.most_common(args.top):
        print(f"{n:6}  {reason}\n        e.g. {example[reason]}")
    if args.passed:
        with open(args.passed, "w") as f:
            f.writelines(os.path.relpath(p, args.test262) + "\n" for p, s, _ in results if s == "pass")


if __name__ == "__main__":
    main()
