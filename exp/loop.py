import re,sys
def loops(f):
    I=[]
    for l in open(f):
        t=re.match(r'\s*([0-9a-f]+):\s+(\S+)\s*(.*)',l)
        if t: I.append((int(t[1],16),t[2],t[3].strip()))
    ix={a:i for i,(a,_,_) in enumerate(I)}; best=None
    for i,(a,o,r) in enumerate(I):
        if o.startswith(('b.','cb','tb')) or o=='b':
            m=re.search(r'0x([0-9a-f]+)',r)
            if m and int(m[1],16) in ix:
                j=ix[int(m[1],16)]
                if j<i:
                    B=I[j:i+1]; n=sum(x[1] in('ror','eor') for x in B)
                    if n>=60 and not any(x[1]in('ret','bl','blr') for x in B) and (best is None or n/len(B)>best[0]): best=(n/len(B),B)
    return best[1] if best else []
for f in sys.argv[1:]:
    B=loops(f); mem=[x for x in B if x[1].startswith(('ld','st'))]
    print(f,len(B),'mem',len(mem),'mov',sum(x[1]=='mov' for x in B))
    print('  '+'; '.join(f"{i}:{o} {r}" for i,(a,o,r) in enumerate(B) if o.startswith(('ld','st')) or o=='mov'))
