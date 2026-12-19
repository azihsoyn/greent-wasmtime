"""fib and Richards compiled by greent-tsc: time with self-inlining off, over 16 code positions."""
import json, os, random, subprocess
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
G = ROOT + "/target/release/greent"
V = {"main": {}, "main again": {}, "INLINE_SELF": {"GREENT_CRANELIFT_INLINE_SELF": "0"}}
P = range(16)
SHARD = int(os.environ.get("SHARD", "1"))
rnd = random.Random(SHARD)


def run(w, v, s):
    env = {**os.environ, **V[v], "GREENT_CRANELIFT_SHIFT": str(s), "GREENT_LLVM": "false", "GREENT_TIER": "false"}
    p = subprocess.run([G, f"{ROOT}/exp/ts/{w}.wasm"], env=env, capture_output=True, text=True)
    if p.returncode:
        raise SystemExit(f"{w} {v}: {p.stdout} {p.stderr}")
    f = p.stdout.split()  # "fib MS RESULT" or "richards true US us"
    return float(f[1] if w == "fib" else f[2])


print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout)
for w in ("fib", "richards"):
    r = {(v, s): [] for v in V for s in P}
    for k in r:
        run(w, *k)  # fills the compile cache
    for _ in range(7):
        ks = list(r)
        rnd.shuffle(ks)
        for k in ks:
            r[k].append(run(w, *k))
    print("RAW", json.dumps({"shard": SHARD, "arch": os.uname().machine, "p": w, "t": {v: [r[v, s] for s in P] for v in V}}), flush=True)
    print(w, {v: round(min(min(r[v, s]) for s in P), 3) for v in V}, flush=True)
