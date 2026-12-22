"""One Sightglass core module in many code layouts: time, hardware counters and where each function starts, one JSON line per layout,
to find what about a layout makes it slow."""
import json, os, random, struct, subprocess, sys, tempfile
E = os.environ
W, SHARD = E["SIGHTGLASS"] + "/benchmarks/" + sys.argv[1], int(E.get("SHARD", "1"))
LAYOUTS, ROUNDS = int(E.get("LAYOUTS", "384")), int(E.get("ROUNDS", "3"))
tmp, rnd = tempfile.mkdtemp(), random.Random(SHARD)
EV = {"cycles": 0x11, "br_mis_pred_retired": 0x22, "stall_frontend": 0x23, "stall_backend": 0x24, "op_spec": 0x3B, "inst_spec": 0x1B, "l1i_cache": 0x14, "l1i_cache_refill": 0x01, "br_pred": 0x12, "l1d_cache": 0x04}
rest = [e for e in EV if e != "cycles"]
GROUPS = [["cycles", *rest[i:i + 3]] for i in range(0, len(rest), 3)]


def symbols(path):
    """Name, offset in the text section and size of each function."""
    d = open(path, "rb").read()
    shoff, = struct.unpack_from("<Q", d, 0x28)
    size, n = struct.unpack_from("<HH", d, 0x3A)
    sh = [struct.unpack_from("<IIQQQQIIQQ", d, shoff + i * size) for i in range(n)]
    out = []
    for s in sh:
        if s[1] == 2:
            names = sh[s[6]][4]
            for o in range(s[4], s[4] + s[5], 24):
                name, info, _, sec, value, sz = struct.unpack_from("<IBBHQQ", d, o)
                if info & 15 == 2:
                    a = names + name
                    out.append((d[a:d.index(b"\0", a)].decode()[:60], value, sz))
    return out


ctl, ack = tmp + "/ctl", tmp + "/ack"
os.mkfifo(ctl), os.mkfifo(ack)
got, where = {}, {}
for s in range(LAYOUTS):
    f = f"{tmp}/c{s}"
    # Layout 0 is what greent makes on its own.
    if s < 256:  # All code moved by a multiple of 64 bytes.
        env = {"GREENT_CRANELIFT_FIRST_GAP": str(64 * s)}
    else:  # As in 0 to 63, but functions of up to a size do not cross the end of a page.
        env = {"GREENT_CRANELIFT_FIRST_GAP": str(64 * (s % 64)), "GREENT_CRANELIFT_PAGE_FIT": "4096" if s < 320 else "1024"}
    subprocess.run([E["SGBIN"], W], check=True, env={**E, **env, "COMPILE_TO": f})
    where[s] = {n: (a, z) for n, a, z in symbols(f) if "function[" in n}
    got[s] = {e: [] for e in ("ns", *EV)}
for _ in range(ROUNDS):
    for s, g in rnd.sample([(s, g) for s in got for g in GROUPS], len(got) * len(GROUPS)):
        spec = "{" + ",".join(f"r{EV[e]:x}:u" for e in g) + "}"
        p = subprocess.run(["perf", "stat", "-x", ";", "-o", tmp + "/out", "-D", "-1", "--control", f"fifo:{ctl},{ack}", "-e", spec, E["SGBIN"], W],
                           env={**E, "CWASM": f"{tmp}/c{s}", "PERF_CTL": ctl, "PERF_ACK": ack}, capture_output=True, text=True, timeout=120)
        o = p.stdout.split()
        if p.returncode or len(o) < 2 or not o[1].isdigit() or not int(o[1]):
            raise SystemExit(f"{s} {g}: exit {p.returncode} {p.stdout[-500:]} {p.stderr[-1500:]}")
        lines = [l.split(";") for l in open(tmp + "/out") if l.strip() and l[0] != "#"]
        got[s]["ns"].append(int(o[1]))
        for e, l in zip(g, lines, strict=True):
            if l[0].isdigit():
                got[s][e].append(int(l[0]))
for s in got:
    # The functions that take the time.
    at = {n: v for n, v in where[s].items() if any(f"function[{i}]" in n for i in (17, 18, 19, 21, 22, 29, 32, 33))}
    print("LAYOUT", json.dumps({"shard": SHARD, "layout": s, "at": at, **got[s]}), flush=True)
