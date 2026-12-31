"""How the times of a program are spread on greent and Wasmer: dist.py PROGRAM... (ROUNDS runs of each, in random order)."""
import json, os, random, statistics as st, subprocess, sys, tempfile
E, T = os.environ, tempfile.mkdtemp()
G, W, SG, N, rnd = E["SGBIN"], E["WASMER"], E["SIGHTGLASS"] + "/benchmarks/", int(E.get("ROUNDS", "300")), random.Random(int(E.get("SHARD", "1")))
cpu = subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout.split(":")[1].strip()
for w in sys.argv[1:]:
    run = {}
    for v, on in {"greent": {}, "llvm": {"SG_LLVM": "1"}}.items():
        subprocess.run([G, SG + w], env={**E, **on, "SG_DENSE": "1", "COMPILE_TO": f"{T}/{v}"}, check=True, capture_output=True)
        run[v] = [G, SG + w], {**E, **on, "SG_DENSE": "1", "CWASM": f"{T}/{v}"}, 1
    for v, f in {"wasmer": ["--disable-non-volatile-memops"], "default": []}.items():
        subprocess.run([W + "/bin/wasmer", "compile", "--llvm", *f, SG + w, "-o", f"{T}/{v}.wasmu"], check=True, capture_output=True)
        run[v] = [W + "/run", SG + w, f"{T}/{v}.wasmu"], dict(E), 0
    t = {v: [] for v in run}
    for _ in range(N):
        for v in rnd.sample(list(run), len(run)):
            c, e, at = run[v]
            t[v].append(int(subprocess.run(c, env=e, capture_output=True, text=True, check=True).stdout.split()[at]))
    print("RAW", json.dumps({"cpu": cpu, "p": w, "t": t}), flush=True)
    q = lambda l, p: sorted(l)[int(len(l) * p)] / 1e6
    for v in t:
        print(f"{w[:24]:24} {v:8}", *(f"{q(t[v], p):7.3f}" for p in (0, .05, .1, .25, .5, .75, .9)), flush=True)
