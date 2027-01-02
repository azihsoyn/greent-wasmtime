import subprocess,re,statistics as st,sys,os
D=os.path.dirname(os.path.abspath(__file__))+"/"; G=os.environ["GREENT"]; GO=os.environ["MAPGO"]; W=D+"map.wasm"; I=D+"mapi.wasm"
R=int(os.environ.get("ROUNDS","7")); N=4000000
def one(c,env={}):
    o=subprocess.run(c,capture_output=True,text=True,timeout=120,env={**os.environ,**env}); m=re.search(r"([\d.]+) ns each, sum (\d+)",o.stdout)
    if not m: print("FAILED",c,o.stdout[-200:],o.stderr[-400:]); sys.exit(1)
    return float(m[1]),m[2]
cpu=""
try: cpu=next(l.split(":")[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name"))
except Exception: pass
print("cpu",cpu,flush=True)
for th in (1,4):
    for m in ("rand","lock","run","array","get","map","both","all"):
        go=m not in("run","all") and not (th>1 and m in("map","rand"))
        g=[];k=[];o=[];s=set()
        for _ in range(R):
            a=one([G,"--workers",str(th),W,m,str(N),str(th)]); g.append(a[0])
            b=one([G,"--workers",str(th),I,m,str(N),str(th)]); k.append(b[0])
            if m!="get" : s|={a[1],b[1]}
            if go: c=one([GO,m,str(N),str(th)],{"GOMAXPROCS":str(th)}); o.append(c[0])
        print(f"{th} {m:6} greent {st.median(g):6.2f}  int {st.median(k):6.2f}  go {st.median(o) if o else 0:6.2f}  sums {'ok' if len(s)<2 else s}",flush=True)
