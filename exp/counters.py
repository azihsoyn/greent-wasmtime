"""Hardware counters of one Sightglass core module between bench.start and bench.end: greent with Cranelift
(8 code layouts), greent with LLVM, and Wasmer. Few events per run, so that none of them is multiplexed."""
import os, random, statistics as st, subprocess, sys, tempfile
E = os.environ
W, ROUNDS = E["SIGHTGLASS"] + "/benchmarks/" + sys.argv[1], int(E.get("ROUNDS", "7"))
tmp, rnd = tempfile.mkdtemp(), random.Random(1)
# Arm's common event numbers, not perf's names, which depend on its version.
EV = {
    "cycles": 0x11, "inst_retired": 0x08, "inst_spec": 0x1B, "op_retired": 0x3A, "op_spec": 0x3B,
    "br_retired": 0x21, "br_mis_pred_retired": 0x22, "br_pred": 0x12, "br_mis_pred": 0x10,
    "br_indirect_spec": 0x7A, "br_return_spec": 0x79, "br_immed_spec": 0x78,
    "stall_frontend": 0x23, "stall_backend": 0x24, "stall_backend_mem": 0x4005,
    "stall_slot": 0x3F, "stall_slot_frontend": 0x3E, "stall_slot_backend": 0x3D,
    "l1i_cache": 0x14, "l1i_cache_refill": 0x01, "l1i_tlb_refill": 0x02,
    "l1d_cache": 0x04, "l1d_cache_refill": 0x03, "l1d_tlb_refill": 0x05,
    "ld_spec": 0x70, "st_spec": 0x71, "dp_spec": 0x73, "ase_spec": 0x74, "unaligned_ldst_spec": 0x6A, "mem_access": 0x13,
}
rest = [e for e in EV if e not in ("cycles", "inst_retired")]
GROUPS = [["cycles", "inst_retired", *rest[i:i + 2]] for i in range(0, len(rest), 2)]
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout)

ctl, ack = tmp + "/ctl", tmp + "/ack"
os.mkfifo(ctl), os.mkfifo(ack)
runs = {}
for s in range(8):
    runs[f"cranelift {s}"] = ([E["SGBIN"], W], {"CWASM": f"{tmp}/c{s}"})
    subprocess.run([E["SGBIN"], W], check=True, env={**E, "COMPILE_TO": f"{tmp}/c{s}", "GREENT_CRANELIFT_SHIFT": str(s * 4), "GREENT_CRANELIFT_JITTER": str(s + 1)})
runs["llvm"] = ([E["SGBIN"], W], {"CWASM": tmp + "/llvm", "SG_LLVM": "1"})
subprocess.run([E["SGBIN"], W], check=True, env={**E, "COMPILE_TO": tmp + "/llvm", "SG_LLVM": "1"})
runs["wasmer"] = ([E["WASMER"] + "/run", W, tmp + "/wasmer"], {})
subprocess.run([E["WASMER"] + "/bin/wasmer", "compile", "--llvm", "--disable-non-volatile-memops", W, "-o", tmp + "/wasmer"], check=True)

got = {(v, e): [] for v in runs for e in [*EV, "ns"]}
bad = set()
for _ in range(ROUNDS):
    for v, g in rnd.sample([(v, g) for v in runs for g in GROUPS], len(runs) * len(GROUPS)):
        cmd, env = runs[v]
        spec = "{" + ",".join(f"r{EV[e]:x}:u" for e in g) + "}"
        p = subprocess.run(["perf", "stat", "-x", ";", "-o", tmp + "/out", "-D", "-1", "--control", f"fifo:{ctl},{ack}", "-e", spec, *cmd],
                           env={**E, **env, "PERF_CTL": ctl, "PERF_ACK": ack}, capture_output=True, text=True, timeout=120)
        o = p.stdout.split()
        ns = o[0] if v == "wasmer" and o else o[1] if len(o) > 1 else ""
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
cl = [v for v in runs if v[0] == "c"]
print("| per run, median | cranelift (mean of 8 layouts) | min to max | llvm | wasmer | cranelift / llvm | cranelift / wasmer |\n| --- |" + " ---: |" * 6)
for e in ["ns", *EV]:
    if not all((v, e) in med for v in runs):
        continue
    c, l, w = [med[v, e] for v in cl], med["llvm", e], med["wasmer", e]
    r = lambda x: f"{st.mean(c) / x:.3f}" if x else "-"
    print(f"| {e} | {st.mean(c):.0f} | {min(c):.0f} to {max(c):.0f} | {l:.0f} | {w:.0f} | {r(l)} | {r(w)} |")
print("\n| | " + " | ".join(runs) + " |\n| --- |" + " ---: |" * len(runs))
for v, f in (("IPC", lambda v: med[v, "inst_retired"] / med[v, "cycles"]), ("ns", lambda v: med[v, "ns"]), ("GHz", lambda v: med[v, "cycles"] / med[v, "ns"])):
    print(f"| {v} | " + " | ".join(f"{f(x):.3f}" for x in runs) + " |")
