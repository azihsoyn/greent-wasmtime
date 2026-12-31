"""Kilocycles of each function of a program, on greent and on Wasmer's LLVM code (after probe.py)."""
import collections, glob, json, os, random, re, statistics as st, subprocess
E, T, W = os.environ, os.environ["RUNNER_TEMP"], os.environ["SIGHTGLASS"] + "/benchmarks/" + os.environ["PROGRAM"]
RUNS, B, data = int(E.get("RUNS", "300")), "/usr/lib/llvm-23/bin/", T + "/perf.data"
out = lambda *c: subprocess.run(c, capture_output=True, text=True, check=True).stdout
# Go names have dots, stars and parentheses, and Wasmer changes some in its file names.
short = lambda n: "f" + m[1] + re.sub(r"[^A-Za-z0-9]", "", m[2])[:40] if (m := re.match(r"wasm\[0\]::function\[(\d+)\](.*)", n)) else re.sub(r"[^A-Za-z0-9]", "", re.sub(r"\.o$", "", re.sub(r".*::", "", n)))
run, funcs, sizes = {}, {}, {}
# FIRST and SECOND: the switches of the two sides, "VAR=VALUE,...".
ENV = lambda n, d: dict(x.split("=", 1) for x in E.get(n, d).split(",") if x)
# Without counters in the virtual machine: time, so "kcycles" are microseconds.
EVENT, PERIOD = ("cycles:u", 400009) if not subprocess.run(["perf", "record", "-q", "-c", "400009", "-e", "cycles:u", "-o", data, "true"], capture_output=True).returncode else ("cpu-clock:u", 100003)
print("event", EVENT)
for v, on in {"off": ENV("FIRST", ""), "ollvm": ENV("SECOND", "SG_LLVM=1")}.items():
    code = f"{T}/{v}.cwasm"
    env = {**on, "SG_DENSE": "1", **({"SG_CPU": "neoverse_n2"} if "Neoverse-N2" in out("lscpu") else {})}
    subprocess.run([E["SGBIN"], W], env={**E, **env, "COMPILE_TO": code}, check=True, capture_output=True)
    addr, off, size = (int(x, 16) for x in re.search(r" \.text\s+PROGBITS\s+(\w+) (\w+) (\w+)", out(B + "llvm-readelf", "-SW", code)).groups())
    marks = [(int(a, 16) - addr + off, short(n)) for a, n in re.findall(r"^([0-9a-f]+) <(.*)>:$", out(B + "llvm-objdump", "-d", code), re.M)]
    sizes[v] = off + size
    run[v], funcs[v] = ([E["SGBIN"], W], {**env, "CWASM": code, "SG_BASE": "1"}), marks
for v in ("volatile", "default") if "WASMER_TOO" in E else ():
    dump = f"{T}/{v}.text"
    run[v], funcs[v] = ([E["WASMER"] + "/run", W, f"{T}/{v}.wasmu"], {"TEXT_DUMP": dump}), None
hits = {v: collections.Counter() for v in run}
times = {v: [] for v in run}


def marks(v):
    """Where the functions start in the dumped code: their bytes are those of the object files."""
    text, found = open(f"{T}/{v}.text", "rb").read(), []
    for o in glob.glob(f"{T}/asm/{v}/**/*.o", recursive=True):
        m = re.search(r"wasmer_function\s+PROGBITS\s+\w+ (\w+) (\w+)", out(B + "llvm-readelf", "-SW", o))
        if not m:
            continue
        b = open(o, "rb").read()[int(m[1], 16):][:int(m[2], 16)]
        # The longest piece without a relocation.
        r = [int(x, 16) for x in re.findall(r"^([0-9a-f]{16}) ", out(B + "llvm-readelf", "-rW", o).split(".rela.eh_frame")[0], re.M)]
        cuts = [0, *(c for x in sorted(r) for c in (max(x - 4, 0), x + 8)), len(b)]
        n, k = max((cuts[i + 1] - cuts[i], cuts[i]) for i in range(0, len(cuts), 2))
        at = text.find(b[k:k + n]) - k if n >= 32 else -1
        if at >= 0:
            found.append((at, os.path.basename(o)))
    print(v, len(found), "functions found", len(text), "bytes")
    return sorted(found)


for i in range(RUNS):
    for v in random.sample(list(run), len(run)):
        cmd, env = run[v]
        p = subprocess.run(["perf", "record", "-q", "-c", str(PERIOD), "-e", EVENT, "-o", data, *cmd], env={**E, **env}, capture_output=True, text=True)
        if p.returncode:
            raise SystemExit(f"{v}: {p.stdout[-500:]} {p.stderr[-1500:]}")
        times[v].append(int(p.stdout.split()[1 if "o" == v[0] else 0]))
        if funcs[v] is None:
            funcs[v] = marks(v)
        if v[0] == "o":
            maps = [(int(re.search(r"BASE (\d+)", p.stderr)[1]), sizes[v], 0)]
        else:
            maps, at = [], 0
            for a, n in re.findall(r"TEXT (\d+) (\d+)", p.stderr):
                maps.append((int(a), int(n), at))
                at += int(n)
        for ip in map(lambda x: int(x, 16), out("perf", "script", "-i", data, "-F", "ip").split()):
            for a, n, at in maps:
                if a <= ip < a + n:
                    hits[v][ip - a + at] += 1
res = {}
for v in run:
    f, c = funcs[v], collections.Counter()
    for o, n in hits[v].items():
        name = None
        for a, k in f:
            if a > o:
                break
            name = k
        c[short(name) if name else "?"] += n * PERIOD / RUNS / 1e3
    res[v] = c
    print(v, f"{st.median(times[v]) / 1e6:.3f} ms, {sum(c.values()):.0f} kcycles")
cpu = re.search(r"Model name:\s*(.*)", out("lscpu"))[1]
print("RAW", json.dumps({"cpu": cpu, "k": {v: dict(res[v].most_common(24)) for v in res}}))
print(f"{'':34}", *(f"{v:>9}" for v in run))
for n, _ in (res["off"] + res.get("default", res["ollvm"])).most_common(22):
    print(f"{n[:34]:34}", *(f"{res[v][n]:9.1f}" for v in run))
# Where the hottest functions spend theirs, per instruction.
for v, code in {"off": f"{T}/off.cwasm", "ollvm": f"{T}/ollvm.cwasm", "default": None, "volatile": None}.items():
    if v not in res:
        continue
    for f, _ in res[v].most_common(8):
        if code:
            sym = [n for n in re.findall(r"^[0-9a-f]+ <(.*)>:$", out(B + "llvm-objdump", "-d", code), re.M) if short(n) == f]
            if not sym:
                continue
            asm, at = re.search(r"^[0-9a-f]+ <" + re.escape(sym[0]) + r">:\n((?:.+\n)*)", out(B + "llvm-objdump", "-d", "--no-show-raw-insn", code), re.M)[1], addr - off
        else:
            hit = [(a, n) for a, n in funcs[v] if short(n) == f]
            if not hit:
                continue
            o = glob.glob(f"{T}/asm/{v}/**/" + glob.escape(hit[0][1]), recursive=True)[0]
            asm, at = out(B + "llvm-objdump", "-D", "--no-show-raw-insn", "-j", "__TEXT,wasmer_function", o), -hit[0][0]
        with open(f"{T}/prof/{v}-{f or 'x'}.txt", "w") as w:
            for a, i in re.findall(r"^\s*([0-9a-f]+):\s*(.*)$", asm, re.M):
                w.write(f"{hits[v][int(a, 16) - at] * PERIOD / RUNS / 1e3:7.2f} {a:>6} {i}\n")
