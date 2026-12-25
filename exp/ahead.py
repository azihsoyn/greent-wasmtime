"""Sightglass with and without getting pages ahead of growth (exp/ahead.patch), next to Wasmer's LLVM code."""
import json, os, random, statistics as st, subprocess, tempfile
E, G, SG, W = os.environ, os.environ["SGBIN"], os.environ["SIGHTGLASS"] + "/benchmarks/", None  # os.environ.get("WASMER")
MODEL = subprocess.run("lscpu | grep 'Model name'; uname -r; cat /sys/kernel/mm/transparent_hugepage/enabled", shell=True, capture_output=True, text=True).stdout
CPU = {"SG_CPU": "neoverse_n2"} if "N2" in MODEL else {"SG_CPU": "neoverse_v3"} if "V3" in MODEL else {}
D = {"SG_DENSE": "1"}
V = {"off": D, "off again": D, **{n: {**D, "GREENT_AHEAD": a} for n, a in {"4M": "4,2048,0", "g2": "0,2048,2", "g4": "0,2048,4", "g8": "0,2048,8", "1M": "1,2048,0"}.items()}}
ROUNDS, rnd, tmp = int(E.get("ROUNDS", "60")), random.Random(int(E.get("SHARD", "1"))), tempfile.mkdtemp()
q = lambda x: sorted(x)[len(x) // 10]
print(MODEL)


def once(cmd, env):
    p = subprocess.Popen(cmd, env={**E, **CPU, **env}, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    o = p.stdout.read()
    _, p.returncode, u = os.wait4(p.pid, 0)
    return p.returncode, o, u.ru_minflt, u.ru_maxrss, u.ru_utime + u.ru_stime


for w in [l.strip() for l in open(SG + "default.suite") if l.strip() and l[0] != "#"]:
    code, m = tmp + "/code", tmp + "/code.wasmu"
    if subprocess.run([G, SG + w], env={**E, **CPU, "COMPILE_TO": code}, capture_output=True).returncode:
        print("no", w)
        continue
    runs = {v: ([G, SG + w], {**V[v], "CWASM": code}, 1) for v in V}
    if W:
        c = [W + "/bin/wasmer", "compile", "--llvm", "--disable-non-volatile-memops", SG + w, "-o", m]
        run = ([W + "/run", SG + w, m], {}, 0)
        if not subprocess.run(c, capture_output=True).returncode:
            status, o, *_ = once(*run[:2])
            if not status and o.split() and o.split()[0].isdigit() and int(o.split()[0]):
                runs["wasmer"] = run
    r = {v: [] for v in runs}
    for _ in range(ROUNDS):
        for v in rnd.sample(list(runs), len(runs)):
            cmd, env, at = runs[v]
            status, o, faults, rss, _ = once(cmd, env)
            if status or not int(o.split()[at]):
                raise SystemExit(f"{w} {v}: {status} {o[-300:]}")
            r[v].append((int(o.split()[at]), faults, rss))
    x = {v: (q([a for a, _, _ in l]), st.median(b for _, b, _ in l), st.median(c for _, _, c in l)) for v, l in r.items()}
    print("RAW", json.dumps({"cpu": MODEL.split(":")[1].split("\n")[0].strip(), "p": w, "x": x}), flush=True)
    print(f"{w[:34]:34} {x['off'][0] / 1e6:8.2f} ms", " ".join(f"{v} {x[v][0] / x['off'][0]:.3f}" for v in list(x)[1:]), flush=True)
