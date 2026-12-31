"""Counters of one program between bench.start and bench.end, Cranelift against greent's LLVM code: count.py PROGRAM."""
import os, random, statistics as st, subprocess, sys, tempfile
E = os.environ
G, W, ROUNDS, COPIES = E["SGBIN"], E["SIGHTGLASS"] + "/benchmarks/" + sys.argv[1], int(E.get("ROUNDS", "12")), 3
tmp, rnd = tempfile.mkdtemp(), random.Random(1)
CPU = {"SG_CPU": "neoverse_n2"} if "Neoverse-N2" in subprocess.run("lscpu", capture_output=True, text=True).stdout else {}
GROUPS = [["cycles:u", "instructions:u"], ["cycles:k", "page-faults"], ["branches:u", "branch-misses:u"], ["L1-icache-load-misses:u", "iTLB-load-misses:u"], ["L1-dcache-loads:u", "L1-dcache-load-misses:u"]]
ctl, ack = tmp + "/ctl", tmp + "/ack"
os.mkfifo(ctl), os.mkfifo(ack)
ENV = lambda n, d: dict(x.split("=", 1) for x in E.get(n, d).split(",") if x)
V = {"cranelift": ENV("FIRST", ""), "llvm": ENV("SECOND", "SG_LLVM=1")}
for v in V:
    V[v] = {**E, **CPU, **V[v], "SG_DENSE": "1"}
    for i in range(COPIES):
        subprocess.run([G, W], check=True, capture_output=True, env={**V[v], "COMPILE_TO": f"{tmp}/{v}{i}"})
got = {(v, e): [] for v in V for g in GROUPS for e in ["ns", *g]}
for _ in range(ROUNDS):
    todo = [(v, i, g) for v in V for i in range(COPIES) for g in GROUPS]
    for v, i, g in rnd.sample(todo, len(todo)):
        if g not in GROUPS:
            continue
        p = subprocess.run(["perf", "stat", "-x", ";", "-o", tmp + "/out", "-D", "-1", "--control", f"fifo:{ctl},{ack}", "-e", ",".join(g), G, W],
                           env={**V[v], "CWASM": f"{tmp}/{v}{i}", "PERF_CTL": ctl, "PERF_ACK": ack}, capture_output=True, text=True, timeout=120)
        if "not supported" in p.stderr or "No supported" in p.stderr:
            GROUPS[:] = [x for x in GROUPS if x is not g]
            continue
        if p.returncode:
            raise SystemExit(f"{v} {g}: {p.stdout[-300:]} {p.stderr[-900:]}")
        got[v, "ns"].append(int(p.stdout.split()[1]))
        for e, l in zip(g, [l.split(";") for l in open(tmp + "/out") if l.strip() and l[0] != "#"]):
            if l[0].isdigit():
                got[v, e].append(int(l[0]))
EVENTS = [e for v, e in got if v == "llvm"]
print("COUNT", sys.argv[1], [os.path.getsize(f"{tmp}/{v}0") for v in V])
for e in dict.fromkeys(EVENTS):
    c, l = got["cranelift", e], got["llvm", e]
    print(f"COUNT {e:26}", f"{st.median(c):12.0f} {st.median(l):12.0f} {100 * (st.median(l) / max(st.median(c), 1) - 1):+7.1f}%" if c and l else "not counted")
