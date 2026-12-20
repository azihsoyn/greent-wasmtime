"""Wasmer with LLVM: the default options against --disable-non-volatile-memops, and the code it makes."""
import os, random, subprocess
SG, W, T = os.environ["SIGHTGLASS"] + "/benchmarks/", os.environ["WASMER"], os.environ["RUNNER_TEMP"]
OPT = {"default": [], "volatile": ["--disable-non-volatile-memops"], "no m0": ["--disable-m0-pass-param-opt"]}
suite = [l.strip() for l in open(SG + "default.suite") if l.strip() and l[0] != "#"]
suite = [w for w in suite if not open(SG + w, "rb").read(8)[6] and "splay" not in w]
code = lambda w, v: f"{T}/{suite.index(w)}-{v.replace(' ', '-')}.wasmu"
for w in suite:
    if any(k in w for k in ("richards", "sieve", "switch")):
        d = f"{T}/asm/{w.replace('/', '-')}"
        os.makedirs(d)
        subprocess.run([W + "/bin/wasmer", "compile", "--llvm", "--compiler-debug-dir", d, SG + w, "-o", T + "/x.wasmu"], check=True, capture_output=True)
subprocess.run(f"tar cf {T}/asm.tar -C {T} asm", shell=True, check=True)
