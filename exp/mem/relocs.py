"""Which symbols and crates the relative relocations of a binary are in: relocs.py GREENT"""
import bisect, collections, re, subprocess, sys
run = lambda *a: subprocess.run(a, capture_output=True, text=True).stdout
syms = []
for l in run("nm", "-S", "-C", "--defined-only", sys.argv[1]).splitlines():
    if m := re.match(r"([0-9a-f]+) ([0-9a-f]+) [dDrRbBvV] (.*)", l):
        syms.append((int(m[1], 16), int(m[2], 16), m[3]))
syms.sort()
starts = [s[0] for s in syms]
count, pages, by_crate = collections.Counter(), collections.defaultdict(set), collections.Counter()
total = 0
for l in run("readelf", "-rW", sys.argv[1]).splitlines():
    if not (m := re.match(r"([0-9a-f]{12,16})\s+\S+\s+R_\w+RELATIV", l)):
        continue
    at = int(m[1], 16)
    total += 1
    i = bisect.bisect_right(starts, at) - 1
    name = syms[i][2] if i >= 0 and at < syms[i][0] + syms[i][1] else "?"
    count[name] += 1
    crate = re.search(r"([a-z_0-9]+)(?:\[[0-9a-f]+\])?::", name)
    crate = crate[1] if crate else name[:40]
    by_crate[crate] += 1
    pages[crate].add(at >> 12)
print("RELOC total", total)
for c, n in by_crate.most_common(35):
    print(f"RELOC crate {n:6} in {len(pages[c]):4} pages {c}")
for c, n in count.most_common(40):
    print(f"RELOC symbol {n:6} {c[:110]}")
