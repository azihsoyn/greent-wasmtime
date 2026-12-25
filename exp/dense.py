"""Sightglass with and without Engine::set_dense_memories, next to Wasmer's LLVM code, then the peak memory and
time of the greent CLI for programs with thousands of threads and with one."""
import json, os, random, statistics as st, subprocess, tempfile
E, G, SG, GR, W = os.environ, os.environ["SGBIN"], os.environ["SIGHTGLASS"] + "/benchmarks/", os.environ["GREENT"], os.environ.get("WASMER")
MODEL = subprocess.run("lscpu | grep 'Model name'; uname -r; cat /sys/kernel/mm/transparent_hugepage/enabled", shell=True, capture_output=True, text=True).stdout
CPU = {"SG_CPU": "neoverse_n2"} if "N2" in MODEL else {"SG_CPU": "neoverse_v3"} if "V3" in MODEL else {}
V = {"off": {}, "off again": {}, "dense": {"SG_DENSE": "1"}}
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
S, F = "guests/stress/target/wasm32-wasip1-threads/release/stress.wasm", "guests/wasi-fs/target/wasm32-wasip1/release/wasi_fs.wasm"
os.mkdir(tmp + "/work")
for name, args in {
    "sleepers 10000": [S, "sleepers", "10000", "30"],
    "spawn 10000": [S, "spawn", "10000"],
    "deepstack 1000": [S, "deepstack", "1000", "5"],
    "one thread, files": ["--env", "GREENT_TEST=yes", "--dir", tmp + "/work::/work", F, "0"],
}.items():
    r = {"false": [], "true": []}
    for _ in range(12):
        for v in rnd.sample(list(r), 2):
            status, o, faults, rss, cpu = once([GR, "--workers", "2", *args], {"GREENT_DENSE_MEMORIES": v})
            if status:
                raise SystemExit(f"{name} {v}: {status} {o[-300:]}")
            r[v].append((rss / 1024, cpu * 1e3, faults))
    print("CLI", name, *(f"{v}: " + " ".join(f"{st.median(c):.1f} {u}" for c, u in zip(zip(*l), ("MB", "ms CPU", "faults"))) for v, l in r.items()), sep=" | ", flush=True)
