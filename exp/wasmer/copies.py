"""One program with a switch off and on, each as several copies of the same code file."""
import json, os, random, re, shutil, statistics as st, subprocess, tempfile
E, G, SG, tmp = os.environ, os.environ["SGBIN"], os.environ["SIGHTGLASS"] + "/benchmarks/", tempfile.mkdtemp()
VS, N, ROUNDS = E.get("VARIANTS", "01"), 8, int(E.get("ROUNDS", "25"))
cpu = re.search(r"Model name:\s*(.*)", subprocess.run(["lscpu"], capture_output=True, text=True).stdout)[1]
w, r = SG + E["PROGRAM"], {}
for v in VS:
    subprocess.run([G, w], env={**E, "SG_DENSE": "1", E["SWITCH"]: v, "COMPILE_TO": f"{tmp}/{v}"}, capture_output=True, check=True)
for i in range(N):
    for v in VS:
        shutil.copy(f"{tmp}/{v}", f"{tmp}/{v}-{i}")
        r[v, i] = []
for _ in range(ROUNDS):
    for v, i in random.sample(list(r), len(r)):
        o = subprocess.run([G, w], env={**E, "SG_DENSE": "1", "CWASM": f"{tmp}/{v}-{i}"}, capture_output=True, text=True, check=True).stdout
        r[v, i].append(int(o.split()[1]))
q = {v: sorted(sorted(r[v, i])[ROUNDS // 5] / 1e6 for i in range(N)) for v in VS}
print("RAW", json.dumps({"cpu": cpu, "p": E["PROGRAM"], "q": q}))
for v in VS:
    print(v, *(f"{x:.2f}" for x in q[v]), f"median {st.median(q[v]):.2f}")
