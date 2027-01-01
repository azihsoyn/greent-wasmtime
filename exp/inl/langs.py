# Running time of Sightglass's GC programs (other languages than TypeScript) with and without the limit.
import os, random, re, statistics as st, subprocess, sys
B, G, T = os.environ['BENCH'], os.environ['SGUP'], os.environ['RUNNER_TEMP']
P = ['dart-deltablue', 'hoot-earley-boyer', 'java-navier-stokes', 'kotlin-richards', 'ocaml-raytrace', 'splay']
cpu = next((l.split(':', 1)[1].strip() for l in open('/proc/cpuinfo') if l.startswith(('model name', 'CPU part'))), '?')
print('CPU', cpu, flush=True)
E = {**os.environ, 'SG_DENSE': '1', 'SG_INLINE': '1'}
for p in P:
    for m in ('0', '600'):
        subprocess.run([G, f'{B}/{p}/{p}.wasm'], env={**E, 'GREENT_CRANELIFT_INLINE_MAX': m, 'COMPILE_TO': f'{T}/{p}.{m}'}, check=True)
r = {}
for _ in range(15):
    jobs = [(p, m) for p in P for m in ('0', '600')]; random.shuffle(jobs)
    for p, m in jobs:
        o = subprocess.run([G, f'{B}/{p}/{p}.wasm'], env={**E, 'CWASM': f'{T}/{p}.{m}'}, capture_output=True, text=True, check=True).stdout
        v = o.split(); assert float(v[1]) > 0, o
        r.setdefault((p, m), []).append(float(v[1]))
for p in P:
    a, b = r[p, '0'], r[p, '600']
    print('LANG', p, f'median={st.median(b) / st.median(a):.3f} min={min(b) / min(a):.3f} spread={(max(a) - min(a)) / min(a):.3f}')
