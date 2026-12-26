"""What a component's first run pays for greent's cache of compiled code: each run gets a cache directory of its own."""
import os, random, statistics as st, subprocess, sys, tempfile, time
G, M = sys.argv[1:]
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout.strip())


def go(home, cache):
    t = time.perf_counter()
    p = subprocess.Popen([G, M, "hello"], env={**os.environ, "HOME": home, "XDG_CACHE_HOME": home, "GREENT_CACHE": cache}, stdout=subprocess.DEVNULL)
    _, status, u = os.wait4(p.pid, 0)
    if status:
        raise SystemExit(f"{cache}: {status}")
    return (time.perf_counter() - t) * 1e3, u.ru_maxrss / 1024


r = {"off": [], "again": [], "cache": [], "second": []}
with tempfile.TemporaryDirectory() as d:
    for i in range(60):
        home = f"{d}/{i}"
        os.mkdir(home)
        for v in random.sample(["off", "again", "cache"], 3):
            r[v].append(go(home, "true" if v == "cache" else "false"))
        r["second"].append(go(home, "true"))
for v in r:
    t, rss = (st.median(x) for x in zip(*r[v]))
    print(f"CLI first {v:6} guest {t:8.2f} ms, process {t:8.2f} ms, {rss:7.1f} MB", flush=True)
