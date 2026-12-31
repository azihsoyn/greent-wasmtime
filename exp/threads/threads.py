"""The C pthread programs of guests/cbench on every runtime that runs wasi-threads modules. Each program times itself,
so compiling and starting the runtime are not included. ENGINES is a JSON object of commands: name -> [argv, env]."""
import json, os, random, re, statistics as st, subprocess, sys
E = os.environ
ENGINES, ROUNDS, SHARD = json.loads(E["ENGINES"]), int(E.get("ROUNDS", "11")), int(E.get("SHARD", "1"))
CPUS = str(os.cpu_count())
PROGRAMS = {
    "pingpong 1 pair": "pingpong 1 20000", "pingpong 100 pairs": "pingpong 100 1000",
    "spawn 1,000": "spawn 1000", "spawn 10,000": "spawn 10000",
    "mandel, 1 thread": "mandel 800 600 2000 1", f"mandel, {CPUS} threads": f"mandel 1600 1200 2000 {CPUS}",
    "mandel, 8 threads": "mandel 1600 1200 2000 8",
}
rnd = random.Random(SHARD)
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout, CPUS, "CPUs", flush=True)


def run(v, args):
    argv, env = ENGINES[v]
    try:
        p = subprocess.run([*argv, *args.split()], env={**E, **env}, capture_output=True, text=True, timeout=float(E.get("LIMIT", "60")))
    except subprocess.TimeoutExpired:
        return None, "timed out"
    m = re.search(r"elapsed=([\d.]+)ms(?: fnv1a=(\w+))?", p.stdout)
    if p.returncode or not m:
        return None, f"exit {p.returncode}: {p.stdout[-200:]} {p.stderr[-400:]}"
    return float(m[1]), m[2]


print("| ms | " + " | ".join(ENGINES) + " |\n| --- |" + " ---: |" * len(ENGINES), flush=True)
for name, args in PROGRAMS.items():
    t, sums = {v: [] for v in ENGINES}, {}
    can = list(ENGINES)
    for _ in range(ROUNDS):
        for v in rnd.sample(can, len(can)):
            ms, what = run(v, args)
            if ms is None:
                can.remove(v)
                t[v] = []
                print(f"FAILED {name} | {v} | {what}".replace("\n", " "), file=sys.stderr, flush=True)
            else:
                t[v].append(ms)
                sums[v] = what
    if len({sums[v] for v in can}) > 1:
        print("DIFFERENT RESULTS", name, sums, flush=True)
    print("RAW", json.dumps({"shard": SHARD, "arch": os.uname().machine, "p": name, "t": t}), flush=True)
    print(f"| {name} | " + " | ".join(f"{st.median(t[v]):.2f}" if t[v] else "-" for v in ENGINES) + " |", flush=True)
