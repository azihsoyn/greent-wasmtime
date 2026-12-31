"""Mandelbrot of guests/cbench on greent with GREENT_CRANELIFT_NEXT_VALUE on and off, and natively."""
import json, os, random, re, statistics as st, subprocess
E, B = os.environ, os.environ["PROGRAM"]
V = {"off": ("0", None), "off again": ("0", None), "on": ("1", None), "native": (None, os.path.dirname(B) + "/bench-native")}
rnd = random.Random(int(E["SHARD"]))
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout)
for args in ("mandel 800 600 2000 1", "mandel 1600 1200 2000 4", "mandel 1600 1200 2000 8", "pingpong 100 1000", "spawn 10000"):
    t, sums = {v: [] for v in V}, set()
    for _ in range(15):
        for v in rnd.sample(list(V), len(V)):
            on, native = V[v]
            env = {**E, "GREENT_CACHE": "false", **({"GREENT_CRANELIFT_NEXT_VALUE": on} if on else {})}
            o = subprocess.run([*([native] if native else [E["GREENT"], B]), *args.split()], env=env, capture_output=True, text=True, check=True).stdout
            m = re.search(r"elapsed=([\d.]+)ms(?: fnv1a=(\w+))?", o)
            t[v].append(float(m[1])); sums.add(m[2])
    assert len(sums) == 1, sums
    m = {v: st.median(x) for v, x in t.items()}
    print(args, " ".join(f"{v} {x:.1f} ms ({x / m['off'] - 1:+.1%})" for v, x in m.items()), flush=True)
