"""Time from start to exit of components, without and with greent's cache of compiled code."""
import os, random, statistics as st, subprocess, sys, time
G, M = sys.argv[1:]
E = os.path.dirname(os.path.abspath(__file__)) + "/../../guests/wat/component-spawn.wat"
V = {"off": "false", "again": "false", "cache": "true"}
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout.strip())
for what, args in {"version": ["--version"], "small": [E], "hello": [M, "hello"], "map": [M, "map"]}.items():
    r = {v: [] for v in V}
    subprocess.run([G, *args], check=True, capture_output=True)
    for _ in range(60):
        for v in random.sample(list(V), len(V)):
            t = time.perf_counter()
            p = subprocess.Popen([G, *args], env={**os.environ, "GREENT_CACHE": V[v]}, stdout=subprocess.DEVNULL)
            _, status, u = os.wait4(p.pid, 0)
            if status:
                raise SystemExit(f"{what} {v}: {status}")
            r[v].append(((time.perf_counter() - t) * 1e3, u.ru_maxrss / 1024))
    for v in V:
        t, rss = (st.median(x) for x in zip(*r[v]))
        print(f"CLI {what} {v:6} guest {t:8.2f} ms, process {t:8.2f} ms, {rss:7.1f} MB", flush=True)
