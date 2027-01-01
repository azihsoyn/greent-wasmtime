"""Running time of Sightglass, of Ayu's SHA-256 and of kernels in TypeScript, without the two changes ("off", twice),
with each and with both; then the time Cranelift takes."""
import os, random, statistics as st, subprocess, tempfile, time
E, G, B, GR, TSC = os.environ, os.environ['SGUP'], os.environ['BENCH'] + '/', os.environ['GREENT'], os.environ['TSC']
H = os.path.dirname(os.path.abspath(__file__))
INFO = subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout
CPU = {'SG_CPU': 'neoverse_n2'} if 'N2' in INFO else {'SG_CPU': 'neoverse_v3'} if 'V3' in INFO else {}
L, P = 'GREENT_CRANELIFT_LOW_BITS', 'GREENT_CRANELIFT_KEEP_PLACE'
V = {'off': {L: '0', P: '0'}, 'off2': {L: '0', P: '0'}, 'low': {P: '0'}, 'place': {L: '0'}, 'both': {}}
rnd, tmp, start = random.Random(int(E['SHARD'])), tempfile.mkdtemp(), time.time()
q = lambda x: sorted(x)[len(x) // 10]
print('CPU', INFO.split(':')[1].strip(), flush=True)
def show(name, r):
    a = q(r['off'])
    print('SPEED', name, *(f'{v}={q(r[v]) / a:.4f}' for v in list(V)[1:]), f'ms={a:.3f}', flush=True)
work = [l.strip() for l in open(B + 'default.suite') if l.strip() and l[0] != '#']
code = {}
for i, w in enumerate(work):
    for v in V:
        if v == 'off2': continue
        code[w, v] = f'{tmp}/{i}.{v}'
        subprocess.run([G, B + w], env={**E, **CPU, **V[v], 'SG_DENSE': '1', 'COMPILE_TO': code[w, v]}, capture_output=True)
    code[w, 'off2'] = code[w, 'off']
rnd.shuffle(work)
for w in work:
    r, out, t, n = {v: [] for v in V}, set(), time.time(), 0
    while n < 12 or (n < 60 and time.time() - t < 40):
        n += 1
        for v in rnd.sample(list(V), len(V)):
            p = subprocess.run(['taskset', '-c', '2', G, B + w], env={**E, **CPU, 'SG_DENSE': '1', 'CWASM': code[w, v]}, capture_output=True, text=True)
            o = p.stdout.split()
            if p.returncode or len(o) < 2 or not float(o[1]): raise SystemExit(f'{w} {v}: {p.returncode} {p.stdout[-200:]} {p.stderr[-300:]}')
            r[v].append(float(o[1]) / 1e6)
    show(w.split('/')[-1].removesuffix('.wasm'), r)
def greent(wasm, v):
    t = time.perf_counter()
    o = subprocess.run([GR, '--workers', '1', wasm], env={**E, **V[v], 'GREENT_CACHE': 'false', 'GREENT_QUICK_START': 'false'}, capture_output=True, text=True, check=True).stdout
    return (time.perf_counter() - t) * 1e3, o
for n in ('pr1753', 'main'):
    r = {v: [] for v in V}
    for _ in range(12):
        for v in rnd.sample(list(V), len(V)): r[v].append(greent(f'{H}/sha-{n}.wasm', v)[0])
    show('ayu-sha256-' + n, r)
r, seen = {}, {}
for n in ('k', 'richards'):
    subprocess.run([TSC, f'{H}/../quick/{n}.ts', '-o', f'{tmp}/{n}.wasm'], check=True)
    for _ in range(8):
        for v in rnd.sample(list(V), len(V)):
            for l in greent(f'{tmp}/{n}.wasm', v)[1].splitlines():
                _, name, us, res = l.split()
                assert seen.setdefault(name, res) == res, ('WRONG', name, v)
                r.setdefault(name, {v: [] for v in V})[v].append(float(us) / 1e3)
for name in r: show('ts-' + name, r[name])
def compile(w, v):
    a = os.times()
    subprocess.run([G, B + w], env={**E, **CPU, **V[v], 'SG_DENSE': '1', 'COMPILE_TO': tmp + '/c'}, capture_output=True)
    b = os.times()
    return b.children_user + b.children_system - a.children_user - a.children_system
t = {v: 0 for v in V}
for w in work:
    x = {v: [] for v in V}
    for _ in range(3):
        for v in rnd.sample(list(V), len(V)): x[v].append(compile(w, v))
    for v in V: t[v] += min(x[v])
print('COMPILE', *(f'{v}={t[v] / t["off"]:.4f}' for v in V), f's={t["off"]:.2f}', f'took={time.time() - start:.0f}')
