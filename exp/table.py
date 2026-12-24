"""Sightglass: long computations outside loops in the order in which a CPU could start their instructions (3 or 4 per cycle; only blocks of 32 or more; with rotations that take a cycle), over 8 code layouts, of which 0 is what greent makes
(all code moved, and each function moved by its own amount)."""
import filecmp, json, math, os, random, statistics as st, subprocess, tempfile, time
G, SG = os.environ["SGBIN"], os.environ["SIGHTGLASS"] + "/benchmarks/"
MODEL = subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout
CPU = {"SG_CPU": "neoverse_n2"} if "N2" in MODEL else {"SG_CPU": "neoverse_v3"} if "V3" in MODEL else {}
on = lambda width, **k: {**CPU, "GREENT_CRANELIFT_LIST": str(width), **{"GREENT_CRANELIFT_LIST_" + n: "1" for n in k}}
V = {"off": on(0), "off again": on(0), "straight 3": on(3), "straight 4": on(4), "long 4": on(4, LONG=1), "rot 3": on(3, ROT=1), "rot 4": on(4, ROT=1)}
# These use tail calls, which the runner does not enable with LLVM.
NO_LLVM = ("ocaml", "hoot")
P, ROUNDS, SHARD = range(int(os.environ.get("LAYOUTS", "8"))), int(os.environ.get("ROUNDS", "5")), int(os.environ.get("SHARD", "1"))
rnd, tmp = random.Random(SHARD), tempfile.mkdtemp()
suite = [l.strip() for l in open(SG + "default.suite") if l.strip() and l[0] != "#" and any(x in l for x in os.environ.get("ONLY", "").split(","))]
name = lambda v, s: f"{tmp}/{v.replace(' again', '').replace(' ', '-')}-{s}.cwasm"


def sg(w, v, s, **k):
    p = subprocess.run([G, SG + w], env={**os.environ, **V[v], **({"GREENT_CRANELIFT_SHIFT": str(s % 8 * 4), "GREENT_CRANELIFT_JITTER": str(SHARD * 1000 + s + 1)} if s else {}), **k}, capture_output=True, text=True)
    if p.returncode:
        raise SystemExit(f"{w} {v}: {p.stdout[-300:]} {p.stderr[-300:]}")
    return p.stdout.split()


print(MODEL)
print("| time / off | " + " | ".join(list(V)[1:]) + " |\n| --- |" + " ---: |" * (len(V) - 1), flush=True)
for w in suite:
    use = [v for v in V if "llvm" not in v or not w.startswith(NO_LLVM)]
    comp = {v: [] for v in use}
    for s in P:
        for v in rnd.sample(use, len(use)):
            t = time.perf_counter_ns()
            sg(w, v, s, COMPILE_TO=name(v, s))
            comp[v].append(time.perf_counter_ns() - t)
    if all(filecmp.cmp(name(v, 0), name("off", 0), False) for v in use):
        use = []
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
