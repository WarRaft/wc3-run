"""How much of a run's main thread some code takes, with what it calls: by a
part of its name (ours) or a range of the guest's addresses.

  python3 -I tools/share.py target/bench/<replay> 9particles 6f7e5600:6f7e6600

(tests/bench.sh with PROFILE makes the sample; profile.py gives the whole.)
"""
import re,bisect,sys
D=sys.argv[1]; J=sorted((int(a,16),int(b,16),int(c,16)) for a,b,c in (l.split()[:3] for l in open(D+'.jit') if len(l.split())>=3)); K=[j[0] for j in J]
def g(a):
    i=bisect.bisect_right(K,a)-1
    return J[i][2] if i>=0 and a<J[i][0]+J[i][1] else None
W=[w.split(':') for w in sys.argv[2:]]
on=False; st=[]; tot=0; hit=[0]*len(W)
for l in open(D+'.sample',errors='replace').read().split('Sort by top')[0].split('\n'):
    m=re.match(r'^(    [ +!:|]*)(\d+) (.*)$',l)
    if not m: continue
    dep,n,s=len(m[1]),int(m[2]),m[3]
    if s.startswith('Thread_'):
        on=s.endswith(': main'); st=[]
        if on: tot=n
        continue
    if not on: continue
    while st and st[-1][0]>=dep: st.pop()
    f=s; a=re.search(r'\[0x([0-9a-f]+)\]',s); ga=g(int(a[1],16)) if a else None
    for i,w in enumerate(W):
        ok = (int(w[0],16)<=ga<int(w[1],16) if len(w)==2 and ga else len(w)==1 and w[0] in s)
        if ok and not any(i in x[1] for x in st): hit[i]+=n
        if ok: f=(f,i) if not isinstance(f,tuple) else f+(i,)
    st.append((dep,set(f[1:]) if isinstance(f,tuple) else set()))
print(tot,{':'.join(w):f'{100*h/tot:.2f}%' for w,h in zip(W,hit)})
