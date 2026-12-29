"""Waits with 500 connections: tail.py COMPONENT NAME=COMMAND... Prints wrk's percentiles and the LENS lines (GREENT_X_DUMP)."""
import os, random, re, shlex, socket, subprocess, sys, time
W, *servers = sys.argv[1:]
port = 8300
print(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout.strip())
for r in range(int(os.environ.get("ROUNDS", 2))):
    for s in random.sample(servers, len(servers)):
        name, cmd = s.split("=", 1)
        for path, conns in (("/fib/25", 500), ("/fib/25", 100), ("/", 500)):
            port += 1
            err = open(f"/tmp/err{port}", "w+")
            p = subprocess.Popen(["taskset", "-c", "0-2", *shlex.split(cmd), "--addr", f"127.0.0.1:{port}", W], stdout=subprocess.DEVNULL, stderr=err)
            while True:
                try:
                    socket.create_connection(("127.0.0.1", port)).close()
                    break
                except OSError:
                    assert p.poll() is None, name
                    time.sleep(0.05)
            out = subprocess.run(["taskset", "-c", "3", "wrk", "-t1", f"-c{conns}", "-d5s", "--timeout", "10s", "--latency", f"http://127.0.0.1:{port}{path}"], capture_output=True, text=True).stdout
            q = " ".join(f"p{a} {b}" for a, b in re.findall(r"^ +(\d+)%\s+(\S+)", out, re.M))
            top = re.search(r"Latency +\S+ +\S+ +(\S+)", out)[1]
            print(f"TAIL {path} {conns} {name} {re.search(r'Requests/sec: +(\S+)', out)[1]} {q} max {top}", flush=True)
            p.kill()
            p.wait()
            err.seek(0)
            lens = [l.strip() for l in err if l.startswith("LENS")]
            if r == 0:
                for l in lens[4::4][:14]:
                    print(name, path, conns, l)
