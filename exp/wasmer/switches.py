"""The whole suite with switches: switches.py "NAME=VAR=VALUE,VAR=VALUE"... Each variant runs from COPIES copies of its code file."""
import json, os, random, shutil, statistics as st, subprocess, sys, tempfile
E, G, SG = os.environ, os.environ["SGBIN"], os.environ["SIGHTGLASS"] + "/benchmarks/"
MODEL = subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout
CPU = {"SG_CPU": "neoverse_n2"} if "N2" in MODEL else {"SG_CPU": "neoverse_v3"} if "V3" in MODEL else {}
V = {}
for a in sys.argv[1:]:
    n, _, v = a.partition("=")
    V[n] = {"SG_DENSE": "1", **dict(x.split("=", 1) for x in v.split(",") if x)}
ROUNDS, COPIES, rnd, tmp = int(E.get("ROUNDS", "24")), int(E.get("COPIES", "3")), random.Random(int(E.get("SHARD", "1"))), tempfile.mkdtemp()
cpu, base = MODEL.split(":")[1].strip(), next(iter(V))
for w in [l.strip() for l in open(SG + "default.suite") if l.strip() and l[0] != "#" and E.get("ONLY", "") in l]:
    runs, same = {}, {}
    for v in V:
        c = f"{tmp}/{v}"
        if subprocess.run([G, SG + w], env={**E, **CPU, **V[v], "COMPILE_TO": c}, capture_output=True).returncode:
            break
        same[v] = open(c, "rb").read() == open(f"{tmp}/{base}", "rb").read()
        for i in range(COPIES):
            shutil.copy(c, f"{c}-{i}")
            runs[v, i] = []
    else:
        for _ in range(ROUNDS):
            for v, i in rnd.sample(list(runs), len(runs)):
                p = subprocess.run([G, SG + w], env={**E, **CPU, **V[v], "CWASM": f"{tmp}/{v}-{i}"}, capture_output=True, text=True)
                if p.returncode or not int(p.stdout.split()[1]):
                    raise SystemExit(f"{w} {v}: {p.returncode} {p.stdout[-300:]} {p.stderr[-300:]}")
                runs[v, i].append(int(p.stdout.split()[1]))
        x = {v: st.median(sorted(runs[v, i])[ROUNDS // 5] for i in range(COPIES)) for v in V}
        print("RAW", json.dumps({"cpu": cpu, "p": w, "x": x, "same": same}), flush=True)
        continue
    print("no", w)
