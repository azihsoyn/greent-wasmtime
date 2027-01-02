import subprocess,re,statistics as st,os,sys
G=os.environ["GREENT"]; W=os.environ["WASM"]+"/"; R=int(os.environ.get("ROUNDS","9")); Q=int(os.environ.get("DIV","1"))
try: print("cpu",next(l.split(":")[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name")))
except Exception: print("cpu ?")
def one(c,env):
    o=subprocess.run(c,capture_output=True,text=True,timeout=120,env={**os.environ,**env}); m=re.search(r"([\d.]+) ns each, sum (\d+)",o.stdout)
    if not m: print("FAILED",c,o.stdout[-200:],o.stderr[-300:]); sys.exit(1)
    return float(m[1]),m[2]
def row(name,w,F):
    r={k:[] for k in F}; s=set()
    for _ in range(R):
        for k,c in F.items(): a=one(c,{"GOMAXPROCS":str(w)}); r[k].append(a[0]); s.add(a[1])
    print(f"{name:18}"," ".join(f"{k} {st.median(v):7.2f}" for k,v in r.items()),"sums ok" if len(s)==1 else s,flush=True)
N=str(6000000//Q)
for size in ("","-small"):
    for m in ("rand","get","map"):
        row(f"{size or '-big'} {m}",1,{"before":[G,"--workers","1",W+f"old-mapi{size}.wasm",m,N],"now":[G,"--workers","1",W+f"new-mapi{size}.wasm",m,N],"nummap":[G,"--workers","1",W+f"new-mapo{size}.wasm",m,N],"go":[os.environ["MAPGO"]+size,m,N]})
for name,w,a in (("same",4,["same","2048000"]),("pipe 1+1",4,["pipe","2048000","1"]),("pipe 2+2",4,["pipe","2048000","2"]),("pipe 4+4",4,["pipe","2048000","4"]),("pipe 4+4, 1 core",1,["pipe","2048000","4"]),("ping",4,["ping","100000"])):
    row(name,w,{"before":[G,"--workers",str(w),W+"old-pipe2.wasm",*a],"now":[G,"--workers",str(w),W+"new-pipe2.wasm",*a],"go":[os.environ["PIPEGO"],*a]})
