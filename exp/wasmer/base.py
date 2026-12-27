"""Sightglass on two builds of the runner (SGBIN and SGNEW): the running time, and the time to compile on one thread."""
import json, os, random, statistics as st, subprocess, tempfile
E, G, NEW, SG = os.environ, os.environ["SGBIN"], os.environ["SGNEW"], os.environ["SIGHTGLASS"] + "/benchmarks/"
MODEL = subprocess.run("lscpu | grep 'Model name'; uname -r; cat /sys/kernel/mm/transparent_hugepage/enabled", shell=True, capture_output=True, text=True).stdout
CPU = {"SG_CPU": "neoverse_n2"} if "N2" in MODEL else {"SG_CPU": "neoverse_v3"} if "V3" in MODEL else {}
D = {"SG_DENSE": "1"}
V = {"off": G, "off again": G, "new": NEW, **dict(v.split("=") for v in E.get("MORE", "").split())}
ONLY = E.get("ONLY", "").split()
ROUNDS, rnd, tmp = int(E.get("ROUNDS", "60")), random.Random(int(E.get("SHARD", "1"))), tempfile.mkdtemp()
q = lambda x: sorted(x)[len(x) // 10]
print(MODEL)


def once(cmd, env):
    p = subprocess.Popen(cmd, env={**E, **CPU, **env}, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    o = p.stdout.read()
    _, p.returncode, u = os.wait4(p.pid, 0)
    return p.returncode, o, u.ru_minflt, u.ru_maxrss, u.ru_utime + u.ru_stime


for w in [l.strip() for l in open(SG + "default.suite") if l.strip() and l[0] != "#" and "kotlin" not in l and (not ONLY or any(o in l for o in ONLY))]:
    code = tmp + "/code"
    runs = {}
    for v in V:
        c = code + v.replace(" ", "-")
        subprocess.run([V[v], SG + w], env={**E, **CPU, **D, "COMPILE_TO": c}, capture_output=True, check=True)
        runs[v] = ([V[v], SG + w], {**D, "CWASM": c}, 1)
    r = {v: [] for v in runs}
    for _ in range(ROUNDS):
        for v in rnd.sample(list(runs), len(runs)):
            cmd, env, at = runs[v]
            status, o, faults, rss, _ = once(cmd, env)
            if status or not int(o.split()[at]):
                raise SystemExit(f"{w} {v}: {status} {o[-300:]}")
            r[v].append((int(o.split()[at]), faults, rss))
    comp = {v: [] for v in runs}
    for _ in range(5):
        for v in rnd.sample(list(runs), len(runs)):
            comp[v].append(int(once([V[v], SG + w], {"COMPILE": "1"})[1].split()[1]))
    comp = {v: min(l) for v, l in comp.items()}
    x = {v: (q([a for a, _, _ in l]), st.median(b for _, b, _ in l), st.median(c for _, _, c in l)) for v, l in r.items()}
    print("RAW", json.dumps({"cpu": MODEL.split(":")[1].split("\n")[0].strip(), "p": w, "x": x, "compile": comp, "size": {v: os.path.getsize(code + v.replace(" ", "-")) for v in runs}}), flush=True)
    print(f"{w[:34]:34} {x['off'][0] / 1e6:8.2f} ms", " ".join(f"{v} {x[v][0] / x['off'][0]:.3f}" for v in list(x)[1:]), "compile", " ".join(f"{comp[v] / comp['off']:.3f}" for v in list(x)[1:]), flush=True)
