"""agg.py LOG: combines the RAW/RAWC lines of all shards."""
import json,math,re,statistics as st,sys
from collections import defaultdict
run,comp,cpu=defaultdict(dict),defaultdict(dict),{}
for l in open(sys.argv[1],errors="replace"):
    job=l.split("\t")[0]
    m=re.search(r"(RAWC?) (\{.*\})\s*$",l)
    if "Model name:" in l: cpu[job]=l.split("Model name:")[1].strip()
    if not m: continue
    d=json.loads(m[2]); (run if m[1]=="RAW" else comp)[d["arch"],d["p"]][job]=d["t"]
print({c:list(cpu.values()).count(c) for c in set(cpu.values())})
se=lambda x: st.stdev(x)/len(x)**.5 if len(x)>1 else float("nan")
def table(data,delta,title):
    for arch in sorted({a for a,_ in data}):
        progs=[p for a,p in data if a==arch]
        print(f"\n{title} {arch}")
        tot={v:defaultdict(list) for v in("main again","#213")}; rows=[]
        for p in progs:
            r={}
            for v in tot:
                xs=[delta(t,v) for t in data[arch,p].values()]
                for j,t in data[arch,p].items():
                    if "/" in p or p.endswith("wasm") or len(progs)>6: tot[v][j].append(delta(t,v))
                r[v]=(st.mean(xs),se(xs),len(xs))
            rows.append((p,r))
        for p,r in sorted(rows,key=lambda x:x[1]["#213"][0]):
            print(f"  {p[-44:]:44} again {r['main again'][0]:+6.2f}±{r['main again'][1]:.2f}  #213 {r['#213'][0]:+6.2f}±{r['#213'][1]:.2f}  n={r['#213'][2]}")
        for v in tot:
            s=[st.mean(x) for x in tot[v].values() if len(x)>6]
            if s: print(f"  MEAN over programs, {v}: {st.mean(s):+.2f} ± {se(s):.2f} over {len(s)} runners")
table(run,lambda t,v: st.mean((min(a)/min(b)-1)*100 for a,b in zip(t[v],t["main"])),"run")
table(comp,lambda t,v:(min(t[v])/min(t["main"])-1)*100,"compile")
