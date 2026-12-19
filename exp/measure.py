"""measure.py sightglass|quickjs: time on upstream Wasmtime main with each allocator change, over 8 code positions."""
import json, math, os, random, statistics as st, subprocess, sys, time
G, SG, Q = os.environ["SGBIN"], os.environ["SIGHTGLASS"] + "/benchmarks", os.environ["QJSDIR"]
o = lambda u: {"GREENT_CRANELIFT_REGALLOC_USES": u}
V = {"main": o("0"), "main again": o("0"), "#213": o("1")}
N = list(V)[1:]
P = range(8)
SHARD = int(os.environ.get("SHARD", "1"))
rnd = random.Random(SHARD)
suite = [l.strip() for l in open(SG + "/default.suite") if l.strip() and l[0] != "#"]
if sys.argv[1] == "sightglass":
    W, ROUNDS = {w: f"{SG}/{w}" for w in suite}, 4
else:
    W, ROUNDS = {"qjs typescript": f"{Q}/qjs.wasm@--script@ts-fixed.js@2", "qjs raytrace": f"{Q}/qjs.wasm@--script@rt-fixed.js@40",
                 "tinygo-regex": f"{SG}/tinygo/tinygo-regex.wasm", "tinygo-json": f"{SG}/tinygo/tinygo-json.wasm"}, 6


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
print("\nRunning time, mean over 8 code positions ± standard error" + "\n" + head)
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
print(f"\ntook {time.time() - t:.0f} s\n\nCompile time on one thread, best of 3 processes\n" + head, flush=True)
means = {v: [] for v in N}
C = W if len(W) > 4 else {"qjs": f"{Q}/qjs.wasm"}
for name, w in C.items():
    r = {v: [] for v in V}
    for _ in range(3):
        for v in rnd.sample(list(V), len(V)):
            r[v].append(run(w, v, 0, COMPILE="3"))
    print("RAWC", json.dumps({"shard": SHARD, "arch": os.uname().machine, "p": name, "t": r}), flush=True)
    x = {v: (min(r[v]) / min(r["main"]) - 1) * 100 for v in N}
    for v in N:
        means[v].append(x[v])
    print(f"| {name} | " + " | ".join(f"{x[v]:+.2f}" for v in N) + " |", flush=True)
if len(C) > 1:
    row(f"mean of {len(C)} (± over programs)", means)
