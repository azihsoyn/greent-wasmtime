"""Sightglass: time of Cranelift's code against LLVM's, over 4 code positions."""
import json, os, random, statistics as st, subprocess, tempfile
G, SG = os.environ["SGBIN"], os.environ["SIGHTGLASS"] + "/benchmarks"
V = {"cranelift": {}, "cranelift again": {}, "llvm": {"SG_LLVM": "1"}}
P, ROUNDS, SHARD = range(4), int(os.environ.get("ROUNDS", "3")), int(os.environ.get("SHARD", "1"))
rnd = random.Random(SHARD)
suite = os.environ.get("ONLY", "").split() or [l.strip() for l in open(SG + "/default.suite") if l.strip() and l[0] != "#"]
tmp = tempfile.mkdtemp()


def sg(w, v, s, **k):
    return subprocess.run([G, f"{SG}/{w}"], env={**os.environ, **V[v], "GREENT_CRANELIFT_SHIFT": str(s * 4), **k}, capture_output=True, text=True)


print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout)
print("| | Cranelift again / Cranelift | Cranelift / LLVM |\n| --- | ---: | ---: |", flush=True)
for w in suite:
    f = lambda v, s: f"{tmp}/{'llvm' if v == 'llvm' else 'cl'}-{s}.cwasm"
    bad = ""
    for v in ("cranelift", "llvm"):
        for s in P:
            p = sg(w, v, s, COMPILE_TO=f(v, s))
            if p.returncode:
                bad = f"{v}: {p.stderr.strip().splitlines()[-1][:200] if p.stderr.strip() else p.returncode}"
                break
    if bad:
        print(f"| {w} | not compiled, {bad} | |", flush=True)
        continue
    r = {(v, s): [] for v in V for s in P}
    for _ in range(ROUNDS):
        ks = list(r)
        rnd.shuffle(ks)
        for k in ks:
            p = sg(w, *k, CWASM=f(*k))
            o = p.stdout.split()
            if len(o) != 3 or not o[-2].isdigit() or not int(o[-2]):
                bad = f"{k[0]}: {p.stdout[-200:]} {p.stderr[-200:]}".replace("\n", " ")
                break
            r[k].append(int(o[-2]))
        if bad:
            break
    if bad:
        print(f"| {w} | failed, {bad} | |", flush=True)
        continue
    print("RAW", json.dumps({"shard": SHARD, "arch": os.uname().machine, "p": w, "t": {v: [r[v, s] for s in P] for v in V}}), flush=True)
    m = {v: st.mean(min(r[v, s]) for s in P) for v in V}
    print(f"| {w} | {m['cranelift again'] / m['cranelift']:.3f} | {m['cranelift'] / m['llvm']:.3f} |", flush=True)
