"""greent serve against wasmtime serve: slice.py COMPONENT NAME=COMMAND... (each command gets --addr and the component)
The servers run on CPUs 0-2, the clients (wrk) on CPU 3."""
import http.client, os, random, re, shlex, socket, statistics as st, subprocess, sys, time
W, *servers = sys.argv[1:]
servers = dict(s.split("=", 1) for s in servers)
SECS = 4
ROUNDS = int(os.environ.get('ROUNDS', 3))
TICK = os.sysconf("SC_CLK_TCK")
def unit(s):
    n, u = re.match(r"([\d.]+)(us|ms|s|m)", s).groups()
    return float(n) * {"us": 1e-3, "ms": 1, "s": 1e3, "m": 6e4}[u]
def wrk(path, conns, secs=SECS):
    return subprocess.Popen(["taskset", "-c", "3", "wrk", "-t1", f"-c{conns}", f"-d{secs}s", "--latency", f"http://127.0.0.1:{PORT}{path}"], stdout=subprocess.PIPE, text=True)
def result(p):
    out = p.communicate()[0]
    if "Non-2xx" in out or "Socket errors" in out:
        print("ERRORS", out)
    def q(n):
        m = re.search(rf"^ +{n}%\s+(\S+)$", out, re.M)
        return unit(m[1]) if m else 0
    return float(re.search(r"Requests/sec:\s+([\d.]+)", out)[1]), q(50), q(99)
def cpu(pid):
    f = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()
    return (int(f[11]) + int(f[12])) / TICK
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout.strip())
rows, PORT, UNIT = {}, 8100, {'mixed': 'long/s', 'mixed1': 'long/s', 'after500': 'RSS_MB'}
for _ in range(ROUNDS):
    for name in random.sample(list(servers), len(servers)):
        PORT += 1
        s = subprocess.Popen(["taskset", "-c", "0-2", *shlex.split(servers[name]), "--addr", f"127.0.0.1:{PORT}", W], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        while True:
            try:
                socket.create_connection(("127.0.0.1", PORT)).close()
                break
            except OSError:
                assert s.poll() is None, name
                time.sleep(0.05)
        result(wrk("/", 16, 1))
        def load(what, path, conns):
            c = cpu(s.pid)
            r = result(wrk(path, conns))
            rows.setdefault((what, name), []).append((*r, (cpu(s.pid) - c) / (r[0] * SECS) * 1e6))
        def mixed(what, conns, path, longs, short="/"):
            long = wrk(path, longs)
            time.sleep(0.5)
            short = result(wrk(short, conns, SECS - 1))
            rows.setdefault((what, name), []).append((*short, result(long)[0]))
        load("short4", "/", 4)
        load("short64", "/", 64)
        mixed("mix4", 4, "/fib/32", 6)
        mixed("mix1", 1, "/fib/32", 6)
        mixed("mixmid", 4, "/fib/28", 6)
        mixed("mixeven", 4, "/fib/32", 6, "/fib/25")
        mixed("mixrare", 1, "/fib/25", 64)
        # One short request every 0.4 s among even ones.
        long = wrk("/fib/25", 64)
        time.sleep(0.5)
        c, took = http.client.HTTPConnection("127.0.0.1", PORT), []
        for _ in range(7):
            t = time.perf_counter()
            c.request("GET", "/")
            c.getresponse().read()
            took.append((time.perf_counter() - t) * 1e3)
            time.sleep(0.4)
        c.close()
        rows.setdefault(("mixprobe", name), []).append((1 / 0.4, st.median(took), max(took), result(long)[0]))
        load("fib25x16", "/fib/25", 16)
        load("fib25x500", "/fib/25", 500)
        rows[("fib25x500", name)][-1] += (int(re.search(r"VmHWM:\s+(\d+)", open(f"/proc/{s.pid}/status").read())[1]) / 1024,)
        load("fib28x64", "/fib/28", 64)
        s.kill()
        s.wait()
for (what, name), r in sorted(rows.items()):
    if True:
        print("ROUNDS", what, name, " ".join(f"{x[0]:.0f}/{x[1]:.2f}/{x[2]:.1f}/{x[3]:.0f}" for x in r))
    rps, p50, p99, x, *hwm = (st.median(c) for c in zip(*r))
    print(f"SERVE {what:8} {name:9} {rps:9.0f} req/s  p50 {p50:7.3f} ms  p99 {p99:7.3f} ms  {'long/s' if what.startswith('mix') else 'cpu us/req'} {x:8.1f}{'  max MB %.0f' % hwm[0] if hwm else ''}", flush=True)
