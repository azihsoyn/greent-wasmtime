"""Rewrites a straight arm64 function (Cranelift's disassembly) with furthest-next-use register allocation: realloc.py IN OUT.s NAME REGS."""
import re, sys
f, out, name, regs_arg = sys.argv[1:5]
HOIST = int(sys.argv[5]) if len(sys.argv) > 5 else 0  # how far spills and reloads move up
L = [l.split("//")[0].split("<")[0].strip() for l in open(f)]
L = [l for l in L if l]
subs = [i for i, l in enumerate(L) if re.match(r"sub\s+sp, sp", l)]
adds = [i for i, l in enumerate(L) if re.match(r"add\s+sp, sp", l)]
if len(subs) > 1: body, FP = L[subs[1] + 1:adds[0]], None
else:  # LLVM: x29 points into the frame
    lo = next(i for i, l in enumerate(L) if l.startswith("b.lo"))
    hi = next(i for i, l in enumerate(L) if i > lo and re.match(r"ldp\s+x20, x19, \[sp", l))
    body, FP = L[lo + 1:hi], 0xc0
cur, slots, ins, n = {}, {}, [], 0
livein = {}
def val(x):
    global n
    if x not in cur: n += 1; cur[x] = livein[x] = n
    return cur[x]
for l in body:
    op, a = l.split(None, 1)
    m = re.search(r"\[(sp|x29)(?:, #(-?0x[0-9a-f]+|\d+))?\]", a)
    if m and m[1] == "x29" and FP is None: m = None
    if m:
        for i, x in enumerate(re.findall(r"\b[xqd](\d+)\b", a[:m.start()])):
            x, s = int(x), int(m[2] or "0", 0) + (FP if m[1] == "x29" else 0) + 8 * i
            if op.startswith("st"): slots[s] = val(x)
            else: cur[x] = slots[s]
        continue
    mm = re.fullmatch(r"x(\d+), x(\d+)", a)
    if op == "mov" and mm: cur[int(mm[1])] = val(int(mm[2])); continue
    assert not re.search(r"\bsp\b|\bw?zr\b.*,.*\bx29\b", a), l
    toks = re.split(r"\b([xw]\d+)\b", a)
    pos = list(range(1, len(toks), 2))
    nd = 0 if op.startswith("st") else 2 if op == "ldp" else 1
    use = {p: val(int(toks[p][1:])) for p in pos[nd:]}
    tied = val(int(toks[1][1:])) if op == "movk" else None
    de = {}
    for p in pos[:nd]: n += 1; de[p] = n; cur[int(toks[p][1:])] = n
    ins.append((op, toks, use, de, tied))
MODE = sys.argv[6] if len(sys.argv) > 6 else ""
def count():
    c, where = {}, {}
    for i, (_, _, u, d, t) in enumerate(ins):
        for v in [*u.values(), *([t] if t else [])]: c[v] = c.get(v, 0) + 1; where.setdefault(v, i)
    return c, where
if "s" in MODE:  # a load goes right before its first use
    c, where = count()
    late = {i: min(where[v] for v in x[3].values()) for i, x in enumerate(ins) if x[0].startswith("ld") and all(v in where for v in x[3].values())}
    at = {}
    for i, k in late.items(): at.setdefault(k, []).append(ins[i])
    ins = [y for i, x in enumerate(ins) for y in ([*at.get(i, []), x] if i not in late else at.get(i, []))]
if "r" in MODE:  # chains of eor become trees, the values that are ready first being combined first
    import heapq
    c, _ = count()
    plain = lambda x: x[0] == "eor" and len(x[1]) == 7 and not x[1][6].strip() and x[1][1][0] == "x"
    made = {v: x for x in ins for v in x[3].values()}
    inner = {v for x in ins if plain(x) for v in x[2].values() if v in made and plain(made[v]) and c[v] == 1}
    depth, res2, trees = {}, [], 0
    def leaves(x):
        return [y for v in x[2].values() for y in (leaves(made[v]) if v in inner else [v])]
    for x in ins:
        u = [*x[2].values(), *([x[4]] if x[4] else [])]
        if plain(x) and next(iter(x[3].values())) in inner: continue
        lv = leaves(x) if plain(x) else []
        if len(lv) > 2:
            trees += 1
            h = [(depth.get(v, 0), i, v) for i, v in enumerate(lv)]; heapq.heapify(h); k = len(h)
            while len(h) > 1:
                a, b = heapq.heappop(h), heapq.heappop(h)
                if h: n += 1; d = n
                else: d = next(iter(x[3].values()))
                res2.append(("eor", ["", "x0", ", ", "x0", ", ", "x0", ""], {3: a[2], 5: b[2]}, {1: d}, None))
                depth[d] = b[0] + 1; k += 1; heapq.heappush(h, (depth[d], k, d))
            continue
        e = max([depth.get(v, 0) for v in u], default=0) + (4 if x[0].startswith("ld") else 1)
        for v in x[3].values(): depth[v] = e
        res2.append(x)
    ins = res2
    print("trees", trees, "longest chain", max(depth.values()))
uses = {}
for i, (_, _, u, _, t) in enumerate(ins):
    for v in {*u.values(), *([t] if t else [])}: uses.setdefault(v, []).append(i)
INF = 10**9
def nxt(v, i):
    for x in uses.get(v, ()):
        if x > i: return x
    return INF
pool = eval(regs_arg)
res, reg, free, home, hfree, hn = [], {}, [r for r in pool if r not in livein], {}, [], 0
cnt = [0, 0, 0]
for x, v in livein.items(): reg[v] = x
def take(keep, now):
    global hn
    if not free:
        v = max((v for v in reg if v not in keep), key=lambda v: (nxt(v, now), v in home))
        if v not in home:
            if hfree: home[v] = hfree.pop()
            else: home[v] = hn; hn += 1
            res.append(f"str x{reg[v]}, [sp, #{8 * home[v]}]"); cnt[1] += 1
        free.append(reg.pop(v))
    return free.pop()
def dead(i, vs):
    for v in vs:
        if nxt(v, i) == INF:
            if v in reg: free.append(reg.pop(v))
            if v in home: hfree.append(home.pop(v))
for i, (op, toks, u, d, t) in enumerate(ins):
    need = list(dict.fromkeys([*u.values(), *([t] if t else [])]))
    for v in need:
        if v not in reg: r = take(set(need), i - 1); reg[v] = r; res.append(f"ldr x{r}, [sp, #{8 * home[v]}]"); cnt[0] += 1
    toks = list(toks)
    for p, v in u.items(): toks[p] = toks[p][0] + str(reg[v])
    old = reg[t] if t else None
    dead(i, need)
    if t:
        if old in free: free.remove(old); r = old
        else: r = take(set(), i); res.append(f"mov x{r}, x{old}"); cnt[2] += 1
        reg[d[1]] = r; toks[1] = toks[1][0] + str(r)
    else:
        for p, v in d.items(): r = take(set(d.values()), i); reg[v] = r; toks[p] = toks[p][0] + str(r)
    res.append(op + " " + "".join(toks))
    dead(i, d.values())
def hoist(code):
    done = []
    rs = lambda l: set(re.findall(r"\b[xw](\d+)\b", l))
    for l in code:
        m = re.fullmatch(r"(ldr|str) x(\d+), \[sp, #(\d+)\]", l)
        k = len(done)
        if m:
            while k > 0 and len(done) - k < HOIST:
                p = done[k - 1]
                q = re.fullmatch(r"(ldr|str) x(\d+), \[sp, #(\d+)\]", p)
                if q and (q[3] == m[3] and "str" in (q[1], m[1]) or q[1] == m[1]): break
                if m[1] == "ldr" and m[2] in rs(p): break
                # A store moves up to where its value is made.
                if m[1] == "str" and (q and q[2] == m[2] or not q and not p.startswith("st") and p.split(None, 1)[1].replace("w", "x").startswith(f"x{m[2]},") or p.startswith("ldp") and m[2] in rs(p)): break
                k -= 1
        done.insert(k, l)
    return done
if HOIST: res = hoist(res)
fr = (8 * hn + 15) // 16 * 16
sv = [("x29", "x30"), ("x27", "x28"), ("x25", "x26"), ("x23", "x24"), ("x21", "x22"), ("x19", "x20")]
P = ["sub sp, sp, #96"] + [f"stp {a}, {b}, [sp, #{16 * i}]" for i, (a, b) in enumerate(sv)] + [f"sub sp, sp, #{fr}"]
Q = [f"add sp, sp, #{fr}"] + [f"ldp {a}, {b}, [sp, #{16 * i}]" for i, (a, b) in enumerate(sv)] + ["add sp, sp, #96", "ret"]
open(out, "w").write(f".text\n.p2align 6\n.globl {name}\n{name}:\n" + "\n".join(P + res + Q) + "\n")
print(name, "loads, stores, moves", cnt, "frame", fr, "live in", livein)
