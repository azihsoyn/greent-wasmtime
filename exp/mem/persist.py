"""persist.py COMPONENT NAME=COMMAND...: CPU time per request in ten short loads of one connection, each after a burst of 16"""
import os, random, re, shlex, socket, statistics as st, subprocess, sys, time
W, *servers = sys.argv[1:]
servers = dict(s.split("=", 1) for s in servers)
TICK = os.sysconf("SC_CLK_TCK")
def wrk(port, conns, secs):
    out = subprocess.run(["taskset", "-c", "3", "wrk", "-t1", f"-c{conns}", f"-d{secs}s", f"http://127.0.0.1:{port}/"], stdout=subprocess.PIPE, text=True).stdout
    return float(re.search(r"Requests/sec:\s+([\d.]+)", out)[1])
def cpu(pid):
    f = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()
    return (int(f[11]) + int(f[12])) / TICK
port, rows = 8400, {}
for _ in range(2):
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
        for _ in range(10):
            wrk(port, 16, 1)
            c = cpu(s.pid)
            rps = wrk(port, 1, 2)
            rows.setdefault(name, []).append((rps, (cpu(s.pid) - c) / (rps * 2) * 1e6))
        s.kill()
        s.wait()
for name, r in rows.items():
    print(f"PERSIST {name:9} {st.median(x[0] for x in r):8.0f} req/s  cpu us/req {st.median(x[1] for x in r):6.1f} :", " ".join(f"{x[0]:.0f}/{x[1]:.0f}" for x in r), flush=True)
