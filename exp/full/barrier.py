import subprocess,re,statistics as st,os,sys
D=os.path.dirname(os.path.abspath(__file__))+"/"; G=os.environ["GREENT"]; R=int(os.environ.get("ROUNDS","15"))
try: print("cpu",next(l.split(":")[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name")))
except Exception: print("cpu ?")
import time
P=[("richards",1,["b-richards.wasm"]),("splay",1,["b-splay.wasm"]),("records",1,["b-records.wasm"]),("strings",1,["b-strings.wasm"]),("trees-1",1,["b-trees.wasm"]),
   ("map get",1,["mapi.wasm","get","6000000"]),("map set",1,["mapi.wasm","map","6000000"]),
   ("live",1,["both.wasm","live","1","6"]),("live",4,["both.wasm","live","4","12"]),("trees",1,["both.wasm","trees","1","4"]),("trees",4,["both.wasm","trees","4","8"])]
def one(w,a,x):
    t=time.perf_counter(); o=subprocess.run([G,"--workers",str(w),D+a[0],*a[1:]],capture_output=True,text=True,timeout=120,env={**os.environ,"GREENT_X_BARRIER":x}); t=(time.perf_counter()-t)*1e3
    m=re.search(r"(?:Richards/Richards|Splay/Splay) ([\d.]+)",o.stdout)
    if m: return 1/float(m[1])
    m=re.search(r"([\d.]+) ns each",o.stdout) or re.search(r"^ms ([\d.]+) ",o.stdout)
    if not m and o.returncode: print("FAILED",a,x,o.stderr[-200:]); sys.exit(1)
    return float(m[1]) if m else t
# compile once into the cache, per form
F={"-":"","again":"","l":"l"}
for n,w,a in P:
    r={k:[] for k in F}
    for i in range(R+1):
        for k,x in F.items():
            os.environ["HOME"]=os.environ["XDG_CACHE_HOME"]=os.environ["RUNNER_TEMP"]+"/cache-"+(x or "none")
            v=one(w,a,x)
            if i: r[k].append(v)
    b=st.median(r["-"]); print(f"{n:9}{w} "+"  ".join(f"{k} {100*(st.median(v)/b-1):+5.1f}%" for k,v in r.items() if k!="-")+f"   ({b:.4g})",flush=True)
