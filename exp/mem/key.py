"""Time from start to exit with the code in greent's cache, for two builds of greent that find the code in other ways."""
import os, random, shutil, statistics as st, subprocess, sys, time
OLD, NEW, M = sys.argv[1:]
# Copies of the same kind: one file as the linker wrote it and one copied started at different speeds.
G = {v: shutil.copy(g, f"{M}/greent-{v}") for v, g in {"off": OLD, "again": OLD, "cache": NEW}.items()}
time.sleep(3)  # a file changed just now is not remembered
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout.strip())
for what, args in {"version": ["--version"], "module": [M + "/module.wasm", "hello"], "component": [M + "/mem.wasm", "hello"]}.items():
    r = {v: [] for v in G}
    for v in G:
        subprocess.run([G[v], *args], check=True, capture_output=True)
    for _ in range(150):
        for v in random.sample(list(G), len(G)):
            t = time.perf_counter()
            subprocess.run([G[v], *args], check=True, stdout=subprocess.DEVNULL)
            r[v].append((time.perf_counter() - t) * 1e3)
    for v in G:
        t = st.median(r[v])
        print(f"CLI {what} {v:6} guest {t:8.2f} ms, process {t:8.2f} ms, {os.path.getsize(args[0]) / 1e6 if len(args) > 1 else 0:7.1f} MB", flush=True)
# The first run of a file, which remembers it.
for what in ["module", "mem"]:
    r = {v: [] for v in G}
    for i in range(40):
        for v in random.sample(list(G), len(G)):
            home = f"{M}/home-{what}-{v}-{i}"
            os.mkdir(home)
            t = time.perf_counter()
            subprocess.run([G[v], f"{M}/{what}.wasm", "hello"], check=True, stdout=subprocess.DEVNULL, env={**os.environ, "HOME": home, "XDG_CACHE_HOME": home})
            r[v].append((time.perf_counter() - t) * 1e3)
    for v in G:
        t = st.median(r[v])
        print(f"CLI first-{what} {v:6} guest {t:8.2f} ms, process {t:8.2f} ms, {0:7.1f} MB", flush=True)
