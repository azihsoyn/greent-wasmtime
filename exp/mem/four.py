"""CPU time per request by symbol: four.py COMPONENT NAME=COMMAND... (LOADS: numbers of connections)
The servers run on CPUs 0-2, wrk on CPU 3; perf samples only the server."""
import collections, glob, os, random, re, shlex, socket, statistics as st, subprocess, sys, time
W, *servers = sys.argv[1:]
servers = dict(s.split("=", 1) for s in servers)
CONNS = [int(n) for n in os.environ.get("LOADS", "4 1 64").split()]
SECS = 6
PERF = sorted(glob.glob("/usr/lib/linux-tools/*/perf") + glob.glob("/usr/lib/linux-tools-*/perf"))[0]
subprocess.run("sudo sysctl -q kernel.perf_event_paranoid=-1 kernel.kptr_restrict=0", shell=True)
def cpu(pid):
    f = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()
    return int(f[11]) / 100, int(f[12]) / 100
def wrk(conns, secs):
    p = ["taskset", "-c", "3", "wrk", "-t1", f"-c{conns}", f"-d{secs}s", f"http://127.0.0.1:{port}/"]
    return float(re.search(r"Requests/sec:\s+([\d.]+)", subprocess.run(p, capture_output=True, text=True).stdout)[1])
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout.strip())
port, runs, syms = 8100, collections.defaultdict(list), collections.defaultdict(list)
for _ in range(int(os.environ.get("ROUNDS", 3))):
    for name in random.sample(list(servers), len(servers)):
        port += 1
        s = subprocess.Popen(["taskset", "-c", "0-2", *shlex.split(servers[name]), "--addr", f"127.0.0.1:{port}", W], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        while True:
            try:
                socket.create_connection(("127.0.0.1", port)).close()
                break
            except OSError:
                assert s.poll() is None, name
                time.sleep(0.05)
        wrk(16, 1)
        for conns in CONNS:
            # Without perf first, for the real rate.
            a = cpu(s.pid)
            rps = wrk(conns, SECS)
            b = cpu(s.pid)
            user, kernel = ((y - x) / (rps * SECS) * 1e6 for x, y in zip(a, b))
            runs[conns, name].append((rps, user, kernel))
            r = subprocess.Popen([PERF, "record", "-q", "-e", "cpu-clock", "-F", "1999", "-p", str(s.pid), "-o", "/tmp/p.data", "--", "sleep", str(SECS - 1)], stderr=subprocess.DEVNULL)
            wrk(conns, SECS)
            r.wait()
            out = subprocess.run([PERF, "report", "-i", "/tmp/p.data", "--stdio", "-F", "overhead,dso,symbol", "-t", "|", "--percent-limit", "0.05"], capture_output=True, text=True).stdout
            d = {}
            for l in out.splitlines():
                x = re.match(r"\s*([\d.]+)%\s*\|([^|]+)\|\s*(.*)", l)
                if x:
                    k = (x[2].strip()[:24], re.sub(r"::h[0-9a-f]{16}|0x[0-9a-f]+", "", x[3].strip())[:110])
                    d[k] = d.get(k, 0) + float(x[1]) / 100 * (user + kernel)
            syms[conns, name].append(d)
        s.kill()
        s.wait()
for (conns, name), r in sorted(runs.items()):
    m = [st.median(c) for c in zip(*r)]
    print(f"FOUR {conns} {name} {m[0]:.0f} req/s user {m[1]:.2f} kernel {m[2]:.2f} us/req", flush=True)
for (conns, name), r in sorted(syms.items()):
    t = {k: st.median(d.get(k, 0) for d in r) for k in set().union(*r)}
    for (dso, sym), us in sorted(t.items(), key=lambda x: -x[1])[:70]:
        print(f"SYM {conns} {name} {us:.3f} {dso} {sym}", flush=True)
