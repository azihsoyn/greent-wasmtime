"""Why threads of one program are slower than as many processes: CPU time and waiting."""
import os, re, statistics as st, subprocess
H = os.path.dirname(os.path.abspath(__file__)) + "/"; T = os.environ["RUNNER_TEMP"] + "/"; G = os.environ["GREENT"]; W = T + "where.wasm"
print("cpu", subprocess.run(["lscpu"], capture_output=True, text=True).stdout.split("Model name:")[-1].split("\n")[0].strip(), flush=True)
subprocess.run([os.environ["TSC"], H + "where.ts", "-o", W], check=True)
subprocess.run([G, W, "compute", "1", "1"], env={**os.environ, "GREENT_QUICK_START": "false"}, check=True)
def run(cpus, workers, mode, threads, scale, env):
    return subprocess.Popen(["taskset", "-c", cpus, G, "--stats", "--workers", str(workers), W, mode, str(threads), str(scale)],
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, env={**os.environ, **env})
def read(p):
    o = p.stdout.read(); _, status, u = os.wait4(p.pid, 0); p.returncode = status
    m = re.search(r"ms ([\d.]+) worst ([\d.]+)", o); g = re.search(r"gc collections=(\d+) stopping=([\d.]+)ms collecting=([\d.]+)ms", o)
    if status or not m: print("FAILED", p.args, o[-400:], flush=True); return None
    return {"ms": float(m[1]), "gc": float(g[2]) + float(g[3]), "gcs": float(g[1]), "user": u.ru_utime * 1e3, "sys": u.ru_stime * 1e3, "waits": u.ru_nvcsw, "faults": u.ru_minflt}
ONE = {"GREENT_GC_ALONE": "100000000"}
V = {"now": {}, "young8": {**ONE, "GREENT_GC_YOUNG": str(8 << 20)}, "young64": {**ONE, "GREENT_GC_YOUNG": str(64 << 20)}}
for mode, scale in (("live", 16), ("own", 16), ("nostore", 16), ("trees", 12)):
    for cores in (1, 2, 4):
        for kind in ("threads", "procs") if cores > 1 else ("threads",):
            for name, env in V.items():
                rs = []
                for _ in range(5):
                    ps = [run(f"0-{cores - 1}", cores, mode, cores, scale, env)] if kind == "threads" else [run(str(c), 1, mode, 1, scale // cores, env) for c in range(cores)]
                    q = [read(p) for p in ps]
                    if None in q: continue
                    rs.append({k: (max if k in ("ms", "gc") else sum)(x[k] for x in q) for k in q[0]})
                m = {k: st.median(r[k] for r in rs) for k in rs[0]}
                print(f"row {mode} {cores} {kind} {name} ms {m['ms']:.0f} gc {m['gc']:.0f} program {m['ms'] - m['gc']:.0f} gcs {m['gcs']:.0f} user {m['user']:.0f} sys {m['sys']:.0f} waits {m['waits']:.0f} faults {m['faults']:.0f}", flush=True)
