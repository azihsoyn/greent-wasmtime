"""greent main against the generational GC (both built here): median times."""
import os, re, statistics as st, subprocess, time
H = os.path.dirname(os.path.abspath(__file__)) + "/"
B = {"main": (os.environ["MAIN"], {}), "gen": (os.environ["GEN"], {}), "gen-off": (os.environ["GEN"], {"GREENT_GENERATIONAL_GC": "false"})}
cpu = next((l.split(":")[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name")), "")
print("cpu", cpu or subprocess.run(["lscpu"], capture_output=True, text=True).stdout.split("Model name:")[-1].split("\n")[0].strip(), os.cpu_count(), flush=True)
W = [(f"{t} threads live {l}", [H + "p-threads.ts", str(t), str(l), str(n)]) for t, n in ((1, 20000000), (4, 10000000)) for l in (0, 1000000, 4000000)]
W += [("splay process", ["--dir", H, H + "splay2.wasm"]), ("tree+map", [H + "verify.ts"]), ("stores", [H + "store.ts"]), ("full", [H + "full.ts"])]
for name, args in W:
    r, p, rss = ({k: [] for k in B} for _ in range(3))
    for i in range(9):
        for k in (list(B) if i % 2 else list(B)[::-1]):
            g, e = B[k]
            t = time.time()
            c = subprocess.Popen([g] + args, cwd=H, env={**os.environ, "GREENT_CACHE": "false", **e}, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
            out = c.stdout.read()
            _, status, u = os.wait4(c.pid, 0)
            w = (time.time() - t) * 1e3
            if status: print("FAILED", name, k, status, flush=True)
            m = re.search(r"ms ([\d.]+) worst ([\d.]+)", out)
            r[k].append(float(m[1]) if m else w); p[k].append(float(m[2]) if m else 0); rss[k].append(u.ru_maxrss / 1024)
    base = st.median(r["main"])
    print(f"{name:24}" + "".join(f" | {k} {st.median(r[k]):7.1f} ({st.median(r[k]) / base:.2f}) worst {st.median(p[k]):5.1f} rss {st.median(rss[k]):5.0f}" for k in B), flush=True)
