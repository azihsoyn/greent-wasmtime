"""Waits by length of computation: lengths.py COMPONENT NAME=COMMAND...
The servers run on CPUs 0-2, wrk on CPU 3. fair: the time all connections take to be answered once at the measured rate."""
import os, random, re, shlex, socket, statistics as st, subprocess, sys, time
W, *servers = sys.argv[1:]
port, rows = 8500, {}
def ms(s):
    n, u = re.match(r"([\d.]+)(us|ms|s|m)$", s).groups()
    return float(n) * {"us": 1e-3, "ms": 1, "s": 1e3, "m": 6e4}[u]
def wrk(path, conns, secs):
    out = subprocess.run(["taskset", "-c", "3", "wrk", "-t1", f"-c{conns}", f"-d{secs}s", "--timeout", "20s", "--latency", f"http://127.0.0.1:{port}{path}"], capture_output=True, text=True).stdout
    if "Non-2xx" in out or "Socket errors" in out:
        print("ERRORS", out)
    q = {a: ms(b) for a, b in re.findall(r"^ +(\d+)%\s+(\S+)\s*$", out, re.M)}
    return float(re.search(r"Requests/sec: +(\S+)", out)[1]), q["50"], q["99"], ms(re.search(r"Latency +\S+ +\S+ +(\S+)", out)[1])
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout.strip())
for _ in range(int(os.environ.get("ROUNDS", 2))):
    for s in random.sample(servers, len(servers)):
        name, cmd = s.split("=", 1)
        port += 1
        p = subprocess.Popen(["taskset", "-c", "0-2", *shlex.split(cmd), "--addr", f"127.0.0.1:{port}", W], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        while True:
            try:
                socket.create_connection(("127.0.0.1", port)).close()
                break
            except OSError:
                assert p.poll() is None, name
                time.sleep(0.05)
        wrk("/", 16, 1)
        time.sleep(1)
        for n in (24, 25, 26, 27, 28, 30):
            for conns in (64, 500):
                rows.setdefault((n, conns, name), []).append(wrk(f"/fib/{n}", conns, 5))
        p.kill()
        p.wait()
for (n, conns, name), r in sorted(rows.items()):
    rps, p50, p99, top = (st.median(c) for c in zip(*r))
    print(f"LENGTH {n} {conns} {name} {rps:.0f} req/s fair {conns / rps * 1e3:.0f} p50 {p50:.0f} p99 {p99:.0f} max {top:.0f} ms", flush=True)
