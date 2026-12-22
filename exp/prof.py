"""Where one Sightglass core module spends its cycles, per function and per instruction, for each variant
(default: Cranelift and LLVM; VARIANTS is a JSON object of name -> extra environment)."""
import collections, json, os, re, subprocess, sys
E = os.environ
W, OUT, RUNS = E["SIGHTGLASS"] + "/benchmarks/" + sys.argv[1], E["OUT"], int(E.get("RUNS", "300"))
TOOLS = "/usr/lib/llvm-23/bin/"
os.makedirs(OUT, exist_ok=True)
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout)
VARIANTS = json.loads(E.get("VARIANTS", '{"cranelift": {}, "llvm": {"SG_LLVM": "1"}}'))
per, allf = {}, {}
for v, env in VARIANTS.items():
    code, data = f"{OUT}/{v}.cwasm", f"{OUT}/perf.data"
    subprocess.run([E["SGBIN"], W], env={**E, **env, "COMPILE_TO": code}, check=True)
    sec = subprocess.run([TOOLS + "llvm-readelf", "-SW", code], capture_output=True, text=True, check=True).stdout
    addr, off, size = (int(x, 16) for x in re.search(r" \.text\s+PROGBITS\s+(\w+) (\w+) (\w+)", sec).groups())
    hits, total, times = collections.Counter(), 0, []
    for _ in range(RUNS):
        p = subprocess.run(["perf", "record", "-q", *E.get("PERF_EVENT", "-F 20000 -e cycles:u").split(), "-o", data, E["SGBIN"], W],
                           env={**E, **env, "CWASM": code, "SG_BASE": "1"}, capture_output=True, text=True)
        m = re.search(r"BASE (\d+) (\d+)", p.stderr)
        if p.returncode or not m:
            raise SystemExit(f"exit {p.returncode}: {p.stdout[-1000:]} {p.stderr[-2000:]}")
        times.append(int(p.stdout.split()[1]))
        base = int(m[1])
        for x in subprocess.run(["perf", "script", "-i", data, "-F", "ip"], capture_output=True, text=True, check=True).stdout.split():
            total += 1
            o = int(x, 16) - base - off
            if 0 <= o < size:
                hits[o + addr] += 1
    os.remove(data)
    n = sum(hits.values())
    print(f"== {v}: {min(times) / 1e6:.3f} ms, {total} samples, {n} in wasm code")
    asm = subprocess.run([TOOLS + "llvm-objdump", "-d", "--no-show-raw-insn", code], capture_output=True, text=True, check=True).stdout
    funcs, name = collections.defaultdict(list), None
    for l in asm.splitlines():
        if m := re.match(r"^[0-9a-f]+ <(.*)>:$", l):
            name = m[1]
        elif m := re.match(r"^\s*([0-9a-f]+):\s*(.*)$", l):
            funcs[name].append((hits.get(int(m[1], 16), 0), m[1], m[2]))
    allf[v] = funcs
    per[v] = {f: (sum(h[0] for h in funcs[f]) / RUNS, len(funcs[f])) for f in funcs}
    rank = sorted(funcs, key=lambda f: -sum(h[0] for h in funcs[f]))
    for f in rank[:15]:
        c = sum(h[0] for h in funcs[f])
        print(f"{100 * c / n:6.2f}% {c / RUNS:8.2f} samples/run {len(funcs[f]):6} insts  {f}")
    with open(f"{OUT}/{v}.txt", "w") as o:
        for f in rank[:8]:
            o.write(f"\n<{f}>\n" + "".join(f"{100 * h / n:6.2f} {a:>7} {i}\n" for h, a, i in funcs[f]))
if len(per) == 2:
    a, b = per
    print(f"== samples/run and instructions per function, {b} - {a}, largest changes")
    fs = set(per[a]) | set(per[b])
    d = lambda f: per[b].get(f, (0, 0))[0] - per[a].get(f, (0, 0))[0]
    print(f"total {sum(map(d, fs)):+.2f} samples/run")
    for f in sorted(fs, key=lambda f: -abs(d(f)))[:25]:
        (sa, ia), (sb, ib) = per[a].get(f, (0, 0)), per[b].get(f, (0, 0))
        print(f"{d(f):+8.2f} {sa:9.2f} -> {sb:9.2f}  insts {ia:5} -> {ib:5}  {f}")
    for v in per:
        with open(f"{OUT}/{v}-changed.txt", "w") as o:
            for f in sorted(fs, key=lambda f: -abs(d(f)))[:8]:
                o.write(f"\n<{f}>\n" + "".join(f"{h / RUNS:7.2f} {x:>7} {i}\n" for h, x, i in allf[v].get(f, [])))
