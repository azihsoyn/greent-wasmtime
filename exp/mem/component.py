"""Dense memories for components without parallel threads: one-thread programs built for wasm32-wasip2."""
import os, random, statistics as st, subprocess, sys, time
G, M = sys.argv[1:]
V = {"off": "false", "again": "false", "dense": "true"}
print(subprocess.run("lscpu | grep 'Model name'; cat /sys/kernel/mm/transparent_hugepage/enabled", shell=True, capture_output=True, text=True).stdout.strip())
for what in ["hello", "vec", "tree", "map"]:
    r = {v: [] for v in V}
    for _ in range(60 if what == "hello" else 25):
        for v in random.sample(list(V), len(V)):
            t = time.perf_counter()
            p = subprocess.Popen([G, M, what], env={**os.environ, "GREENT_DENSE_MEMORIES": V[v]}, stdout=subprocess.PIPE, text=True)
            o = p.stdout.read()
            _, status, u = os.wait4(p.pid, 0)
            if status:
                raise SystemExit(f"{what} {v}: {status}")
            r[v].append((int(o.split()[0]) / 1e6, (time.perf_counter() - t) * 1e3, u.ru_maxrss / 1024))
    m = {v: [st.median(x) for x in zip(*l)] for v, l in r.items()}
    for v in V:
        g, t, rss = m[v]
        print(f"CLI {what} {v:6} guest {g:8.2f} ms ({100 * (g / m['off'][0] - 1):+6.1f}%), process {t:8.2f} ms ({100 * (t / m['off'][1] - 1):+6.1f}%), {rss:7.1f} MB", flush=True)
