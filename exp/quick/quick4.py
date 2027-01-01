# Large programs that also compute for long: GREENT_QUICK_START=false/true (src.patch, vendor.patch).
import os, random, re, statistics as st, subprocess, time
H = os.path.dirname(os.path.abspath(__file__))
G, TSC, T = (os.environ[k] for k in ('GREENT', 'TSC', 'RUNNER_TEMP'))
print('CPU', next((l.split(':', 1)[1].strip() for l in open('/proc/cpuinfo') if l.startswith(('CPU part', 'model name'))), '?'), os.cpu_count(), flush=True)
P = ('bighot', 'bigtop', 'big345', 'k', 'threads')
for n in P: subprocess.run([TSC, f'{H}/{n}.ts', '-o', f'{T}/{n}.wasm'], check=True, stderr=subprocess.DEVNULL)
M = {'now': {'GREENT_QUICK_START': 'false'}, 'noinl': {'GREENT_INLINING_GC': 'false'},
     **{f't{t}n{n}': {'GREENT_X_BG': f'{t},{n}'} for t, n in ((4, 0), (4, 19), (3, 0), (2, 0), (2, 19), (1, 0), (1, 19))}}
r, k = {}, {}
for _ in range(9):
    jobs = [(n, m) for n in P for m in M]; random.shuffle(jobs)
    for n, m in jobs:
        t = time.perf_counter()
        p = subprocess.Popen([G, *(() if n == 'threads' else ('--workers', '1')), f'{T}/{n}.wasm'], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env={**os.environ, 'GREENT_CACHE': 'false', **M[m]})
        out = p.stdout.read().decode(); _, s, u = os.wait4(p.pid, 0); assert s == 0, (n, m)
        r.setdefault((n, m), []).append(((time.perf_counter() - t) * 1e3, (u.ru_utime + u.ru_stime) * 1e3, u.ru_maxrss / 1024))
        for a, v in re.findall(r'^R (\w+) ([\d.]+)', out, re.M) if n == 'k' else (): k.setdefault((a, m), []).append(float(v))
for i, title in enumerate(('WALL', 'CPU_MS', 'RSS_MB')):
    for n in P: print(title, n, *(f'{m}={st.median(x[i] for x in r[n, m]):.1f}' for m in M), flush=True)
for a in dict.fromkeys(a for a, _ in k): print('KERNEL', a, *(f'{m}={st.median(k[a, m]):.3f}' for m in M))
