"""Time from start to exit with the code in Wasmtime's cache, for two builds of Wasmtime that hash the wasm with other code."""
import os, random, shutil, statistics as st, subprocess, sys, time
OLD, NEW, M = sys.argv[1:]
# Copies of the same kind: one file as the linker wrote it and one copied started at different speeds.
G = {v: shutil.copy(g, f"{M}/wasmtime-{v}") for v, g in {"off": OLD, "again": OLD, "cache": NEW}.items()}
R = ["run", "-C", "cache=y"]
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout.strip())
for what, args in {"version": ["--version"], "module": [*R, M + "/module.wasm", "hello"], "component": [*R, M + "/mem.wasm", "hello"]}.items():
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
        print(f"CLI {what} {v:6} guest {t:8.2f} ms, process {t:8.2f} ms, {os.path.getsize(args[-2]) / 1e6 if len(args) > 1 else 0:7.1f} MB", flush=True)
