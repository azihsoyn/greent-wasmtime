# First-run time and speed of programs with GC types, for limits of what Cranelift inlines
# (GREENT_X_CALLEE: outside loops, GREENT_X_LOOP: in loops; proto.patch). Each mode's output must be the same.
import os, random, statistics as st, subprocess, sys, time, math
H = os.path.dirname(os.path.abspath(__file__))
G, TSC, TESTS = os.environ['GREENT'], os.environ['TSC'], os.environ['TESTS']
T = os.environ.get('RUNNER_TEMP', '/tmp')
MODES = {'on': {}, **{k: {'GREENT_X_CALLEE': k, 'GREENT_X_LOOP': '99999'} for k in ('200', '400', '600')},
         'off': {'GREENT_INLINING_GC': 'false'}}
FIRST = ['ts-flow-323', 'ts-flow-345', 'ts-flow-320', 'threads-program-67', 'threads-program-72', 'ts-flow-100', 'objects']
def build(src, name):
    out = f'{T}/{name}.wasm'
    subprocess.run([TSC, src, '-o', out], check=True)
    return out
first = {n: build(f'{TESTS}/{n}.ts', n) for n in FIRST}
speed = {n: build(f'{H}/{n}.ts', n) for n in ('k', 'richards')}
cpu = next((l.split(':', 1)[1].strip() for l in open('/proc/cpuinfo') if l.startswith(('model name', 'CPU part'))), '?')
print('CPU', cpu, os.cpu_count(), flush=True)
def run(wasm, mode):
    t = time.perf_counter()
    p = subprocess.Popen([G, '--workers', '1', wasm], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                         env={**os.environ, 'GREENT_CACHE': 'false', **MODES[mode]})
    out = p.stdout.read(); _, s, u = os.wait4(p.pid, 0)
    return time.perf_counter() - t, u.ru_utime + u.ru_stime, u.ru_maxrss / 1024, out.decode(), s
wall, cput, rss, sp, seen = {}, {}, {}, {}, {}
def check(key, v):
    if seen.setdefault(key, v) != v: print('WRONG', key); sys.exit(1)
for r in range(5):
    jobs = [(n, m) for n in FIRST for m in MODES]; random.shuffle(jobs)
    for n, m in jobs:
        w, c, k, out, s = run(first[n], m)
        check(n, (out, s))
        for d, v in ((wall, w * 1e3), (cput, c * 1e3), (rss, k)): d.setdefault((n, m), []).append(v)
for r in range(5):
    jobs = [(n, m) for n in speed for m in MODES]; random.shuffle(jobs)
    for n, m in jobs:
        for l in run(speed[n], m)[3].splitlines():
            _, name, us, res = l.split(); check(name, res); sp.setdefault((name, m), []).append(float(us))
for title, d in (('WALL', wall), ('CPU_MS', cput), ('RSS_MB', rss), ('SPEED', sp)):
    for n in dict.fromkeys(n for n, _ in d):
        print(title, n, *(f'{m}={st.median(d[n, m]):.3f}' for m in MODES))
