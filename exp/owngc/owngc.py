"""greent main against the generational heap of programs without threads: medians."""
import os, random, statistics as st, subprocess, time
H = os.path.dirname(os.path.abspath(__file__)) + "/"
B = {"main": (os.environ["MAIN"], {}), "own": (os.environ["GEN"], {}), "own-off": (os.environ["GEN"], {"GREENT_GENERATIONAL_GC": "false"})}
cpu = next((l.split(":")[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name")), "")
print("cpu", cpu or subprocess.run(["lscpu"], capture_output=True, text=True).stdout.split("Model name:")[-1].split("\n")[0].strip(), os.cpu_count(), flush=True)
W = [(f[:-3], [H + f]) for f in sorted(os.listdir(H)) if f.endswith(".ts")]
W += [("splay", ["--dir", H + "../gengc", H + "../gengc/splay2.wasm"]), ("tree+map", [H + "../gengc/verify.ts"])]
for name, args in W:
    r = {k: [] for k in B}
    for i in range(16):  # the first compiles into the cache
        for k in random.sample(list(B), 3):
            t = time.time()
            c = subprocess.Popen([B[k][0]] + args, cwd=H + "../gengc", env={**os.environ, **B[k][1]}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            _, status, u = os.wait4(c.pid, 0)
            w = (time.time() - t) * 1e3
            if status: print("FAILED", name, k, status, flush=True)
            if i: r[k].append((w, (u.ru_utime + u.ru_stime) * 1e3, u.ru_maxrss / 1024))
    m = {k: [st.median(c) for c in zip(*r[k])] for k in B}
    print(f"{name:14}" + "".join(f" | {k} {m[k][0]:7.1f} ({m[k][0] / m['main'][0]:.2f}) cpu {m[k][1]:6.0f} rss {m[k][2]:5.0f}" for k in B), flush=True)
