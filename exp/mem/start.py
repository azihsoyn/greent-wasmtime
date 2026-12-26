"""Time from start to exit with the code in greent's cache, for several builds: start.py DIR NAME=GREENT..."""
import os, random, shutil, statistics as st, subprocess, sys, time
M, *builds = sys.argv[1:]
builds = dict(b.split("=", 1) for b in builds)
first = next(iter(builds))
# Copies of the same kind: one file as the linker wrote it and one copied started at different speeds.
G = {v: shutil.copy(g, f"{M}/greent-{v}") for v, g in {first: builds[first], "again": builds[first], **builds}.items()}
time.sleep(3)  # a file changed just now is not remembered
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout.strip())
for what, args in {"version": ["--version"], "module": [M + "/module.wasm", "hello"], "component": [M + "/mem.wasm", "hello"], "threads": [M + "/threads.wasm"]}.items():
    r = {v: [] for v in G}
    for v in G:
        subprocess.run([G[v], *args], check=True, capture_output=True)
    for _ in range(300):
        for v in random.sample(list(G), len(G)):
            t = time.perf_counter()
            subprocess.run([G[v], *args], check=True, stdout=subprocess.DEVNULL)
            r[v].append((time.perf_counter() - t) * 1e3)
    base = st.median(r[first])
    for v in G:
        t = st.median(r[v])
        print(f"START {what:9} {v:8} {t:7.2f} ms {100 * (t / base - 1):+6.1f}%", flush=True)
