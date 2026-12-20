"""Compiles and runs each core module of the suite once on Wasmer with LLVM."""
import os, subprocess
SG, W, T = os.environ["SIGHTGLASS"] + "/benchmarks/", os.environ["WASMER"], os.environ["RUNNER_TEMP"]
for w in [l.strip() for l in open(SG + "default.suite") if l.strip() and l[0] != "#"]:
    if open(SG + w, "rb").read(8)[6]:
        continue
    o = T + "/probe.wasmu"
    if os.path.exists(o):
        os.remove(o)
    c = subprocess.run([W + "/bin/wasmer", "compile", "--llvm", SG + w, "-o", o], capture_output=True, text=True)
    print(w, "compile", c.returncode, "" if not c.returncode else (c.stdout + c.stderr)[-400:].replace("\n", " "), flush=True)
    if c.returncode:
        continue
    for a in (".", "/"):
        p = subprocess.run([W + "/run", SG + w, o], env={**os.environ, "ALIAS": a}, capture_output=True, text=True, timeout=300)
        print("   alias", a, p.returncode, p.stdout[-200:].strip(), p.stderr[-300:].replace("\n", " "), flush=True)
