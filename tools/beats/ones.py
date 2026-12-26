import numpy as np, glob, os
from scipy.optimize import minimize
X=[];Y=[];N=[]
for f in sorted(glob.glob('/tmp/ref/out/*.txt')):
    n=os.path.basename(f)[:-4]; r=np.loadtxt(f,ndmin=2); e=np.loadtxt(f'/tmp/ref/g1/{n}.txt',ndmin=2); m=np.loadtxt(f'/tmp/ref/m/{n}.m',ndmin=2)
    if len(r)<12 or r[:,1].max()!=4 or len(e)!=len(m): continue
    # our beats that are theirs, and where in the bar they say it is
    d=np.abs(e[:,0][:,None]-r[:,0][None]); j=d.argmin(1); ok=d.min(1)<.05
    if ok.mean()<.8: continue
    pos=(r[j,1]-1).astype(int); off=(pos-np.arange(len(e)))%4; c=np.bincount(off[ok],minlength=4)
    if c.max()/c.sum()<.9: continue
    o=c.argmax(); F=np.zeros((4,m.shape[1])); 
    for p in range(4): F[p]=m[(np.arange(len(e))+0)%4==p].mean(0)
    X.append(F); Y.append(o); N.append(n)   # tick i has position (i+o)%4
X=np.array(X);Y=np.array(Y); print(len(X),np.bincount(Y))
K=X.shape[2]; mu=X.mean((0,1)); X=X-mu
def score(w,X): # for offset o: sum_p w[(p+o)%4].F[p]
    W=w.reshape(4,K); return np.stack([sum((X[:,p]@W[(p+o)%4]) for p in range(4)) for o in range(4)],1)
def loss(w,X,Y,l):
    s=score(w,X); s=s-s.max(1,keepdims=True); return -(s[np.arange(len(Y)),Y]-np.log(np.exp(s).sum(1))).mean()+l*(w@w)
for l in (.001,.003,.01,.03):
    acc=[];lo=[]
    for k in range(5):
        t=np.arange(len(Y))%5==k; w=minimize(loss,np.zeros(4*K),args=(X[~t],Y[~t],l)).x; s=score(w,X[t]); acc+=list(s.argmax(1)==Y[t]); lo+=list((s.argmax(1)-Y[t])%4)
    print(l,np.mean(acc),np.bincount(lo,minlength=4))
w=minimize(loss,np.zeros(4*K),args=(X,Y,.003)).x; W=w.reshape(4,K); W=W-W.mean(0); print(np.round(W,2)); np.save('/tmp/ref/W.npy',W)
