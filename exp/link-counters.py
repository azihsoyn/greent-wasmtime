"""Hardware counters of one Sightglass core module between bench.start and bench.end, for two VARIANTS
(JSON, name -> environment) over 4 code layouts. Few events per run, so that none of them is multiplexed."""
import json, os, random, statistics as st, subprocess, sys, tempfile
E = os.environ
W, ROUNDS = E["SIGHTGLASS"] + "/benchmarks/" + sys.argv[1], int(E.get("ROUNDS", "7"))
tmp, rnd = tempfile.mkdtemp(), random.Random(1)
# Arm's common event numbers, not perf's names, which depend on its version.
# The GitHub runners count only these; the others, such as the stall slots, stay 0.
EV = {
    "cycles": 0x11, "inst_retired": 0x08, "inst_spec": 0x1B, "op_retired": 0x3A, "op_spec": 0x3B,
    "br_retired": 0x21, "br_mis_pred_retired": 0x22, "stall_frontend": 0x23, "stall_backend": 0x24,
    "l1d_cache": 0x04, "l1d_cache_refill": 0x03, "l2d_cache_refill": 0x17, "l1i_cache_refill": 0x01,
}
rest = [e for e in EV if e not in ("cycles", "inst_retired")]
GROUPS = [["cycles", "inst_retired", *rest[i:i + 2]] for i in range(0, len(rest), 2)]
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout)

ctl, ack = tmp + "/ctl", tmp + "/ack"
os.mkfifo(ctl), os.mkfifo(ack)
runs = {}
V = json.loads(E["VARIANTS"])
for v, env in V.items():
    for s in range(4):
        runs[f"{v} {s}"] = ([E["SGBIN"], W], {"CWASM": f"{tmp}/{v}{s}"})
        subprocess.run([E["SGBIN"], W], check=True, env={**E, **env, "COMPILE_TO": f"{tmp}/{v}{s}", **({"GREENT_CRANELIFT_SHIFT": str(s * 8), "GREENT_CRANELIFT_JITTER": str(s + 1)} if s else {})})

got = {(v, e): [] for v in runs for e in [*EV, "ns"]}
bad = set()
for _ in range(ROUNDS):
    for v, g in rnd.sample([(v, g) for v in runs for g in GROUPS], len(runs) * len(GROUPS)):
        cmd, env = runs[v]
        spec = "{" + ",".join(f"r{EV[e]:x}:u" for e in g) + "}"
        p = subprocess.run(["perf", "stat", "-x", ";", "-o", tmp + "/out", "-D", "-1", "--control", f"fifo:{ctl},{ack}", "-e", spec, *cmd],
                           env={**E, **env, "PERF_CTL": ctl, "PERF_ACK": ack}, capture_output=True, text=True, timeout=120)
        o = p.stdout.split()
        ns = o[1] if len(o) > 1 else ""
        if p.returncode or not ns.isdigit() or not int(ns):
            raise SystemExit(f"{v} {g}: exit {p.returncode} {p.stdout[-500:]} {p.stderr[-1500:]}")
        lines = [l.split(";") for l in open(tmp + "/out") if l.strip() and l[0] != "#"]
        if len(lines) != len(g):
            raise SystemExit(f"{v} {g}: {lines}")
        got[v, "ns"].append(int(ns))
        for e, l in zip(g, lines):
            if l[0].isdigit() and float(l[4].replace(",", ".")) > 99:
                got[v, e].append(int(l[0]))
            else:
                bad.add((e, l[0], l[4]))
if bad:
    print("not counted:", sorted(bad))

med = {k: st.median(x) for k, x in got.items() if x}
print("| per run, median | " + " | ".join(f"{v} (mean of 4 layouts)" for v in V) + " | change |\n| --- |" + " ---: |" * (len(V) + 1))
for e in ["ns", *EV]:
    if all((v, e) in med for v in runs):
        x, y = (st.mean(med[f"{v} {s}", e] for s in range(4)) for v in V)
        print(f"| {e} | {x:.0f} | {y:.0f} | {(y / x - 1) * 100 if x else 0:+.2f}% |")
print("\n| | " + " | ".join(runs) + " |\n| --- |" + " ---: |" * len(runs))
for v, f in (("IPC", lambda v: med[v, "inst_retired"] / med[v, "cycles"]), ("ns", lambda v: med[v, "ns"]), ("GHz", lambda v: med[v, "cycles"] / med[v, "ns"])):
    print(f"| {v} | " + " | ".join(f"{f(x):.3f}" for x in runs) + " |")
