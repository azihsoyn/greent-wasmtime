"""Sightglass on greent main and on Wasmer's LLVM code, spec-compliant and by default."""
import json, os, random, statistics as st, subprocess, tempfile
E, G, SG, W = os.environ, os.environ["SGBIN"], os.environ["SIGHTGLASS"] + "/benchmarks/", os.environ["WASMER"]
MODEL = subprocess.run("lscpu | grep 'Model name'; uname -r; cat /sys/kernel/mm/transparent_hugepage/enabled", shell=True, capture_output=True, text=True).stdout
CPU = {"SG_CPU": "neoverse_n2"} if "N2" in MODEL else {"SG_CPU": "neoverse_v3"} if "V3" in MODEL else {}
D = {"SG_DENSE": "1"}
O = {"GREENT_CRANELIFT_LEAF_FRAME": "0"}
V = {"off": {**D, **O}, "off again": {**D, **O}, "on": D, "nops": {**D, "GREENT_CRANELIFT_LEAF_FRAME": "2"}}
ROUNDS, rnd, tmp = int(E.get("ROUNDS", "60")), random.Random(int(E.get("SHARD", "1"))), tempfile.mkdtemp()
q = lambda x: sorted(x)[len(x) // 10]
print(MODEL)


def once(cmd, env):
    p = subprocess.Popen(cmd, env={**E, **CPU, **env}, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    o = p.stdout.read()
    _, p.returncode, u = os.wait4(p.pid, 0)
    return p.returncode, o, u.ru_minflt, u.ru_maxrss, u.ru_utime + u.ru_stime


PROGRAMS = ["wat-bytecode-interp/", "rust-protobuf/", "gcc-loops/", "hashset/", "richards/", "dotnet-raytracer/", "tinygo-regex", "cm-online-stats/", "siphash", "ocaml-raytrace/", "rust-wasmprinter/"]
for w in [l.strip() for l in open(SG + "default.suite") if l[0] != "#" and "kotlin" not in l and any(n in l for n in PROGRAMS)]:
    code, m = tmp + "/code", tmp + "/code.wasmu"
    runs = {}
    for v in V:
        c = code + v.replace(" ", "-")
        subprocess.run([G, SG + w], env={**E, **CPU, **V[v], "COMPILE_TO": c}, capture_output=True, check=True)
        runs[v] = ([G, SG + w], {**V[v], "CWASM": c}, 1)
    for name, flags in ({"wasmer": ["--disable-non-volatile-memops"], "wasmer default": []} if False else {}).items():
        n = m.replace("code", name.replace(" ", "-"))
        run = ([W + "/run", SG + w, n], {}, 0)
        if not subprocess.run([W + "/bin/wasmer", "compile", "--llvm", *flags, SG + w, "-o", n], capture_output=True).returncode:
            status, o, *_ = once(*run[:2])
            if not status and o.split() and o.split()[0].isdigit() and int(o.split()[0]):
                runs[name] = run
    r = {v: [] for v in runs}
    for _ in range(ROUNDS):
        for v in rnd.sample(list(runs), len(runs)):
            cmd, env, at = runs[v]
            status, o, faults, rss, _ = once(cmd, env)
            if status or not int(o.split()[at]):
                raise SystemExit(f"{w} {v}: {status} {o[-300:]}")
            r[v].append((int(o.split()[at]), faults, rss))
    x = {v: (q([a for a, _, _ in l]), st.median(b for _, b, _ in l), st.median(c for _, _, c in l)) for v, l in r.items()}
    print("RAW", json.dumps({"cpu": MODEL.split(":")[1].split("\n")[0].strip(), "p": w, "x": x}), flush=True)
    print(f"{w[:34]:34} {x['off'][0] / 1e6:8.2f} ms", " ".join(f"{v} {x[v][0] / x['off'][0]:.3f}" for v in list(x)[1:]), flush=True)
