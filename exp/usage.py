"""User time, system time and page faults of Sightglass programs on greent and on Wasmer.
Arguments: core modules. The first one should do nothing, to tell what starting the process costs."""
import collections, os, statistics as st, subprocess, sys
E, SG, RUNS = os.environ, os.environ["SIGHTGLASS"] + "/benchmarks/", int(os.environ.get("RUNS", "60"))
T, W = E["RUNNER_TEMP"], E["WASMER"]
for w in sys.argv[1:]:
    g, m = f"{T}/o.cwasm", f"{T}/o.wasmu"
    subprocess.run([E["SGBIN"], SG + w], env={**E, "COMPILE_TO": g}, check=True)
    subprocess.run([W + "/bin/wasmer", "compile", "--llvm", "--disable-non-volatile-memops", SG + w, "-o", m], check=True, capture_output=True)
    engines = {"greent": ([E["SGBIN"], SG + w], {"CWASM": g}, 1), "wasmer": ([W + "/run", SG + w, m], {}, 0)}
    r = {v: collections.defaultdict(list) for v in engines}
    for _ in range(RUNS):
        for v, (cmd, env, at) in engines.items():
            p = subprocess.Popen(cmd, env={**E, **env}, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
            out = p.stdout.read()
            _, p.returncode, u = os.wait4(p.pid, 0)
            if p.returncode:
                raise SystemExit(f"{v} {w}: exit {p.returncode}")
            for k, x in (("ms", int(out.split()[at]) / 1e6), ("user", u.ru_utime * 1e3), ("system", u.ru_stime * 1e3), ("faults", u.ru_minflt)):
                r[v][k].append(x)
    for v in engines:
        print(f"{w} {v:7}", "  ".join(f"{k} {st.median(x):.2f}" for k, x in r[v].items()), flush=True)
