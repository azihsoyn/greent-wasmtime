"""Sightglass: time with spilled operands reloaded first, over 16 code positions."""
import json, math, os, random, statistics as st, subprocess, sys, time
G, SG = os.environ["SGBIN"], os.environ["SIGHTGLASS"] + "/benchmarks"
V = {"main": {}, "main again": {}, "SPILL_OPERANDS": {"GREENT_CRANELIFT_SPILL_OPERANDS": "0"}, "ONLY64": {"GREENT_CRANELIFT_SPILL_OPERANDS": "64"}, "BOTH": {"GREENT_CRANELIFT_SPILL_OPERANDS": "0", "GREENT_CRANELIFT_RELOAD_COPY": "0"}}
N = list(V)[1:]
P = range(16)
SHARD = int(os.environ.get("SHARD", "1"))
rnd = random.Random(SHARD)
suite = [l.strip() for l in open(SG + "/default.suite") if l.strip() and l[0] != "#"]
W, ROUNDS = {w: f"{SG}/{w}" for w in suite if any(k in w for k in ("xchacha20", "keccak", "hashset", "tinygo-regex"))}, 6


def run(w, v, s, **k):
    p = subprocess.run([G, w], env={**os.environ, **V[v], "GREENT_CRANELIFT_SHIFT": str(s), **k}, capture_output=True, text=True)
    f = p.stdout.split()
    if len(f) < 3 or not int(f[-2]):
        raise SystemExit(f"{w} {v}: {p.stdout} {p.stderr}")
    return int(f[-2])


def row(name, d):
    print(f"| {name} | " + " | ".join(f"{st.mean(d[v]):+.2f} ± {st.stdev(d[v]) / len(d[v]) ** .5:.2f}" for v in N) + " |", flush=True)


print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout)
t = time.time()
head = "\n| change against main, % | " + " | ".join(N) + " |\n| --- |" + " ---: |" * len(N)
print("\nRunning time, mean over 16 code positions ± standard error" + "\n" + head)
means = {v: [] for v in N}
for name, w in W.items():
    r = {(v, s): [] for v in V for s in P}
    for _ in range(ROUNDS):
        ks = list(r)
        rnd.shuffle(ks)
        for k in ks:
            r[k].append(run(w, *k))
    print("RAW", json.dumps({"shard": SHARD, "arch": os.uname().machine, "p": name, "t": {v: [r[v, s] for s in P] for v in V}}), flush=True)
    d = {v: [(min(r[v, s]) / min(r["main", s]) - 1) * 100 for s in P] for v in N}
    for v in N:
        means[v].append(st.mean(d[v]))
    row(name, d)
if len(W) > 4:
    row(f"mean of {len(W)} (± over programs)", means)
