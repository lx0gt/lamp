import numpy as np, glob, os, sys
d=sys.argv[1]; ext=sys.argv[2] if len(sys.argv)>2 else 'txt'; show=int(sys.argv[3]) if len(sys.argv)>3 else 14
def F(a,b,w=.07):
    if len(a)==0 or len(b)==0: return 0
    m=sum(np.min(np.abs(b-x))<w for x in a); r=sum(np.min(np.abs(a-x))<w for x in b); p,q=m/len(a),r/len(b); return 2*p*q/(p+q+1e-9)
R=[]
for f in sorted(glob.glob('/tmp/ref/out/*.txt')):
    n=os.path.basename(f)[:-4]; g=f'{d}/{n}.{ext}'
    if not os.path.exists(g): continue
    r=np.loadtxt(f,ndmin=2); 
    try: e=np.loadtxt(g,ndmin=2)
    except Exception: e=np.zeros((0,3))
    if len(r)<8: continue
    if e.size==0: R.append((0,0,n,0,0,0,'none',0,0)); continue
    a=e[:,0]; b=r[:,0]; end=max(b.max(),1)
    lo=float(os.environ.get('FROM',0)); a=a[a>=lo]; b=b[b>=lo]
    if len(a)<3: R.append((0,0,n,0,0,0,'none',0,0)); continue
    f0=F(a,b); pa,pb=np.median(np.diff(a)),np.median(np.diff(b))
    mid=(b[1:]+b[:-1])/2; dbl=np.sort(np.concatenate([b,mid])); opts=dict(same=b,double=dbl,half0=b[::2],half1=b[1::2],off=mid,thr=np.sort(np.concatenate([b[:-1]+np.diff(b)/3*k for k in range(3)])),th2=np.sort(np.concatenate([b,mid]))[::3])
    s={k:F(a,v) for k,v in opts.items()}; k=max(s,key=s.get)
    near=[a[np.argmin(np.abs(a-x))]-x for x in b if np.min(np.abs(a-x))<.07]
    ones=b[r[:,1][r[:,0]>=lo]==1]; 
    ea=a[e[:,1][e[:,0]>=lo]==1]; fo=F(ea,ones) if len(ea) and len(ones) else 0
    R.append((f0,s[k],n,60/pa,60/pb,np.mean(near)*1000 if near else 0,k,fo,np.std(near)*1000 if near else 0))
R.sort(); A=np.array([[x[0],x[1],x[5],x[7],x[8]] for x in R])
fl=[x for x in R if x[6] in('same','double','half0','half1')]
print(f'{len(R)} songs  F {A[:,0].mean():.3f}  any level {A[:,1].mean():.3f}  >0.85: {np.mean(A[:,0]>.85):.2f} / {np.mean(A[:,1]>.85):.2f}   off {np.median(A[:,2]):.0f} ms  jitter {np.median(A[:,4]):.0f} ms   ones {A[:,3].mean():.3f}')
import collections; print(collections.Counter(x[6] for x in R))
for x in sorted(R,key=lambda x:x[1])[:show]: print(f'{x[0]:.2f} {x[1]:.2f} {x[6]:7} {x[3]:6.1f} ref {x[4]:6.1f} {x[5]:5.0f}ms {x[2]}')
