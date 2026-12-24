"""QuickJS on greent, Octane's typescript and raytrace, with a change off and on, over some code layouts."""
import importlib.util, json, os, random, statistics as st, subprocess, sys, time
ROOT = os.getcwd()
s = importlib.util.spec_from_file_location("b", ROOT + "/scripts/bench-ci.py"); b = importlib.util.module_from_spec(s); s.loader.exec_module(b)
K, SHARD, ROUNDS, LAYOUTS = sys.argv[1], int(os.environ["SHARD"]), int(os.environ.get("ROUNDS", "5")), int(os.environ.get("LAYOUTS", "6"))
b.build()
MODEL = subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout
print(MODEL)
V = {"off": "0", "off again": "0", **{f"on {x}": x for x in sys.argv[2:] or ["1"]}}
work = {"qjs typescript": ("ts-fixed.js", "3"), "qjs raytrace": ("rt-fixed.js", "20")}
rnd = random.Random(SHARD)


def run(w, v, l):
    e = {**os.environ, "GREENT_LLVM": "false", "GREENT_CRANELIFT_" + K: V[v]}
    if l:
        e.update({"GREENT_CRANELIFT_SHIFT": str(l % 8 * 4), "GREENT_CRANELIFT_JITTER": str(SHARD * 1000 + l + 1)})
    t = time.perf_counter_ns()
    p = subprocess.run([b.G, "--dir", ".", b.B + "/qjs-switch.wasm", "--script", *work[w]], cwd=b.B, env=e, capture_output=True, text=True)
    if p.returncode or "done" not in p.stdout:
        raise SystemExit(f"{w} {v}: {p.stdout[-300:]} {p.stderr[-300:]}")
    return time.perf_counter_ns() - t


for w in work:
    r = {(v, l): [] for v in V for l in range(LAYOUTS)}
    for v, l in r:  # fills the compile cache
        run(w, v, l)
    for _ in range(ROUNDS):
        for v, l in rnd.sample(list(r), len(r)):
            r[v, l].append(run(w, v, l))
    print("RAW", json.dumps({"shard": SHARD, "arch": os.uname().machine, "p": w, "compile": {}, "t": {v: [r[v, l] for l in range(LAYOUTS)] for v in V}}), flush=True)
    m = {v: st.mean(min(r[v, l]) for l in range(LAYOUTS)) for v in V}
    print(w, f"{m['off'] / 1e9:.3f} s", {v: round(m[v] / m["off"], 4) for v in V}, flush=True)
