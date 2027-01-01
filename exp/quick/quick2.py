# First runs on code compiled without inlining, continued in the usual code once that is compiled
# (GREENT_X_QUICK=<ms to wait before compiling it>; src.patch, vendor.patch). arm64 only.
import glob, os, random, statistics as st, subprocess, time, concurrent.futures as cf
H = os.path.dirname(os.path.abspath(__file__))
G, TSC, TESTS, T = (os.environ[k] for k in ('GREENT', 'TSC', 'TESTS', 'RUNNER_TEMP'))
N = os.cpu_count()
print('CPU', next((l.split(':', 1)[1].strip() for l in open('/proc/cpuinfo') if l.startswith(('CPU part', 'model name'))), '?'), N, flush=True)
def build(src, name):
    subprocess.run([TSC, src, '-o', f'{T}/{name}.wasm'], check=True, stderr=subprocess.DEVNULL)
Q = {'GREENT_X_QUICK': '0'}
M = {'now': {}, 'noinl': {'GREENT_INLINING_GC': 'false'}, 'q0': Q,
     **{f'once{n}': {**Q, 'GREENT_X_ONCE': '1', 'GREENT_X_ONCE_MAX': str(n)} for n in (600, 200, 60)},
     'esc200': {**Q, 'GREENT_X_ONCE': 'escaping', 'GREENT_X_ONCE_MAX': '200'}}
P = {n: f'{TESTS}/{n}.ts' for n in ('ts-flow-323', 'ts-flow-345', 'ts-flow-320', 'threads-program-67', 'ts-flow-100', 'objects')}
P |= {n: f'{H}/../owngc/{n}.ts' for n in ('trees', 'records', 'strings', 'plain1000000')}
P |= {n: f'{H}/{n}.ts' for n in ('work', 'work8', 'top')}
for n, f in P.items(): build(f, n)
def run(n, env, workers='1'):
    t = time.perf_counter()
    p = subprocess.Popen([G, '--workers', workers, f'{T}/{n}.wasm'], stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                         env={**os.environ, 'GREENT_CACHE': 'false', **env})
    out, err = p.stdout.read(), p.stderr.read(); _, s, u = os.wait4(p.pid, 0)
    return (time.perf_counter() - t) * 1e3, (u.ru_utime + u.ru_stime) * 1e3, u.ru_maxrss / 1024, out, s, err
r = {}
for _ in range(7):
    jobs = [(n, m) for n in P for m in M]; random.shuffle(jobs)
    for n, m in jobs:
        x = run(n, M[m]); assert x[4] == 0, (n, m, x[5][-500:])
        r.setdefault((n, m), []).append(x)
for i, title in enumerate(('WALL', 'CPU_MS', 'RSS_MB')):
    for n in P: print(title, n, *(f'{m}={st.median(x[i] for x in r[n, m]):.1f}' for m in M), flush=True)
# Every test program, switched at a random moment.
names = [os.path.basename(f)[:-3] for f in sorted(glob.glob(f'{TESTS}/*.ts')) if os.path.exists(f[:-3] + '.out')]
def one(n):
    try: build(f'{TESTS}/{n}.ts', n)
    except subprocess.CalledProcessError: return n, ['not compiled'], 0, 0
    sw, bad, control = 0, [], 0
    for w in ('1', '4'):
        us = int(10 ** random.uniform(0, 4.5))
        g = {'GREENT_GC_YOUNG': '262144'} if random.random() < .5 else {}
        want = open(f'{TESTS}/{n}.out', 'rb').read()
        x = run(n, {'GREENT_X_QUICK': f'pre:{us}', 'GREENT_X_VERBOSE': '1', 'GREENT_X_ONCE': '1', 'GREENT_X_ONCE_MAX': '200', 'RAYON_NUM_THREADS': '1', **g}, w); sw += b'running at' in x[5]
        if x[4] or x[3] != want: bad.append(f'{us} us, {w} workers, {g}: {x[4]} {x[5][-300:]}')
        # The same without a switch.
        x = run(n, {'RAYON_NUM_THREADS': '1', **g}, w)
        if x[4] or x[3] != want: control += 1; bad.append(f'CONTROL {w} workers, {g}: {x[4]} {x[5][-300:]}')
    return n, bad, sw, control
with cf.ThreadPoolExecutor(N) as x: q = list(x.map(one, names))
print('STRESS programs', len(q), 'switched runs', sum(a[2] for a in q), 'bad', sum(len(a[1]) for a in q), 'of them without the switch', sum(a[3] for a in q))
for a in q:
    for b in a[1]: print('BAD', a[0], b)
