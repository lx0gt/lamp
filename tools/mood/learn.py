"""Learns what a slow, tender song sounds like: `kind *.f32 > m.csv`, then this. Names start with 1_ for songs nobody would
jump to and 0_ for the rest. Prints what goes into mood.rs and how often it's wrong about songs it hasn't seen."""
import sys,numpy as np
from scipy.optimize import minimize
R=[l.strip().split(',') for l in open(sys.argv[1])]; N=[r[0] for r in R]; X=np.array([[float(v) for v in r[1:]] for r in R]); y=np.array([n[0]=='1' for n in N],float)
FLIP=dict(l.strip().split('=') for l in open(sys.argv[2])) if len(sys.argv)>2 else {}
keep=[i for i,n in enumerate(N) if FLIP.get(n)!='-']; y=np.array([float(FLIP.get(n,y[i])) if FLIP.get(n)!='-' else 0 for i,n in enumerate(N)])[keep]; X=X[keep]; N=[N[i] for i in keep]
mu,sd=X.mean(0),X.std(0); Z=(X-mu)/sd
def fit(Z,y,lam):
    A=np.c_[Z,np.ones(len(Z))]; s=2*y-1; w=np.where(y>0,.5/y.mean(),.5/(1-y.mean()))
    f=lambda b:(w*np.logaddexp(0,-s*(A@b))).sum()+lam*(b[:-1]**2).sum(); g=lambda b:-(A.T@(w*s/(1+np.exp(s*(A@b)))))+2*lam*np.r_[b[:-1],0]
    return minimize(f,np.zeros(A.shape[1]),jac=g).x
best=None
for lam in(.3,1,3,8):
    p=np.zeros(len(y)); o=np.random.default_rng(0).permutation(len(y))
    for k in range(10):
        t=o[k::10]; m=np.ones(len(y),bool); m[t]=0; p[t]=np.c_[Z[t],np.ones(len(t))]@fit(Z[m],y[m],lam)
    e=((p>0)!=(y>0)).sum(); print('lam',lam,'wrong',e,'of',len(y),' tender missed',int(((p<0)&(y>0)).sum()),' others taken for tender',int(((p>0)&(y==0)).sum())); best=min(best or (9e9,),(e,lam,p),key=lambda a:a[0])
e,lam,p=best
for i in np.argsort(p):
    if (p[i]>0)!=(y[i]>0): print('  ',N[i][:50],round(p[i],2))
b=fit(Z,y,lam); w=b[:-1]/sd; print('const WEIGH: [f32; SAYS] = [%s];\nconst START: f32 = %.3f;'%(', '.join('%.3f'%v for v in w),b[-1]-(w*mu).sum()))
