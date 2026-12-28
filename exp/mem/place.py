"""One connection, servers on fixed CPUs: place.py COMPONENT NAME=COMMAND...
The client (wrk) runs on CPU 3. Prints requests per second and where the server's threads ran."""
import collections, os, random, re, shlex, socket, statistics as st, subprocess, sys, time
W, *servers = sys.argv[1:]
servers = dict(s.split("=", 1) for s in servers)
SECS, ROUNDS = 4, int(os.environ.get("ROUNDS", 5))
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout.strip())
print("SIBLINGS", *(open(f"/sys/devices/system/cpu/cpu{c}/topology/thread_siblings_list").read().strip() for c in range(4)))
def threads(pid):
    """Per thread: CPU time and the CPU it last ran on."""
    out = {}
    for t in os.listdir(f"/proc/{pid}/task"):
        try:
            f = open(f"/proc/{pid}/task/{t}/stat").read().rsplit(")", 1)[1].split()
        except OSError:
            continue
        out[t] = (int(f[11]) + int(f[12]), int(f[36]))
    return out
def moves(pid):
    """How often its threads moved to another CPU, and were switched."""
    n = [0, 0]
    for t in os.listdir(f"/proc/{pid}/task"):
        try:
            f = open(f"/proc/{pid}/task/{t}/sched").read()
        except OSError:
            continue
        for i, k in enumerate(("se.nr_migrations", "nr_switches")):
            m = re.search(rf"^{re.escape(k)}\s*:\s*(\d+)", f, re.M)
            n[i] += int(m[1]) if m else 0
    return n
MOVES = {}
rows, cpus, port = {}, collections.defaultdict(collections.Counter), 8300
for _ in range(ROUNDS):
    cases = [(n, c) for n in servers for c in ("0-2", "0")]
    for name, on in random.sample(cases, len(cases)):
        port += 1
        s = subprocess.Popen(["taskset", "-c", on, *shlex.split(servers[name]), "--addr", f"127.0.0.1:{port}", W], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        while True:
            try:
                socket.create_connection(("127.0.0.1", port)).close()
                break
            except OSError:
                assert s.poll() is None, name
                time.sleep(0.05)
        wrk = lambda c, d: subprocess.Popen(["taskset", "-c", "3", "wrk", "-t1", f"-c{c}", f"-d{d}s", "--latency", f"http://127.0.0.1:{port}/"], stdout=subprocess.PIPE, text=True)
        wrk(16, 1).communicate()
        before = moves(s.pid)
        p, last = wrk(1, SECS), threads(s.pid)
        while p.poll() is None:
            time.sleep(0.05)
            now = threads(s.pid)
            for t, (used, cpu) in now.items():
                cpus[name, on][cpu] += used - last.get(t, (0, 0))[0]
            last = now
        out = p.communicate()[0]
        rows.setdefault((name, on), []).append(float(re.search(r"Requests/sec:\s+([\d.]+)", out)[1]))
        MOVES.setdefault((name, on), []).append([(b - a) / (rows[name, on][-1] * SECS) for a, b in zip(before, moves(s.pid))])
        s.kill()
        s.wait()
for (name, on), r in sorted(rows.items(), key=lambda x: (x[0][1], x[0][0])):
    c = cpus[name, on]
    n = sum(c.values()) or 1
    print(f"PLACE {on:4} {name:8} {st.median(r):8.0f} req/s  ran on " + " ".join(f"{k}:{100 * c[k] / n:.0f}%" for k in sorted(c)) + "  moves %.3f switches %.2f" % tuple(map(st.median, zip(*MOVES[name, on]))) + "  all " + " ".join(f"{x:.0f}" for x in r), flush=True)
