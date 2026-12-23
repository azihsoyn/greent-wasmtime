"""Sightglass's core modules on greent and on other engines: time between bench.start and bench.end."""
import json, math, os, random, statistics as st, subprocess, tempfile
E, SG = os.environ, os.environ["SIGHTGLASS"] + "/benchmarks/"
SHARD, ROUNDS = int(E.get("SHARD", "1")), int(E.get("ROUNDS", "7"))
JS = os.path.dirname(os.path.abspath(__file__)) + "/run.mjs"
MODEL = subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout
# greent picks the order of instructions for the CPU it runs on; the runner here is told.
CPU = {"SG_CPU": "neoverse_n2"} if "N2" in MODEL else {"SG_CPU": "neoverse_v3"} if "V3" in MODEL else {}
# The same code at other places, different on each runner, to tell what is only due to where the code is.
MOVED = {f"greent moved {s}": (E.get("SGBIN"), {**CPU, "GREENT_CRANELIFT_SHIFT": str(s * 8), "GREENT_CRANELIFT_JITTER": str(SHARD * 1000 + s)}) for s in (1, 2, 3)}
NATIVE = {"greent": (E.get("SGBIN"), CPU), "greent again": (E.get("SGBIN"), CPU), **MOVED, "greent llvm": (E.get("SGBIN"), {"SG_LLVM": "1"}), "wasmtime 51": (E.get("SG51"), {})}
SCRIPT = {"v8": [E.get("NODE"), JS], "v8 turbofan": [E.get("NODE"), "--no-liftoff", "--no-wasm-lazy-compilation", JS], "jsc": [E.get("BUN"), JS]}
NATIVE = {k: v for k, v in NATIVE.items() if v[0]}
WASMER = E.get("WASMER")
# By default Wasmer drops loads and stores whose only effect is a trap, which its documentation says is not fully spec compliant.
WASMERS = {"wasmer llvm": [], "wasmer llvm spec": ["--disable-non-volatile-memops"]} if WASMER else {}
SCRIPT = {k: v for k, v in SCRIPT.items() if v[0]}
V = [*NATIVE, *WASMERS, *SCRIPT]
suite = [l.strip() for l in open(SG + "default.suite") if l.strip() and l[0] != "#"]
suite = [w for w in suite if open(SG + w, "rb").read(8)[6] == 0]
rnd, tmp, cpu = random.Random(SHARD), tempfile.mkdtemp(), subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout
print(cpu, flush=True)


def code(w, v):
    return f"{tmp}/{v.replace(' again', '').replace(' ', '-')}-{suite.index(w)}.cwasm"


def run(w, v):
    if v in NATIVE:
        p = subprocess.run([NATIVE[v][0], SG + w], env={**E, **NATIVE[v][1], "CWASM": code(w, v)}, capture_output=True, text=True)
        o = p.stdout.split()[1:2]
    elif v in WASMERS:
        p = subprocess.run([WASMER + "/run", SG + w, code(w, v)], capture_output=True, text=True)
        o = p.stdout.split()[:1]
    else:
        p = subprocess.run([*SCRIPT[v], SG + w], capture_output=True, text=True)
        o = p.stdout.split()[:1]
    if p.returncode or not o or not o[0].isdigit() or not int(o[0]):
        raise SystemExit(f"{w} {v}: {p.stdout[-300:]} {p.stderr[-300:]}")
    return int(o[0])


print("| time / greent's | " + " | ".join(V[1:]) + " |\n| --- |" + " ---: |" * (len(V) - 1), flush=True)
logs = {v: [] for v in V[1:]}
for w in suite:
    for v, (b, e) in NATIVE.items():
        if "again" not in v:
            subprocess.run([b, SG + w], env={**E, **e, "COMPILE_TO": code(w, v)}, check=True)
    can = list(V)
    for v, options in WASMERS.items():
        if subprocess.run([WASMER + "/bin/wasmer", "compile", "--llvm", *options, SG + w, "-o", code(w, v)], capture_output=True).returncode:
            can.remove(v)
    r = {v: [] for v in can}
    for _ in range(ROUNDS):
        ks = list(can)
        rnd.shuffle(ks)
        for v in ks:
            r[v].append(run(w, v))
    print("RAW", json.dumps({"shard": SHARD, "arch": os.uname().machine, "cpu": cpu.split(":")[-1].strip(), "p": w, "t": r}), flush=True)
    x = {v: min(r[v]) / min(r[V[0]]) for v in can[1:]}
    for v in x:
        logs[v].append(math.log(x[v]))
    print(f"| {w} | " + " | ".join(f"{x[v]:.3f}" if v in x else "-" for v in V[1:]) + " |", flush=True)
print(f"| geometric mean | " + " | ".join(f"{math.exp(st.mean(logs[v])):.3f}" for v in logs) + " |")
