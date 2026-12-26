"""Zen 5 counters of a program without (off) and with (on) frame records left out, and on Wasmer if funcs.py ran first."""
import collections, json, os, random, statistics as st, subprocess
E, T, W = os.environ, os.environ["RUNNER_TEMP"], os.environ["SIGHTGLASS"] + "/benchmarks/" + os.environ["PROGRAM"]
RUNS = int(E.get("RUNS", "15"))
raw = lambda e, u: f"cpu/event={e:#x},umask={u:#x}/u"
EVENTS = {
    "cycles": "cycles:u", "instr": "instructions:u", "branches": "branches:u", "br-miss": "branch-misses:u",
    "stlf-fail": raw(0x24, 0x02), "l2btb": raw(0x8B, 0), "decode-redir": raw(0x91, 0), "ret-miss": raw(0xC9, 0),
    "ind-miss": raw(0xCA, 0), "opc-miss": raw(0x28F, 0x04), "opc-all": raw(0x28F, 0x07), "ic-miss": raw(0x18E, 0x18),
    "disp-stall-fe": raw(0x1A0, 0x01), "disp-stall-be": raw(0x1A0, 0x1E),
}
run = {}
for v, on in {"off": "0", "on": "1"}.items():
    code, env = f"{T}/c-{v}.cwasm", {"GREENT_CRANELIFT_LEAF_FRAME": on, "SG_DENSE": "1"}
    subprocess.run([E["SGBIN"], W], env={**E, **env, "COMPILE_TO": code}, check=True, capture_output=True)
    run[v] = [E["SGBIN"], W], {**env, "CWASM": code}
if E.get("WITH_WASMER"):
    for v in ("volatile", "default"):
        run[v] = [E["WASMER"] + "/run", W, f"{T}/{v}.wasmu"], {}
def stat(use, cmd, env):
    out = f"{T}/stat.txt"
    open(out, "w").close()
    p = subprocess.run(["perf", "stat", "-x;", "-o", out, *(a for n in use for a in ("-e", EVENTS[n])), *cmd],
                       env={**E, **env}, capture_output=True, text=True)
    return p, [l.split(";") for l in open(out) if ";" in l]


for n in list(EVENTS):
    p, rows = stat([n], ["true"], {})
    if p.returncode or len(rows) != 1 or not rows[0][0].isdigit():
        print("not counted:", n, p.stderr.strip()[:300].replace("\n", " "), rows)
        del EVENTS[n]
got = collections.defaultdict(list)
names = [n for n in EVENTS if n not in ("cycles", "instr")]
for _ in range(RUNS):
    for v in random.sample(list(run), len(run)):
        cmd, env = run[v]
        for i in range(0, len(names), 3):
            use = ["cycles", "instr", *names[i:i + 3]]
            p, rows = stat(use, cmd, env)
            if p.returncode or len(rows) != len(use):
                raise SystemExit(f"{v}: {p.stderr[-800:]} {rows}")
            for n, r in zip(use, rows):
                if r[0].isdigit():
                    got[n, v].append(int(r[0]))
print("COUNTERS", json.dumps({"p": E["PROGRAM"], "x": {f"{n}|{v}": st.median(x) for (n, v), x in got.items()}}))
print(f"{E['PROGRAM'][:28]:28}", *(f"{v:>10}" for v in run))
for n in EVENTS:
    print(f"{n:28}", *(f"{st.median(got[n, v]) / 1e3:10.1f}" if got[n, v] else f"{'-':>10}" for v in run))
