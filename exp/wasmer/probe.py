"""Wasmer with LLVM: the default options against --disable-non-volatile-memops, and the code it makes."""
import os, random, subprocess
SG, W, T = os.environ["SIGHTGLASS"] + "/benchmarks/", os.environ["WASMER"], os.environ["RUNNER_TEMP"]
OPT = {"default": [], "volatile": ["--disable-non-volatile-memops"], "no m0": ["--disable-m0-pass-param-opt"]}
suite = [l.strip() for l in open(SG + "default.suite") if l.strip() and l[0] != "#"]
suite = [w for w in suite if not open(SG + w, "rb").read(8)[6] and "splay" not in w]
code = lambda w, v: f"{T}/{suite.index(w)}-{v.replace(' ', '-')}.wasmu"
for w in suite:
    for v, o in OPT.items():
        subprocess.run([W + "/bin/wasmer", "compile", "--llvm", *o, SG + w, "-o", code(w, v)], check=True, capture_output=True)
    if any(k in w for k in ("richards", "sieve", "hex-simd", "intgemm", "switch")):
        d = f"{T}/asm/{w.replace('/', '-')}"
        os.makedirs(d)
        subprocess.run([W + "/bin/wasmer", "compile", "--llvm", "--compiler-debug-dir", d, SG + w, "-o", T + "/x.wasmu"], check=True, capture_output=True)
        subprocess.run(f"find {d} -name '*.o' -delete -o -name '*.preopt.ll' -delete", shell=True)
rnd = random.Random(1)
print("| ms | " + " | ".join(OPT) + " |\n| --- | ---: | ---: | ---: |")
for w in suite:
    r = {v: [] for v in OPT}
    for _ in range(7):
        ks = list(OPT)
        rnd.shuffle(ks)
        for v in ks:
            r[v].append(int(subprocess.run([W + "/run", SG + w, code(w, v)], capture_output=True, text=True, check=True).stdout.split()[0]))
    print(f"| {w} | " + " | ".join(f"{min(r[v]) / 1e6:.3f}" for v in OPT) + " |", flush=True)
