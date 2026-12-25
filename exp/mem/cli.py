"""The greent CLI with GREENT_DENSE_MEMORIES on and off, for one-thread programs whose memory grows."""
import os, random, statistics as st, subprocess, sys, time
G, DIR, STRESS = sys.argv[1:]
V = {"main": "0", "again": "0", "xchg": "1"}
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout.strip())
M, ONE = DIR + "/mem.wasm", DIR + "/mem1.wasm"
RUNS = {n: [M, n] for n in ["hello", "tree", "map", "tree-then-threads", "trees-in-threads"]}
RUNS |= {n + "-1": [ONE, n] for n in ["tree", "map"]}
RUNS |= {a.split()[0]: [STRESS, *a.split()] for a in ["sleepers 10000 30", "spawn 10000", "deepstack 1000 5"]}
for name, args in RUNS.items():
    r, results = {v: [] for v in V}, set()
    for _ in range(30):
        for v in random.sample(list(r), len(r)):
            t = time.perf_counter()
            p = subprocess.Popen([G, "--workers", "2", *args], env={**os.environ, "GREENT_CACHE": "false", "GREENT_CRANELIFT_STORE_XCHG": V[v]}, stdout=subprocess.PIPE, text=True)
            o = p.stdout.read()
            _, status, u = os.wait4(p.pid, 0)
            t = time.perf_counter() - t
            p.returncode = status
            if status:
                raise SystemExit(f"{name} {v}: {status}")
            inner = 0
            if args[0] != STRESS:
                inner = int(o.split()[0]) / 1e6
                results.add(o.split()[1])
            r[v].append((inner, t * 1e3, u.ru_minflt, u.ru_maxrss / 1024))
    assert len(results) < 2, results
    for v, l in r.items():
        c = [st.median(x) for x in zip(*l)]
        print(f"CLI {name:18} {v:8} guest {c[0]:8.2f} ms, process {c[1]:8.2f} ms, {c[2]:7.0f} faults, {c[3]:6.1f} MB", flush=True)
