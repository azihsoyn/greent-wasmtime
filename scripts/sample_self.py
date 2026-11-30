#!/usr/bin/env python3
"""Self-sample totals per function from a macOS `sample` report, tokio workers only.

usage: scripts/sample_self.py <sample.txt> [top]
"""
import re
import sys
from collections import Counter

# "    596 Thread_123: tokio-rt-worker" starts a thread; call-graph lines look like
# "    + ! : | 120 symbol  (in image)  + 0x12  [0x...]"
THREAD_RE = re.compile(r"^\s+\d+ Thread_\d+(.*)$")
WORKER_NAMES = ("tokio-rt-worker", "mnwasm-worker")
NODE_RE = re.compile(r"^(\s+[+!:| ]*)(\d+) (.+?)(?:\s+\(in ([^)]+)\))?(?:\s+\+ \S+)?(?:\s+\[[^\]]*\])?\s*$")


def main():
    path = sys.argv[1]
    top = int(sys.argv[2]) if len(sys.argv) > 2 else 25
    selfs = Counter()
    total = 0
    in_worker = False
    stack = []  # (depth, count, name)

    def flush(depth):
        while stack and stack[-1][0] >= depth:
            d, count, name, child_sum = stack.pop()
            selfs[name] += count - child_sum

    for line in open(path, errors="replace"):
        if line.startswith("Total number in stack") or line.startswith("Sort by top of stack"):
            break
        if (m := THREAD_RE.match(line)):
            flush(0)
            in_worker = any(n in m.group(1) for n in WORKER_NAMES)
            continue
        if not in_worker or not (m := NODE_RE.match(line)):
            continue
        depth = len(m.group(1))
        count = int(m.group(2))
        name = m.group(3).strip()
        image = m.group(4) or "?"
        flush(depth)
        if stack:
            p = stack[-1]
            stack[-1] = (p[0], p[1], p[2], p[3] + count)
        else:
            total += count
        stack.append((depth, count, f"{name}  [{image}]", 0))
    flush(0)
    print(f"total worker samples: {total}")
    for name, n in selfs.most_common(top):
        print(f"{n:>7} {n / total * 100:5.1f}%  {name[:150]}")


if __name__ == "__main__":
    main()


def callers(path, target, levels=4, top=12):
    """Count the caller chains (nearest first) that lead to `target` in worker threads."""
    chains = Counter()
    in_worker = False
    stack = []  # (depth, name)
    for line in open(path, errors="replace"):
        if line.startswith("Total number in stack"):
            break
        if (m := THREAD_RE.match(line)):
            in_worker = any(n in m.group(1) for n in WORKER_NAMES)
            stack = []
            continue
        if not in_worker or not (m := NODE_RE.match(line)):
            continue
        depth = len(m.group(1))
        while stack and stack[-1][0] >= depth:
            stack.pop()
        name = m.group(3).strip()
        if target in name:
            chain = " <- ".join(short(n) for _, n in reversed(stack[-levels:]))
            chains[chain] += int(m.group(2))
        stack.append((depth, name))
    for chain, n in chains.most_common(top):
        print(f"{n:>7}  {chain}")


def short(sym):
    """Readable tail of a Rust v0 mangled symbol: the last few path identifiers."""
    if not sym.startswith("_R"):
        return sym[:40]
    idents = re.findall(r"\d+([A-Za-z_][A-Za-z0-9_]*)", sym)
    idents = [i for i in idents if not re.fullmatch(r"[A-Za-z]?[0-9A-Za-z]{0,2}_?", i)]
    return "::".join(idents[-3:])[:70]


GROUPS = [
    ("fiber switch", ("wasmtime_internal_fiber",)),
    ("wasmtime async/call plumbing", ("wasmtime",)),
    ("tokio scheduler", ("tokio",)),
    ("mnwasm (parker, host fns)", ("mnwasm",)),
    ("malloc/free", ("malloc", "_xzm_", "free")),
    ("kernel (kevent, psynch, ...)", ("libsystem_kernel",)),
    ("JIT wasm code (???)", ("???",)),
]


def grouped(path):
    """Self samples of worker threads bucketed into coarse cost groups (first match wins)."""
    import io, contextlib
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        sys.argv = ["x", path, "100000"]
        main()
    lines = buf.getvalue().splitlines()
    total = int(lines[0].split(":")[1])
    sums = Counter()
    for line in lines[1:]:
        n, _pct, name = line.split(None, 2)
        group = next((g for g, keys in GROUPS if any(k in name for k in keys)), "other")
        sums[group] += int(n)
    for g, n in sums.most_common():
        print(f"{n:>7} {n / total * 100:5.1f}%  {g}")
