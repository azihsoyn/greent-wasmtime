"""Where the time of scale.ts goes on 1, 2 and 4 cores: stopping, collecting, the program. `procs` runs as many
processes of one thread instead, which share nothing: what the machine allows. `full` runs until the whole heap is collected."""
import os, re, statistics as st, subprocess
H = os.path.dirname(os.path.abspath(__file__)) + "/"; T = os.environ["RUNNER_TEMP"] + "/"; G = os.environ["GREENT"]; W = T + "scale.wasm"
lscpu = subprocess.run(["lscpu"], capture_output=True, text=True).stdout
print("cpu", lscpu.split("Model name:")[-1].split("\n")[0].strip(), [" ".join(l.split()) for l in lscpu.split("\n") if re.match(r"L[23]", l)])
subprocess.run([os.environ["TSC"], H + "scale.ts", "-o", W], check=True)
subprocess.run([G, W, "compute", "1", "1"], env={**os.environ, "GREENT_QUICK_START": "false"}, check=True)
def start(cpus, workers, mode, threads, scale, env):
    return subprocess.Popen(["taskset", "-c", cpus, G, "--stats", "--workers", str(workers), W, mode, str(threads), str(scale)],
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, env={**os.environ, **env})
def read(p):
    o = p.communicate()[0]
    m = re.search(r"ms ([\d.]+) worst ([\d.]+)", o); g = re.search(r"gc collections=(\d+) stopping=([\d.]+)ms collecting=([\d.]+)ms", o)
    if p.returncode or not m: print("FAILED", p.args, o[-300:]); return None
    return (float(m[1]), float(g[2]), float(g[3]), float(m[2]), int(g[1]))
MB = 1 << 20
V = {"now": {}, "alone": {"GREENT_GC_ALONE": "100000000"}, "young8": {"GREENT_GC_ALONE": "100000000", "GREENT_GC_YOUNG": str(8 * MB)},
     "young2": {"GREENT_GC_ALONE": "100000000", "GREENT_GC_YOUNG": str(2 * MB)}, "young1": {"GREENT_GC_ALONE": "100000000", "GREENT_GC_YOUNG": str(MB)}}
for mode, scale in (("live", 8), ("trees", 8)):
    for cores in (1, 2, 4):
        cpus = f"0-{cores - 1}"; res = {}
        for i in range(7):
            for k, e in V.items():
                res.setdefault(k, []).append(read(start(cpus, cores, mode, cores, scale, e)))
                r = [read(p) for p in [start(str(c), 1, mode, 1, scale // cores, e) for c in range(cores)]]
                res.setdefault("procs-" + k, []).append(max(r))
        for k, r in res.items():
            m = [st.median(x[i] for x in r if x) for i in range(5)]
            print(f"row {mode} {cores} {k} ms {m[0]:.0f} stop {m[1]:.1f} collect {m[2]:.1f} program {m[0] - m[1] - m[2]:.0f} worst {m[3]:.2f} gcs {m[4]:.0f}", flush=True)
for threads in (1, 4):
    for k in ("now", "alone"):
        r = [read(start("0-3", 4, "live", threads, 256, V[k])) for _ in range(2)]
        print("full", threads, k, r, flush=True)
