import subprocess,re,statistics as st,os,sys
D=os.path.dirname(os.path.abspath(__file__))+"/"; G=os.environ["GREENT"]; N=6000000; R=int(os.environ.get("ROUNDS","9"))
try: print("cpu",next(l.split(":")[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name")))
except Exception: print("cpu ?")
def one(c,env={}):
    o=subprocess.run(c,capture_output=True,text=True,timeout=120,env={**os.environ,**env}); m=re.search(r"([\d.]+) ns each, sum (\d+)",o.stdout)
    if not m: print("FAILED",c,o.stderr[-300:]); sys.exit(1)
    return float(m[1]),m[2]
for size in ("","-small"):
    for m in ("rand","get","map"):
        F={"now":[G,"--workers","1",D+f"mapi{size}.wasm"],"nohash":[G,"--workers","1",D+f"maph{size}.wasm"],"onearray":[G,"--workers","1",D+f"mapk{size}.wasm"],"go":[os.environ["MAPGO"]+size]}
        r={k:[] for k in F}; s=set()
        for _ in range(R):
            for k,c in F.items():
                a=one(c+[m,str(N)],{"GOMAXPROCS":"1"}); r[k].append(a[0]); s.add(a[1])
        print(f"{size or '-big':7}{m:5}"," ".join(f"{k} {st.median(v):6.2f}" for k,v in r.items()),"sums ok" if len(s)==1 else s,flush=True)
