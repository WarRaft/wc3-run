"""Where a run's main thread spends its time: macOS's `sample` read with the
JIT's map (WC3RUN_JITMAP), the guest's code by its functions' names
(symbols/, Ghidra's bounds by tools/ghidra/functions.sh).

  python3 -I tools/profile.py <run> <Game.dll>

<run>.sample and <run>.jit: tests/bench.sh with PROFILE makes them. A
function's own share, its share with what it calls, who called it; then the
shares by part of the frame (the drawing's flush, a stage's, the present,
the scripts ...), the guest's code and ours apart.
"""
import os
import re,sys,collections,bisect
HERE=os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
D=sys.argv[1]
J=[]
for l in open(D+'.jit'):
    p=l.split()
    if len(p)>=3: J.append((int(p[0],16),int(p[1],16),int(p[2],16)))
J.sort(); K=[j[0] for j in J]
def g(a):
    i=bisect.bisect_right(K,a)-1
    return J[i][2] if i>=0 and a<J[i][0]+J[i][1] else None
L=open(D+'.sample',errors='replace').read().split('Sort by top')[0].split('\n')
N=[];on=False
for l in L:
    m=re.match(r'^(    [ +!:|]*)(\d+) (.*)$',l)
    if not m: continue
    s=m.group(3)
    if s.startswith('Thread_'): on=s.endswith(': main'); continue
    if on:
        a=re.search(r'\[0x([0-9a-f]+)',s); x=g(int(a.group(1),16)) if '???' in s and a else None
        N.append((len(m.group(1)),int(m.group(2)),x if x else s[:60]))
self_=collections.Counter();incl=collections.Counter();st=[]
for i,(ind,n,s) in enumerate(N):
    while st and st[-1][0]>=ind: st.pop()
    if s not in [x[1] for x in st]: incl[s]+=n
    st.append((ind,s)); kids=0;ci=None
    for k in range(i+1,len(N)):
        if N[k][0]<=ind: break
        if ci is None: ci=N[k][0]
        if N[k][0]==ci: kids+=N[k][1]
    self_[s]+=n-kids
import subprocess
gs=sorted({s for _,_,s in N if isinstance(s,int) and 0x6f000000<=s<0x6fd00000})
T=HERE+'/tools/ghidra/functions.sh'
G=sys.argv[2]
o=subprocess.run([T,G]+['%x'%a for a in gs],capture_output=True,text=True).stdout
M={}
for l in o.split('\n'):
    p=l.split(None,2)
    if len(p)==3: M[int(p[0],16)]=p[1]+' '+p[2]
fn=lambda s: M.get(s,hex(s)) if isinstance(s,int) else s.split(' ')[0][-60:]
S=collections.Counter(); C=collections.defaultdict(collections.Counter)
for s,n in self_.items(): S[fn(s)]+=n
I=collections.Counter();st=[]
for ind,n,s in N:
    while st and st[-1][0]>=ind: st.pop()
    f=fn(s)
    if f not in [x[1] for x in st]: I[f]+=n
    if st and st[-1][1]!=f: C[f][st[-1][1]]+=n
    st.append((ind,f))
tot=sum(self_.values())
print('TOTAL',tot); print('FUNCTIONS SELF')
for f,n in S.most_common(60): print('%5.1f%%'%(100*n/tot),f,'  incl %.1f%%'%(100*I[f]/tot),'  <-',', '.join(a.split(' ')[0]+':%d'%b for a,b in C[f].most_common(3)))
print('INCLUSIVE')
for f,n in I.most_common(70): print('%5.1f%%'%(100*n/tot),f)
print('GROUPS')
g=sum(n for s,n in self_.items() if isinstance(s,int)); print('guest code %.1f%%'%(100*g/tot),' distinct functions',len([1 for f in S if f.startswith('6f')]))
# where the time goes by the nearest named ancestors
A=collections.Counter();st=[]
marks=['on_interpret','stages5flush','stages10draw_stage','gpu7present','pump_after','gpu4draw','platforms4walk','6f395900','6f39a6f0']
for i,(ind,n,s) in enumerate(N):
    while st and st[-1][0]>=ind: st.pop()
    f=fn(s); st.append((ind,f)); kids=0;ci=None
    for k in range(i+1,len(N)):
        if N[k][0]<=ind: break
        if ci is None: ci=N[k][0]
        if N[k][0]==ci: kids+=N[k][1]
    own=n-kids
    if own<=0: continue
    path=[x[1] for x in st]
    m=next((a for x in reversed(path) for a in marks if a in x),'other')
    A[m+(' guest' if isinstance(s,int) else ' host')]+=own
for a,n in A.most_common(): print('%5.1f%%'%(100*n/tot),a)
B=collections.Counter()
for s,n in self_.items():
    if isinstance(s,int): B[fn(s)[:5]+'xxx']+=n
for a,n in B.most_common(30): print('%5.1f%%'%(100*n/tot),a)
print('BYMARK')
for want in ('stages5flush','stages10draw_stage','other'):
    C=collections.Counter();st=[]
    for i,(ind,n,s) in enumerate(N):
        while st and st[-1][0]>=ind: st.pop()
        f=fn(s); st.append((ind,f)); kids=0;ci=None
        for k in range(i+1,len(N)):
            if N[k][0]<=ind: break
            if ci is None: ci=N[k][0]
            if N[k][0]==ci: kids+=N[k][1]
        own=n-kids
        if own<=0 or not isinstance(s,int): continue
        m=next((a for x in reversed([x[1] for x in st]) for a in marks if a in x),'other')
        if m==want: C[f]+=own
    print(want,'; '.join('%s %.1f'%(f[:32],100*n/tot) for f,n in C.most_common(32)))
