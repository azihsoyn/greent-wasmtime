"""Writes exp/names.c: the hot loop of xchacha20 with other register names, and chains of two instructions."""
import re,sys,os
os.chdir(sys.argv[1]); exec(open('loop.py').read().split('for f in sys.argv')[0])
def body(f): return [(o,r) for _,o,r in loops(f)][:-2]
a,b=body('mm/xc-v3-0.s'),body('mm/xc-v3-1.s'); n2=body('mm/xc-n2-0.s')
def fold(B,inplace):
    B=[list(x) for x in B]
    for i in range(len(B)-1):
        if B[i][0]!='eor' or B[i+1][0]!='ror': continue
        d,s1,s2=B[i][1].split(', '); r,s,n=B[i+1][1].split(', ')
        if s!=d: continue
        t=r if inplace else 'w21'
        if d!=r and any(re.search(r'\b%s\b'%d,x) for x in reads_until_write(B,i+2,d)): continue
        B[i][1]=f'{t}, {s1}, {s2}'; B[i+1][1]=f'{r}, {t}, {n}'
    return B
def reads_until_write(B,i,d):
    out=[]
    for k in range(i,i+len(B)):
        o,r=B[k%len(B)]; p=r.split(', '); out.append(', '.join(p[1:]))
        if p[0]==d: break
    return out
K={}
for n,B in(('xchacha before',a),('xchacha link',b),('xchacha n2 order',n2)):
    K[n]=(B,1); K[n+', all in place']=(fold(B,True),1); K[n+', none in place']=(fold(B,False),1)
two={'add':'add {d}, {s}, w2','eor':'eor {d}, {s}, w3','ror':'ror {d}, {s}, #7','sub':'sub {d}, {s}, w4','lsl':'lsl {d}, {s}, #3','and':'and {d}, {s}, w5'}
K['one add']=([two['add'].format(d='w1',s='w1').split(' ',1)]*100,100)
for p in two:
    for q in two:
        for n,t in(('in place','w1'),('new',None)):
            I=[]
            for k in range(50):
                c='w%d'%(1 if t else (1,6,7,8)[k%4]); t2=t or 'w%d'%(9,10,11,12)[k%4]; nx='w%d'%(1 if t else (1,6,7,8)[(k+1)%4])
                I+= [two[p].format(d=t2,s=c).split(' ',1),two[q].format(d=nx,s=t2).split(' ',1)]
            if not t: I+= [('mov','w1, '+nx)] if nx!='w1' else []
            K[f'{p}+{q} {n}']=(I,50)
clob=','.join(f'"x{i}"' for i in range(1,29) if i!=18)
o=['#include <stdio.h>\n#include <time.h>\nstatic double now(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec*1e9+t.tv_nsec;}']
names=[]
for i,(n,(B,per)) in enumerate(K.items()):
    s='\\n'.join(f'{x[0]} {x[1]}' for x in B)
    o.append(f'__attribute__((noinline,aligned(64))) static void f{i}(long n){{__asm__ volatile("mov x25,#0\\n.p2align 6\\n1:{s}\\nsubs %0,%0,#1\\nb.ne 1b":"+r"(n)::{clob},"cc");}}')
    names.append((n,per,len(B)))
o.append('static struct{const char*n;void(*f)(long);int per;int len;}K[]={'+','.join(f'{{"{n}",f{i},{p},{l}}}' for i,(n,p,l) in enumerate(names))+'};')
o.append('''int main(void){int N=sizeof K/sizeof*K;double best[200];for(int i=0;i<N;i++)best[i]=1e30;
for(int r=0;r<30;r++)for(int i=0;i<N;i++){double t=now();K[i].f(20000);t=(now()-t)/20000/K[i].per;if(t<best[i])best[i]=t;}
double u=0;for(int i=0;i<N;i++)if(!__builtin_strcmp(K[i].n,"one add"))u=best[i];
for(int i=0;i<N;i++)printf("NAMES %-36s %7.2f cycles\\n",K[i].n,best[i]/u);}''')
print('\n'.join(o))
