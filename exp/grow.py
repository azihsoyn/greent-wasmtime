"""Sightglass with the pages of a growing memory provided ahead of use, and with huge pages: time between
bench.start and bench.end, page faults in between, and the most memory the process held."""
import json, os, random, statistics as st, subprocess, tempfile
E, G, SG = os.environ, os.environ["SGBIN"], os.environ["SIGHTGLASS"] + "/benchmarks/"
MODEL = subprocess.run("lscpu | grep 'Model name'; cat /sys/kernel/mm/transparent_hugepage/enabled", shell=True, capture_output=True, text=True).stdout
CPU = {"SG_CPU": "neoverse_n2"} if "N2" in MODEL else {"SG_CPU": "neoverse_v3"} if "V3" in MODEL else {}
grow = lambda kib, huge=0: {"GREENT_GROW_POPULATE": str(kib), "GREENT_HUGE": str(huge)}
V = {"off": grow(0), "off again": grow(0), "64K": grow(64), "256K": grow(256), "1M": grow(1024), "all": grow(1 << 30), "huge": grow(0, 1), "huge, 1M": grow(1024, 1)}
ROUNDS, rnd, tmp = int(E.get("ROUNDS", "40")), random.Random(int(E.get("SHARD", "1"))), tempfile.mkdtemp()
suite = [l.strip() for l in open(SG + "default.suite") if l.strip() and l[0] != "#"]
q = lambda x: sorted(x)[len(x) // 10]
print(MODEL)
for w in suite:
    code = tmp + "/code"
    if subprocess.run([G, SG + w], env={**E, **CPU, "COMPILE_TO": code}, capture_output=True).returncode:
        print("no", w)
        continue
    r = {v: [] for v in V}
    for _ in range(ROUNDS):
        for v in rnd.sample(list(V), len(V)):
            p = subprocess.Popen([G, SG + w], env={**E, **CPU, **V[v], "CWASM": code}, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
            o = p.stdout.read().split()
            _, p.returncode, u = os.wait4(p.pid, 0)
            if p.returncode or len(o) < 2 or not o[1].isdigit() or not int(o[1]):
                raise SystemExit(f"{w} {v}: {p.returncode} {o[:5]}")
            r[v].append((int(o[1]), u.ru_minflt, u.ru_maxrss))
    x = {v: (q([a for a, _, _ in l]), st.median(b for _, b, _ in l), st.median(c for _, _, c in l)) for v, l in r.items()}
    print("RAW", json.dumps({"cpu": MODEL.split(":")[1].split("\n")[0].strip(), "p": w, "x": x}), flush=True)
    print(f"{w[:34]:34} {x['off'][0] / 1e6:8.2f} ms", " ".join(f"{v} {x[v][0] / x['off'][0]:.3f}" for v in list(V)[1:]), flush=True)
