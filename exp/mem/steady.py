"""Does the length of a run change the rate? steady.py COMPONENT NAME=COMMAND...
Requests still computing when wrk stops are not counted, so a server that works on many at once looks slower in a short run.
Prints the rate, the server's CPU time per answered request, and its CPU time after wrk has stopped."""
import os, random, re, shlex, socket, statistics as st, subprocess, sys, time
W, *servers = sys.argv[1:]
port, rows, HZ = 8700, {}, os.sysconf("SC_CLK_TCK")
def usage(pid):
    f = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()
    sw = 0
    for t in os.listdir(f"/proc/{pid}/task"):
        try:
            sw += sum(map(int, re.findall(r"ctxt_switches:\s+(\d+)", open(f"/proc/{pid}/task/{t}/status").read())))
        except OSError:
            pass
    return (int(f[11]) + int(f[12])) / HZ, int(f[7]), sw
def wrk(path, conns, secs):
    out = subprocess.run(["taskset", "-c", "3", "wrk", "-t1", f"-c{conns}", f"-d{secs}s", "--timeout", "20s", "--latency", f"http://127.0.0.1:{port}{path}"], capture_output=True, text=True).stdout
    if "Non-2xx" in out or "Socket errors" in out:
        print("ERRORS", out)
    return int(re.search(r"(\d+) requests in", out)[1]), float(re.search(r"Requests/sec: +(\S+)", out)[1])
def drain(pid):
    a = b = usage(pid)[0]
    while True:
        time.sleep(0.3)
        c = usage(pid)[0]
        if c - b < 0.02:
            return b - a
        b = c
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout.strip())
for r in range(int(os.environ.get("ROUNDS", 2))):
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
        drain(p.pid)
        for n in (27, 30):
            for conns in (64, 500):
                for secs in (5, 20):
                    a = usage(p.pid)
                    k, rate = wrk(f"/fib/{n}", conns, secs)
                    b = usage(p.pid)
                    rows.setdefault((n, conns, secs, name), []).append((rate, (b[0] - a[0]) / k * 1e6, drain(p.pid), (b[1] - a[1]) / k, (b[2] - a[2]) / k))
        if r == 0:
            load = subprocess.Popen(["taskset", "-c", "3", "wrk", "-t1", "-c500", "-d12s", "--timeout", "20s", f"http://127.0.0.1:{port}/fib/30"], stdout=subprocess.DEVNULL)
            time.sleep(3)
            d = f"{os.environ['RUNNER_TEMP']}/{name}.perf"
            subprocess.run(["sudo", "perf", "record", "-q", "-F", "499", "-o", d, "-p", str(p.pid), "--", "sleep", "6"], stderr=subprocess.DEVNULL)
            load.wait()
            out = subprocess.run(["sudo", "perf", "report", "-i", d, "--stdio", "--sort", "dso,symbol", "--percent-limit", "0.3"], capture_output=True, text=True).stdout
            for l in [l for l in out.splitlines() if "%" in l and not l.startswith("#")][:22]:
                print("PERF", name, l.strip()[:150])
        p.kill()
        p.wait()
for (n, conns, secs, name), r in sorted(rows.items()):
    v = [st.median(c) for c in zip(*r)]
    print(f"STEADY {n} {conns} {secs}s {name} {v[0]:.1f} req/s cpu {v[1]:.0f} us/req after {v[2]:.2f} s faults {v[3]:.1f} switches {v[4]:.1f} per req", flush=True)
