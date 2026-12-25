"""How long a `sched_yield` waits: threads that allocate at once, and programs that wait with yields."""
import os, random, statistics as st, subprocess, sys, time
G, DIR, STRESS = sys.argv[1:]
M = DIR + "/mem.wasm"


def c(low, high, busy, far, gap=4000):
    return {"YS_MIN": str(low), "YS_MAX": str(high), "YS_GAP": str(gap), "YS_BUSY": str(busy), "YS_FAR": str(far)}


V = {"main": {}, "again": {}, "f0": c(200, 5000, 1000, 0), "f60": c(200, 5000, 1000, 60), "f100": c(200, 5000, 1000, 100),
     "f150": c(200, 5000, 1000, 150), "f250": c(200, 5000, 1000, 250), "f100m20": c(200, 20000, 1000, 100)}
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout.strip())
for what in ["trees-in-threads", "mixed", "turns", "spin-turns", "yields"]:
    for workers in [2, 4]:
        r = {v: [] for v in V}
        for _ in range(15):
            for v in random.sample(list(V), len(V)):
                t = time.perf_counter()
                p = subprocess.run([G, "--workers", str(workers), M, what], env={**os.environ, **V[v]}, stdout=subprocess.PIPE, text=True, check=True, timeout=120)
                r[v].append((int(p.stdout.split()[0]) / 1e6, (time.perf_counter() - t) * 1e3))
        for v, l in r.items():
            g, t = (st.median(x) for x in zip(*l))
            print(f"CLI {what}/{workers} {v:8} guest {g:8.2f} ms, process {t:8.2f} ms", flush=True)
