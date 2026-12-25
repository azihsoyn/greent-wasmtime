"""The greent CLI with GREENT_DENSE_MEMORIES on and off, for one-thread programs whose memory grows."""
import os, random, statistics as st, subprocess, sys, time
G, M = sys.argv[1:]
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout.strip())
for name in ["hello", "tree", "vec", "map"]:
    r, results = {"false": [], "true": [], "again": []}, set()
    for _ in range(40):
        for v in random.sample(list(r), 3):
            env = {**os.environ, "GREENT_DENSE_MEMORIES": "false" if v == "again" else v}
            t = time.perf_counter()
            p = subprocess.Popen([G, M, name], env=env, stdout=subprocess.PIPE, text=True)
            o = p.stdout.read()
            _, status, u = os.wait4(p.pid, 0)
            t = time.perf_counter() - t
            p.returncode = status
            if status:
                raise SystemExit(f"{name} {v}: {status}")
            results.add(o.split()[1])
            r[v].append((int(o.split()[0]) / 1e6, t * 1e3, u.ru_minflt, u.ru_maxrss / 1024))
    assert len(results) == 1, results
    for v, l in r.items():
        c = [st.median(x) for x in zip(*l)]
        print(f"CLI {name:6} {v:6} guest {c[0]:8.2f} ms, process {c[1]:8.2f} ms, {c[2]:7.0f} faults, {c[3]:6.1f} MB", flush=True)
