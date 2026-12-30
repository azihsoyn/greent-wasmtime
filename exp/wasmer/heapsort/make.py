import sys
d,o=sys.argv[1:]; L=open(d).read().split('\n')
s='\n'.join(x.strip() for x in L)
import re
s=re.sub(r' ;; label = @\d+','',s); s=re.sub(r' \(;[^;]*;\)','',s)
A='''loop
block
block
local.get 3
local.get 9
i32.lt_s
br_if 0
local.get 3
local.set 2
br 1
end
'''
i=s.index(A); assert s.count(A)==1
E_='''local.get 1
local.get 8
i32.const 3
i32.shl
i32.add
local.get 11
f64.store
'''
j=s.index(E_,i); old=s[i:j]; print(old.count('\n'))
at=lambda n:f'local.get 1\nlocal.get {n}\ni32.const 3\ni32.shl\ni32.add\nf64.load\n'
lt='local.get 10\nlocal.get 11\nf64.lt\n'
stop='local.get 8\nlocal.set 2\n'
pair=at(3)+'local.tee 11\n'+'local.get 1\nlocal.get 3\ni32.const 1\ni32.or\nlocal.tee 3\ni32.const 3\ni32.shl\ni32.add\nf64.load\nlocal.tee 12\nf64.lt\n'
V={}
V['value']='loop\nblock\nblock\nlocal.get 3\nlocal.get 9\ni32.lt_s\nbr_if 0\nlocal.get 3\nlocal.set 2\n'+at(3)+'local.set 11\nbr 1\nend\nlocal.get 3\nlocal.set 2\n'+pair+'i32.eqz\nbr_if 0\nlocal.get 3\nlocal.set 2\nlocal.get 12\nlocal.set 11\nend\nblock\n'+lt+'br_if 0\n'+stop+'br 2\nend\n'
V['dup']='loop\nblock\nblock\nblock\nlocal.get 3\nlocal.get 9\ni32.lt_s\nbr_if 0\nlocal.get 3\nlocal.set 2\n'+at(3)+'local.set 11\n'+lt+'br_if 2\nbr 1\nend\nlocal.get 3\nlocal.set 2\nblock\n'+pair+'i32.eqz\nbr_if 0\nlocal.get 3\nlocal.set 2\nlocal.get 12\nlocal.set 11\n'+lt+'br_if 2\nbr 1\nend\n'+lt+'br_if 1\nend\n'+stop+'br 2\nend\n'
m=s.index('(local ',s.rfind('(func',0,i)); e=s.index(')',m); print(s[m:e])
assert s[m:e].count('f64')==2
for n,b in {'base':old,**V}.items():
    t=s[:e]+(' f64' if n!='base' else '')+s[e:i]+b+s[j:]
    open(f'{o}/heapsort-{n}.wat','w').write(t)
