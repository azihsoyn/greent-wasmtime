"""Why two threads use more CPU time than two processes: where young objects go, where threads run, or the workers."""
import os, random, re, statistics as st, subprocess
H = os.path.dirname(os.path.abspath(__file__)) + "/"; T = os.environ["RUNNER_TEMP"] + "/"; G = os.environ["GREENT"]; W = T + "where.wasm"
print("cpu", subprocess.run(["lscpu"], capture_output=True, text=True).stdout.split("Model name:")[-1].split("\n")[0].strip(), flush=True)
subprocess.run([os.environ["TSC"], H + "where.ts", "-o", W], check=True)
subprocess.run([G, W, "compute", "1", "1"], env={**os.environ, "GREENT_QUICK_START": "false"}, check=True)
def run(cpus, workers, mode, threads, scale, env):
    return subprocess.Popen(["taskset", "-c", cpus, G, "--stats", "--workers", str(workers), W, mode, str(threads), str(scale)],
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, env={**os.environ, **env})
def read(p):
    o = p.stdout.read(); _, status, u = os.wait4(p.pid, 0); p.returncode = status
    m = re.search(r"ms ([\d.]+) worst", o); g = re.search(r"gc collections=(\d+) stopping=([\d.]+)ms collecting=([\d.]+)ms", o)
    if status or not m: print("FAILED", p.args, o[-400:], flush=True); return None
    return {"ms": float(m[1]), "gc": float(g[2]) + float(g[3]), "gcs": float(g[1]), "cpu": (u.ru_utime + u.ru_stime) * 1e3}
ONE = {"GREENT_GC_ALONE": "100000000"}
def forms(n, scale):
    all_ = f"0-{n - 1}"
    f = {"one pinned": lambda m: [run("0", 1, m, 1, scale, ONE)],
         "one free": lambda m: [run(all_, 1, m, 1, scale, ONE)],
         "one, workers": lambda m: [run(all_, n, m, 1, scale, ONE)],
         "procs pinned": lambda m: [run(str(c), 1, m, 1, scale // n, ONE) for c in range(n)],
         "procs free": lambda m: [run(all_, 1, m, 1, scale // n, ONE) for c in range(n)]}
    for name, env in {"now": {}, "sticky": {"GREENT_X_STICKY": str(n)}, "chunk 1M": {"GREENT_X_CHUNK": str(1 << 20)},
                      "sticky 1M": {"GREENT_X_STICKY": str(n), "GREENT_X_CHUNK": str(1 << 20)}}.items():
        f["threads " + name] = lambda m, env=env: [run(all_, n, m, n, scale, {**ONE, **env})]
    return f
for mode in ("nostore", "live", "trees"):
    for n in (2, 4):
        fs = forms(n, 12); rs = {k: [] for k in fs}
        for _ in range(7):
            for k in random.sample(list(fs), len(fs)):
                q = [read(p) for p in fs[k](mode)]
                if None not in q: rs[k].append({x: (sum if x == "cpu" else max)(r[x] for r in q) for x in q[0]})
        for k, v in rs.items():
            m = {x: st.median(r[x] for r in v) for x in v[0]}
            print(f"row {mode} {n} | {k:13} | ms {m['ms']:.0f} gc {m['gc']:.0f} program {m['ms'] - m['gc']:.0f} cpu {m['cpu']:.0f} gcs {m['gcs']:.0f}", flush=True)
