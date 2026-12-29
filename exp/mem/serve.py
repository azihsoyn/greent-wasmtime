"""greent serve against wasmtime serve: serve.py COMPONENT NAME=COMMAND... (each command gets --addr and the component)
The servers run on CPUs 0-2, the clients (wrk) on CPU 3."""
import os, random, re, shlex, socket, statistics as st, subprocess, sys, time
W, *servers = sys.argv[1:]
servers = dict(s.split("=", 1) for s in servers)
SECS = 6
ROUNDS = int(os.environ.get('ROUNDS', 3))
# The loads to run, all by default.
ONLY = os.environ.get('LOADS', 'one four sixteen busy mixed mixed1 pair crowd sparse after500').split()
TICK = os.sysconf("SC_CLK_TCK")
def unit(s):
    n, u = re.match(r"([\d.]+)(us|ms|s|m)", s).groups()
    return float(n) * {"us": 1e-3, "ms": 1, "s": 1e3, "m": 6e4}[u]
def wrk(path, conns, secs=SECS):
    return subprocess.Popen(["taskset", "-c", "3", "wrk", "-t1", f"-c{conns}", f"-d{secs}s", "--timeout", "10s", "--latency", f"http://127.0.0.1:{PORT}{path}"], stdout=subprocess.PIPE, text=True)
def result(p):
    out = p.communicate()[0]
    if "Non-2xx" in out or "Socket errors" in out:
        print("ERRORS", out)
    def q(n):
        m = re.search(rf"^ +{n}%\s+(\S+)\s*$", out, re.M)
        return unit(m[1]) if m else 0
    return float(re.search(r"Requests/sec:\s+([\d.]+)", out)[1]), q(50), q(99)
def cpu(pid):
    f = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()
    return (int(f[11]) + int(f[12])) / TICK
def sparse(secs):
    """One request every 20 ms on one connection: rate, median and p99 in ms."""
    c = socket.create_connection(("127.0.0.1", PORT))
    c.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
    took = []
    for _ in range(int(secs / 0.02)):
        time.sleep(0.02)
        # The rest of the last response, if it came in parts.
        c.setblocking(False)
        try:
            while c.recv(4096):
                pass
        except BlockingIOError:
            pass
        c.setblocking(True)
        t = time.perf_counter()
        c.sendall(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n")
        assert c.recv(4096).startswith(b"HTTP/1.1 200")
        took.append((time.perf_counter() - t) * 1e3)
    took.sort()
    return 50, st.median(took), took[len(took) * 99 // 100]
def switches(pid):
    n = 0
    for t in os.listdir(f"/proc/{pid}/task"):
        n += sum(map(int, re.findall(r"voluntary_ctxt_switches:\s+(\d+)", open(f"/proc/{pid}/task/{t}/status").read())))
    return n
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout.strip())
SWITCHES = {}
rows, PORT, UNIT = {}, 8100, {'mixed': 'long/s', 'mixed1': 'long/s', 'pair': 'long/s', 'crowd': 'long/s', 'sparse': 'idle ms/s', 'after500': 'RSS_MB'}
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
        for what, conns in [("one", 1), ("four", 4), ("sixteen", 16), ("busy", 64)]:
            if what not in ONLY:
                continue
            c, w = cpu(s.pid), switches(s.pid)
            rps, p50, p99 = result(wrk("/", conns))
            if what in ("one", "four"):
                SWITCHES.setdefault((what, name), []).append((switches(s.pid) - w) / (rps * SECS))
            rows.setdefault((what, name), []).append((rps, p50, p99, (cpu(s.pid) - c) / (rps * SECS) * 1e6))
        if 'mixed' in ONLY:
            long = wrk("/fib/32", 6)
            time.sleep(0.5)
            short = result(wrk("/", 4, SECS - 1))
            rows.setdefault(("mixed", name), []).append((*short, result(long)[0]))
        if 'mixed1' in ONLY:
            long = wrk("/fib/32", 6)
            time.sleep(0.5)
            short = result(wrk("/", 1, SECS - 1))
            rows.setdefault(("mixed1", name), []).append((*short, result(long)[0]))
        if 'pair' in ONLY:
            long = wrk("/fib/32", 1)
            time.sleep(0.5)
            short = result(wrk("/", 1, SECS - 1))
            rows.setdefault(("pair", name), []).append((*short, result(long)[0]))
        if 'crowd' in ONLY:
            long = wrk("/fib/32", 6)
            time.sleep(0.5)
            short = result(wrk("/", 64, SECS - 1))
            rows.setdefault(("crowd", name), []).append((*short, result(long)[0]))
        if 'sparse' in ONLY:
            c = cpu(s.pid)
            time.sleep(2)
            idle = (cpu(s.pid) - c) / 2 * 1e3
            rows.setdefault(("sparse", name), []).append((*sparse(4), idle))
        if 'after500' in ONLY:
            # Resident memory a while after 500 requests at once.
            many = result(wrk("/fib/25", 500, 4))
            time.sleep(1)
            rows.setdefault(("after500", name), []).append((*many, int(re.search(r"VmRSS:\s+(\d+)", open(f"/proc/{s.pid}/status").read())[1]) / 1024))
        if 'mixed' in ONLY:
            rows[("mixed", name)][-1] += (int(re.search(r"VmHWM:\s+(\d+)", open(f"/proc/{s.pid}/status").read())[1]) / 1024,)
        s.kill()
        s.wait()
for (what, name), r in sorted(rows.items()):
    if what != "one":
        print("ROUNDS", what, name, " ".join(f"{x[0]:.0f}/{x[1]:.2f}/{x[2]:.1f}/{x[3]:.0f}" for x in r))
    rps, p50, p99, x, *hwm = (st.median(c) for c in zip(*r))
    print(f"SERVE {what:8} {name:9} {rps:9.0f} req/s  p50 {p50:7.3f} ms  p99 {p99:7.3f} ms  {UNIT.get(what, 'cpu us/req')} {x:8.1f}{'  max MB %.0f' % hwm[0] if hwm else ''}", flush=True)
for (what, name), r in sorted(SWITCHES.items()):
    print(f"SWITCHES {what:8} {name:9} {st.median(r):.3f} per request  all " + " ".join(f"{x:.2f}" for x in r), flush=True)
