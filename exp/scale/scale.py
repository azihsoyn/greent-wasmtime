"""The same programs in TypeScript (greent), Go and Java: time by the number of cores, and the longest time a thread stood still."""
import glob, os, re, statistics as st, subprocess, sys, time
H = os.path.dirname(os.path.abspath(__file__)) + "/"; T = os.environ["RUNNER_TEMP"] + "/"
G = os.environ["GREENT"]
java = max((v for k, v in os.environ.items() if re.match(r"JAVA_HOME_\d+_", k)), key=lambda v: int(re.search(r"/(\d+)\.", v)[1])) + "/bin/"
lscpu = subprocess.run(["lscpu"], capture_output=True, text=True).stdout
print("cpu", lscpu.split("Model name:")[-1].split("\n")[0].strip(), os.cpu_count(), re.search(r"Thread.*core:\s*(\d)", lscpu)[1], "threads a core")
subprocess.run([java + "java", "-version"]); subprocess.run(["go", "version"])
subprocess.run(["go", "build", "-o", T + "scale-go", H + "scale.go"], check=True)
subprocess.run([java + "javac", "-d", T, H + "Scale.java"], check=True)
subprocess.run([os.environ["TSC"], H + "scale.ts", "-o", T + "scale.wasm"], check=True)
subprocess.run([G, T + "scale.wasm", "compute", "1", "1"], env={**os.environ, "GREENT_QUICK_START": "false"}, check=True)
J = [java + "java", "-cp", T]
def command(k, cores):
    if k == "greent": return [G, "--workers", str(cores), T + "scale.wasm"]
    if k == "go": return [T + "scale-go"]
    gc = ["-XX:+UseG1GC"] if k == "java-g1" else ["-XX:+UseZGC"]
    if k == "java-zgc" and "/21." in java: gc.append("-XX:+ZGenerational")
    return J + gc + ["Scale"]
R = ["greent", "go", "java-g1", "java-zgc"]
# (mode, scale, [(threads, cores)])
W = [("compute", 2), ("trees", 6), ("live", 8), ("map", 2), ("pipe", 5)]
for mode, scale in W:
    sums = set()
    for threads, cores in [(1, 1), (2, 2), (4, 4)] + ([(1, 4), (2, 4)] if mode in ("live", "trees") else []):
        ms, worst, over, rss = ({k: [] for k in R} for _ in range(4))
        for i in range(5):
            for k in (R if i % 2 else R[::-1]):
                cpus = f"0-{cores - 1}"
                c = subprocess.Popen(["taskset", "-c", cpus] + command(k, cores) + [mode, str(threads), str(scale)], stdout=subprocess.PIPE, text=True)
                out = c.stdout.read(); _, status, u = os.wait4(c.pid, 0)
                m = re.search(r"ms ([\d.]+) worst ([\d.]+) over (\d+) sum (\d+)", out)
                if status or not m: print("FAILED", mode, threads, k, status, out[-200:], flush=True); continue
                ms[k].append(float(m[1])); worst[k].append(float(m[2])); over[k].append(int(m[3])); rss[k].append(u.ru_maxrss / 1024); sums.add(m[4])
        for k in R:
            if ms[k]: print(f"row {mode} {threads} {cores} {k} ms {st.median(ms[k]):.1f} worst {st.median(worst[k]):.3f} over {st.median(over[k])} rss {st.median(rss[k]):.0f}", flush=True)
    if len(sums) != 1: print("DIFFERENT sums", mode, sums, flush=True)
