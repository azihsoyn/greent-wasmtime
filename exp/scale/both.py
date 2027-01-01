"""Stopped threads help with a collection of the shared heap, against main and against one thread collecting."""
import os, random, re, statistics as st, subprocess
H = os.path.dirname(os.path.abspath(__file__)) + "/"; T = os.environ["RUNNER_TEMP"] + "/"; G = os.environ["GREENT"]; B = os.environ["BASE"]; W = T + "where.wasm"
print("cpu", subprocess.run(["lscpu"], capture_output=True, text=True).stdout.split("Model name:")[-1].split("\n")[0].strip(), flush=True)
subprocess.run([os.environ["TSC"], H + "both.ts", "-o", W], check=True)
for g in (G, B): subprocess.run([g, W, "compute", "1", "1"], env={**os.environ, "GREENT_QUICK_START": "false"}, check=True)
def run(g, cpus, workers, mode, threads, scale, env):
    o = subprocess.run(["taskset", "-c", cpus, g, "--stats", "--workers", str(workers), W, mode, str(threads), str(scale)],
                       stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, env={**os.environ, **env})
    m = re.search(r"ms ([\d.]+) worst ([\d.]+) over \d+ sum (\d+)", o.stdout); g = re.search(r"stopping=([\d.]+)ms collecting=([\d.]+)ms", o.stdout)
    if o.returncode or not m: print("FAILED", o.args, o.stdout[-400:], flush=True); return None
    sums.setdefault((mode, threads, scale), set()).add(m[3])
    return float(m[1]), float(m[2]), float(g[1]), float(g[2])
sums = {}
F = {"main": (B, {}), "chunks": (G, {"GREENT_X_HELP": "0"}), "both": (G, {})}
for mode, scale, rounds, cs in (("live", 12, 11, ((1, 1), (2, 2), (4, 4), (4, 64))), ("trees", 8, 11, ((1, 1), (2, 2), (4, 4), (4, 64))), ("nostore", 8, 11, ((2, 2), (4, 4))), ("uneven", 12, 9, ((4, 4),)),
                                ("live", 128, 3, ((4, 4),)), ("live", 256, 2, ((1, 1), (4, 4))), ("map", 4, 7, ((2, 2), (4, 4))), ("pipe", 2, 7, ((4, 4),)), ("compute", 1, 3, ((4, 4),))):
    for n, th in cs:
        rs = {k: [] for k in F}
        for _ in range(rounds):
            for k in random.sample(list(F), len(F)):
                v = run(F[k][0], f"0-{n - 1}", n, mode, th, scale, F[k][1])
                if v: rs[k].append(v)
        for k, v in rs.items():
            m = [st.median(x[i] for x in v) for i in range(4)]
            print(f"row {mode} {scale} {n}/{th} | {k:9} | ms {m[0]:.1f} worst {m[1]:.2f} stop {m[2]:.1f} collect {m[3]:.1f}", flush=True)
print("sums equal:", all(len(v) == 1 for v in sums.values()))
