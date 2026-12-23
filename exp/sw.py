"""The loop of shootout-switch in assembly, with one property of the code changed at a time.
Each run is a new process, like the benchmark, so that nothing has learned the order of the jumps."""
import json, os, random, re, subprocess, statistics as st, sys
here, T, RUNS = os.path.dirname(os.path.abspath(__file__)), os.environ["RUNNER_TEMP"], int(os.environ.get("RUNS", "400"))
case = {int(a): int(b) ^ int(a) for a, b in re.findall(r"case (\d+):\s*x\[i\] \^= (\d+);", open(sys.argv[1]).read())}
orders = json.load(open(here + "/sw-orders.json"))
N = 4096
assert sorted(case) == list(range(N)), len(case)
used = set(case.values())
for v, o in orders.items():
    seen = list(dict.fromkeys(c for c in o if c in used))
    orders[v] = seen + sorted(used - set(seen))
    print(v, len(o), "listed,", len(used - set(seen)), "added")
rnd = random.Random(1)
orders["shuffled"] = rnd.sample(sorted(used), len(used))
orders["constant"] = sorted(used)


def asm(order="cranelift", tail="after", shift=0, width=4, clamp="csel", rot=True, table="near"):
    """x0: array, w1: length, w2: rounds."""
    L = [".text", ".globl run", ".balign 4096", "run:", " stp x21, x22, [sp, #-16]!", " mov x21, x0", " mov w0, w1", " mov w22, w2", " mov w6, #0x1000",
         "outer:", " mov w2, #0", " mov w1, #0"]
    disp = [" ldr w3, [x21, w1, uxtw]", " cmp w3, #1, lsl #12"]
    disp += [" mov x4, #0x1000", " csel x4, x3, x4, lo"] if clamp == "csel" else [" b.hs next", " mov w4, w3"]
    disp += [" adrp x5, tab", " add x5, x5, :lo12:tab"] if table == "far" else [" adr x5, tab"] if width == 4 else [" adr x5, tab"]
    disp += {4: [" ldrsw x4, [x5, w4, uxtw #2]", " add x5, x5, x4"], 8: [" ldr x4, [x5, w4, uxtw #3]", " add x5, x5, x4"],
             2: [" ldrh w4, [x5, w4, uxtw #1]", " adr x5, cases", " add x5, x5, x4, lsl #2"]}[width] + [" br x5"]
    end = ["store:", " str w3, [x21, w1, uxtw]", "next:", " add w2, w2, #1", " add w1, w1, #4", " cmp w2, w0"]
    end += [" b.hs done", *disp] if rot else [" b.lo head", " b done"]
    tab = [".balign 8", "tab:"] + [{4: " .word ", 8: " .xword ", 2: " .hword "}[width] + (f"(c{case[i]} - cases) / 4" if width == 2 else f"c{case[i]} - tab") for i in range(N)]
    tab += [{4: " .word next - tab", 8: " .xword next - tab", 2: " .hword (next - cases) / 4" if tail == "after" else " .hword 0"}[width]]
    cases = ["cases:"] + [x for c in orders[order] for x in (f"c{c}:", f" mov w3, #{c}", " b store")]
    pad = [" nop"] * shift
    start = disp if rot else ["head:", *disp]
    if tail == "after":
        L += start + (tab if table == "near" else []) + [".balign 64"] + pad + cases + [".balign 64"] + pad + end
    else:
        L += [" b first", ".balign 64"] + pad + (end + ["first:"] + ([] if rot else disp) if rot else ["head:", *disp] + end)
        if rot:
            L += [" b start2"]
        else:
            L = [x if x != " b first" else " b head" for x in L if x != "first:"]
        L += [".balign 64"] + pad + cases + ([".balign 64", "start2:", *disp] if rot else []) + (tab if table == "near" else [])
    L += ["done:", " subs w22, w22, #1", " b.ne outer", " ldp x21, x22, [sp], #16", " ret"]
    if table == "far":
        L += [".balign 4096", *tab]
    return "\n".join(L) + "\n"


BASE, LL = dict(), dict(order="llvm", tail="before", rot=False, width=8, table="far")
V = {"as cranelift": BASE, "again": BASE}
for s in range(1, 8): V[f"shift {s}"] = dict(shift=s)
for o in ("llvm", "wasmer", "shuffled", "constant"): V[f"order {o}"] = dict(order=o)
V |= {"tail before": dict(tail="before"), "not rotated": dict(rot=False), "table 8 bytes": dict(width=8), "table 2 bytes": dict(width=2), "table far": dict(table="far"),
      "8 bytes far": dict(width=8, table="far"), "branch": dict(clamp="branch"), "branch, 2 bytes": dict(clamp="branch", width=2), "as llvm": LL}
for k, d in {"order cranelift": dict(order="cranelift"), "tail after": dict(tail="after"), "table 4 bytes": dict(width=4), "table near": dict(table="near"),
             "shift 1": dict(shift=1), "branch": dict(clamp="branch")}.items():
    V[f"as llvm, {k}"] = {**LL, **d}
open(T + "/m.c", "w").write("""#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <time.h>
void run(uint32_t *, uint32_t, uint32_t);
int main(void) { uint32_t n = 3863, *x = malloc(4 * n); for (uint32_t i = 0; i < n; i++) x[i] = i;
  struct timespec a, b; clock_gettime(CLOCK_MONOTONIC, &a); run(x, n, 10); clock_gettime(CLOCK_MONOTONIC, &b);
  uint64_t h = 0; for (uint32_t i = 0; i < n; i++) h = h * 31 + x[i];
  printf("%ld %lu\\n", (b.tv_sec - a.tv_sec) * 1000000000l + b.tv_nsec - a.tv_nsec, h); }
""")
for i, (k, o) in enumerate(V.items()):
    open(f"{T}/{i}.s", "w").write(asm(**o))
    subprocess.run(["gcc", "-O2", "-no-pie", "-o", f"{T}/v{i}", T + "/m.c", f"{T}/{i}.s"], check=True)
t, h = {k: [] for k in V}, set()
for _ in range(RUNS):
    for i, k in rnd.sample(list(enumerate(V)), len(V)):
        a, b = subprocess.run([f"{T}/v{i}"], capture_output=True, text=True, check=True).stdout.split()
        t[k].append(int(a)); h.add(b)
assert len(h) == 1, h
b = st.median(t["as cranelift"])
for k in V:
    print(f"SW {k:32} {st.median(t[k]) / 1e3:8.1f} us {100 * (st.median(t[k]) / b - 1):+6.1f}%  min {min(t[k]) / 1e3:8.1f}")
