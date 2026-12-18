#!/usr/bin/env python3
"""Where greent stands: the same programs natively and on greent, run in turn
(round-robin, so every variant shares the same background load), medians of
N rounds. Prints the Markdown tables of docs/benchmarks.md.

Needs, besides target/release/greent (or the binary GREENT names, such as one
built with --features llvm):
- guests/cbench/out (guests/cbench/build.sh)
- bench/ from scripts/bench-ci.py (zstd and QuickJS, native and wasm, the
  zstd input and the Octane drivers)
- AYU: an `ayu` binary built against this checkout, and AYU_SRC, an Ayu
  checkout (for bench/concurrent); Go for the Go column. Both optional.

usage: AYU=... AYU_SRC=... scripts/standing.py [ROUNDS]   (macOS or Linux)
"""
import os, platform, re, shutil, statistics, subprocess, sys, time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
B = os.path.join(ROOT, "bench")
G = os.environ.get("GREENT", os.path.join(ROOT, "target/release/greent"))
CB = os.path.join(ROOT, "guests/cbench/out")
TIMEOUT_S = 600


def guest_ms(out):
    m = re.search(r"elapsed=([\d.]+)ms", out)
    return float(m.group(1)) if m else None


def threads():
    """C pthreads (guests/cbench): the guest's own time, in ms."""
    wasm = os.path.join(CB, "bench-wasip1-threads.wasm")
    for wl, label in [
        (["pingpong", "100", "1000"], "pingpong: 100 pairs x 1,000 round trips (mutex + condvar)"),
        (["spawn", "10000"], "spawn + join 10,000 threads"),
        (["mandel", "1600", "1200", "2000", "8"], "Mandelbrot 1600x1200, 8 threads"),
    ]:
        yield label, "native", [os.path.join(CB, "bench-native"), *wl], guest_ms
        yield label, "greent", [G, wasm, *wl], guest_ms


def compute():
    """zstd and QuickJS: wall time in ms (compiled code is cached first)."""
    z = ["-q", "-f", "-12", "-c"]
    for t in ("1", "8"):
        label = f"zstd -12 -T{t}, 114 MB of Rust source"
        yield label, "native", [f"{B}/zstd-native", *z, f"-T{t}", f"{B}/zstd-in"], None
        yield label, "greent", [G, "--dir", f"{B}::/b", f"{ROOT}/guests/zstd/out/zstd.wasm", *z, f"-T{t}", "/b/zstd-in"], None
    for js, n, label in [("ts-fixed.js", "4", "QuickJS: Octane typescript x4"), ("rt-fixed.js", "40", "QuickJS: Octane raytrace x40")]:
        yield label, "native", [f"{B}/qjs-native", "--script", f"{B}/{js}", n], None
        yield label, "greent", [G, "--dir", f"{B}::/b", f"{B}/qjs-switch.wasm", "--script", f"/b/{js}", n], None


def run_one(cmd, parse):
    # Timed by wall clock (no parse): the output (zstd's) is thrown away.
    t0 = time.perf_counter()
    p = subprocess.run(cmd, stdout=subprocess.PIPE if parse else subprocess.DEVNULL, stderr=subprocess.PIPE,
                       timeout=TIMEOUT_S, cwd=B)
    wall = (time.perf_counter() - t0) * 1000
    out = (p.stdout or b"").decode(errors="replace") + p.stderr.decode(errors="replace")
    if p.returncode:
        raise SystemExit(f"{' '.join(cmd)} failed:\n{out[-2000:]}")
    return parse(out) if parse else wall


def ayu_rows():
    """Ayu's bench/concurrent: each program prints `name result us` five times."""
    ayu, src = os.environ.get("AYU"), os.environ.get("AYU_SRC")
    if not ayu or not src:
        return []
    conc = os.path.join(src, "bench/concurrent")
    cols = [("Ayu on greent", [ayu, "run", os.path.join(conc, "tasks.ayu")], src)]
    if shutil.which("go"):
        go_bin = os.path.join(B, "ayu-concurrent-go")
        subprocess.run(["go", "build", "-o", go_bin, "."], cwd=os.path.join(conc, "go"), check=True)
        cols.append(("Go", [go_bin], conc))
    return cols


def parse_ayu(out):
    times = {}
    for line in out.splitlines():
        parts = line.split()
        if len(parts) == 3 and parts[2].isdigit():
            times.setdefault(parts[0], []).append(int(parts[2]) / 1000)
    return {k: statistics.median(v) for k, v in times.items()}


def fmt(ms):
    return f"{ms:,.0f} ms" if ms >= 100 else f"{ms:.1f} ms" if ms >= 10 else f"{ms:.2f} ms"


def table(title, results, cols):
    print(f"\n### {title}\n")
    print("| | " + " | ".join(cols) + " | greent / native |")
    print("| --- | " + " | ".join("---:" for _ in cols) + " | ---: |")
    for label, by in results.items():
        meds = {c: statistics.median(by[c]) for c in cols}
        ratio = meds["greent"] / meds["native"]
        print(f"| {label} | " + " | ".join(fmt(meds[c]) for c in cols) + f" | {ratio:.2f}x |")


def main():
    rounds = int(sys.argv[1]) if len(sys.argv) > 1 else 5
    commit = subprocess.run(["git", "-C", ROOT, "rev-parse", "--short", "HEAD"], capture_output=True, text=True).stdout.strip()
    if platform.system() == "Darwin":
        cpu = subprocess.run(["sysctl", "-n", "machdep.cpu.brand_string"], capture_output=True, text=True).stdout.strip()
        p = subprocess.run(["sysctl", "-n", "hw.perflevel0.physicalcpu", "hw.perflevel1.physicalcpu"], capture_output=True, text=True).stdout.split()
        cpu += f" ({p[0]} performance + {p[1]} efficiency cores)" if len(p) == 2 else ""
    else:
        cpu = platform.processor() or platform.machine()
    sections = [("Threads (guest-measured)", list(threads())), ("Compute (wall time, including start-up)", list(compute()))]
    ayu = ayu_rows()
    # Fills greent's compile cache (with LLVM's code too, in a build that has
    # it: Options::tier) and warms the files.
    os.environ["GREENT_TIER_WAIT"] = "true"
    for _, vs in sections:
        for _, _, cmd, parse in vs:
            run_one(cmd, parse)
    del os.environ["GREENT_TIER_WAIT"]
    loads = [os.getloadavg()[0]]
    res = [{} for _ in sections]
    ayu_res = {}
    for r in range(rounds):
        for i, (_, vs) in enumerate(sections):
            for label, name, cmd, parse in vs:
                res[i].setdefault(label, {}).setdefault(name, []).append(run_one(cmd, parse))
        for name, cmd, cwd in ayu:
            p = subprocess.run(cmd, capture_output=True, text=True, timeout=TIMEOUT_S, cwd=cwd, check=True)
            for k, v in parse_ayu(p.stdout).items():
                ayu_res.setdefault(k, {}).setdefault(name, []).append(v)
        loads.append(os.getloadavg()[0])
        print(f"round {r + 1}/{rounds}, load {loads[-1]:.1f}", file=sys.stderr, flush=True)
    print(f"greent {commit}, {time.strftime('%Y-%m-%d')}, {cpu}, {platform.system()}. "
          f"Median of {rounds} rounds; 1-minute load average {min(loads):.1f}-{max(loads):.1f} during the run.")
    for (title, _), r in zip(sections, res):
        table(title, r, ["native", "greent"])
    if ayu_res:
        cols = [name for name, _, _ in ayu]
        print("\n### Ayu tasks (bench/concurrent, program-measured)\n")
        print("| | " + " | ".join(cols) + (" | Ayu / Go |" if "Go" in cols else " |"))
        print("| --- | " + " | ".join("---:" for _ in cols) + (" | ---: |" if "Go" in cols else " |"))
        for k, by in ayu_res.items():
            meds = {c: statistics.median(by[c]) for c in cols}
            row = f"| {k} | " + " | ".join(fmt(meds[c]) for c in cols)
            if "Go" in cols:
                row += f" | {meds['Ayu on greent'] / meds['Go']:.2f}x"
            print(row + " |")


if __name__ == "__main__":
    main()
