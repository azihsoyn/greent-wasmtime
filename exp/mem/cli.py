"""The greent CLI with GREENT_DENSE_MEMORIES on and off, for one-thread programs whose memory grows."""
import os, random, statistics as st, subprocess, sys, time
MAIN, NEW, M, STRESS = sys.argv[1:]
V = {"main": (MAIN, "true"), "again": (MAIN, "true"), "new": (NEW, "true"), "new-off": (NEW, "false")}
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout.strip())
RUNS = {"sleepers": [STRESS, "sleepers", "10000", "30"]}
for name, args in RUNS.items():
    r, results = {v: [] for v in V}, set()
    for _ in range(60):
        for v in random.sample(list(r), len(r)):
            t = time.perf_counter()
            p = subprocess.Popen([V[v][0], "--workers", "2", *args], env={**os.environ, "GREENT_DENSE_MEMORIES": V[v][1]}, stdout=subprocess.PIPE, text=True)
            o = p.stdout.read()
            _, status, u = os.wait4(p.pid, 0)
            t = time.perf_counter() - t
            p.returncode = status
            if status:
                raise SystemExit(f"{name} {v}: {status}")
            inner = 0
            if args[0] == M:
                inner = int(o.split()[0]) / 1e6
                results.add(o.split()[1])
            r[v].append((inner, t * 1e3, u.ru_minflt, u.ru_maxrss / 1024))
    assert len(results) < 2, results
    for v, l in r.items():
        c = [st.mean(x) for x in zip(*l)]
        print(f"CLI {name:18} {v:8} guest {c[0]:8.2f} ms, process {c[1]:8.2f} ms, {c[2]:7.0f} faults, {c[3]:6.1f} MB", flush=True)
