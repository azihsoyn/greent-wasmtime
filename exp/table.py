"""Sightglass: greent's LLVM with loop strength reduction tuned in four ways, over 4 code positions."""
import filecmp, json, math, os, random, statistics as st, subprocess, tempfile, time
G, SG = os.environ["SGBIN"], os.environ["SIGHTGLASS"] + "/benchmarks/"
D = "-tail-dup-pred-size=1000 -tail-dup-succ-size=1000"
L = lambda a="": {"SG_LLVM": "1", "GREENT_LLVM_ARGS": D + a}
V = {"llvm off": L(), "llvm off again": L(), "llvm drop": L(" -lsr-drop-solution"), "llvm narrow": L(" -lsr-exp-narrow"), "llvm nomode": L(" -lsr-preferred-addressing-mode=none"), "llvm small": L(" -lsr-complexity-limit=64")}
# These use tail calls, which the runner does not enable with LLVM.
# (starlingmonkey takes too long to compile with LLVM for this.)
NO_LLVM = ("ocaml", "hoot", "starlingmonkey")
P, ROUNDS, SHARD = range(4), int(os.environ.get("ROUNDS", "5")), int(os.environ.get("SHARD", "1"))
rnd, tmp = random.Random(SHARD), tempfile.mkdtemp()
suite = [l.strip() for l in open(SG + "default.suite") if l.strip() and l[0] != "#"]
name = lambda v, s: f"{tmp}/{v.replace(' again', '').replace(' ', '-')}-{s}.cwasm"


def sg(w, v, s, **k):
    p = subprocess.run([G, SG + w], env={**os.environ, **V[v], "GREENT_CRANELIFT_SHIFT": str(s * 4), **k}, capture_output=True, text=True)
    if p.returncode:
        raise SystemExit(f"{w} {v}: {p.stdout[-300:]} {p.stderr[-300:]}")
    return p.stdout.split()


print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout)
print("| time / off | " + " | ".join(list(V)[1:]) + " |\n| --- |" + " ---: |" * (len(V) - 1), flush=True)
for w in suite:
    use = [v for v in V if "llvm" not in v or not w.startswith(NO_LLVM)]
    comp = {v: [] for v in use}
    for s in P:
        for v in rnd.sample(use, len(use)):
            t = time.perf_counter_ns()
            sg(w, v, s, COMPILE_TO=name(v, s))
            comp[v].append(time.perf_counter_ns() - t)
    same = [b for b in ("", "llvm ") if b + "on" in use and filecmp.cmp(name(b + "on", 0), name(b + "off", 0), False)]
    use = [v for v in use if ("llvm " if "llvm" in v else "") not in same]
    r = {(v, s): [] for v in use for s in P}
    if use:
        for _ in range(ROUNDS):
            for v, s in rnd.sample(list(r), len(r)):
                o = sg(w, v, s, CWASM=name(v, s))
                if len(o) < 2 or not o[1].isdigit() or not int(o[1]):
                    raise SystemExit(f"{w} {v}: {o}")
                r[v, s].append(int(o[1]))
    print("RAW", json.dumps({"shard": SHARD, "arch": os.uname().machine, "p": w, "compile": comp, "t": {v: [r[v, s] for s in P] for v in use}}), flush=True)
    if use:
        m = {v: st.mean(min(r[v, s]) for s in P) for v in use}
        print(f"| {w} | " + " | ".join(f"{m[v] / m['llvm off' if 'llvm' in v else 'off']:.3f}" if v in m else "-" for v in list(V)[1:]) + " |", flush=True)
