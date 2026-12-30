"""Hand-changed forms of one program against each other: forms.py DIR (the *.wasm in it; "base" is the reference)."""
import glob, json, os, random, shutil, statistics as st, subprocess, sys, tempfile
E, G, tmp, rnd = os.environ, os.environ["SGBIN"], tempfile.mkdtemp(), random.Random(int(os.environ.get("SHARD", "1")))
ROUNDS, COPIES = int(E.get("ROUNDS", "60")), int(E.get("COPIES", "4"))
MODEL = subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout
CPU = {"SG_CPU": "neoverse_n2"} if "N2" in MODEL else {"SG_CPU": "neoverse_v3"} if "V3" in MODEL else {}
runs = {}
for f in sorted(glob.glob(sys.argv[1] + "/*.wasm")):
    for b, on in {"": {}, " again": {}, " llvm": {"SG_LLVM": "1"}}.items():
        v, c = f.rsplit("-", 1)[1][:-5] + b, f"{tmp}/{len(runs)}"
        env = {**E, **CPU, **on, "SG_DENSE": "1"}
        subprocess.run([G, f], env={**env, "COMPILE_TO": c}, check=True, capture_output=True)
        for i in range(COPIES):
            shutil.copy(c, f"{c}-{i}")
            runs[v, i] = (f, {**env, "CWASM": f"{c}-{i}"}, [])
for _ in range(ROUNDS):
    for k in rnd.sample(list(runs), len(runs)):
        f, env, t = runs[k]
        t.append(int(subprocess.run([G, f], env=env, capture_output=True, text=True, check=True).stdout.split()[1]))
x = {v: st.median(sorted(runs[v, i][2])[ROUNDS // 5] for i in range(COPIES)) for v in {v: 0 for v, _ in runs}}
print("RAW", json.dumps({"cpu": MODEL.split(":")[1].strip(), "x": x, "same": {}}))
print({v: round(100 * (t / x["base"] - 1), 1) for v, t in x.items()})
