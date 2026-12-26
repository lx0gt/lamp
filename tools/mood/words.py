"""Learns what a sad song sounds and reads like when it has rap drums: those fool the ear, so the words count too.
`kind *.f32 > m.csv`, then `python3 words.py m.csv words_dir other.txt`: words_dir has the words of each song as
<name>.txt. `rap.txt` names the ones that are rap or r&b (a pattern to a line). Writes crates/lamp-core/src/words.txt
(a word, what it says about how sad a song is, what it says about whether it's rap) and prints the numbers for mood.rs."""
import re,os,sys,collections,numpy as np
from scipy.optimize import minimize
HERE=os.path.dirname(os.path.abspath(__file__)); KEEP=220
FLIP=dict(l.strip().split('=') for l in open(sys.argv[3])); RAP=re.compile('|'.join(l.strip() for l in open(HERE+'/rap.txt')))
# not words to have lying about in here
NO=re.compile(r"^(nigg|fag|dyke|retard|whore|hoe|bitch|pussy|dick|cock|slut)")
N,X,y,W=[],[],[],[]
for l in open(sys.argv[1]):
    n,*v=l.strip().split(',')
    if FLIP.get(n)=='-': continue
    p=f'{sys.argv[2]}/{n}.txt'; t=(open(p).read() if os.path.exists(p) else '').lower().replace('’',"'")
    c=collections.Counter(re.findall(r"[a-z]+(?:'[a-z]+)?",t)); s=sum(c.values())
    # English, and enough of it
    if s<=40 or len(re.findall('[a-z]',t))<=.9*len(re.findall(r'\w',t)) or sum(c[k] for k in('the','you','i','me','and','my'))<=.08*s: continue
    N.append(n); X.append([float(a) for a in v]); y.append(float(FLIP.get(n,n[0]))); W.append({k:min((a/s*100)**.5,1.6) for k,a in c.items()})
X=np.array(X); y=np.array(y); who=np.array(['_'.join(n[2:].split('_')[:2]) for n in N]); rap=np.array([bool(RAP.search(n[2:])) for n in N])
by=collections.defaultdict(set); of=collections.Counter()
for w,a in zip(W,who):
    for k in w: by[k].add(a); of[k]+=1
V=sorted(k for k in by if of[k]>=18 and len(by[k])>=12 and not NO.match(k)); A=np.array([[w.get(k,0) for k in V] for w in W])
mu,sd=X.mean(0),X.std(0); Z=(X-mu)/sd
def fit(Z,y,lam):
    B=np.c_[Z,np.ones(len(Z))]; s=2*y-1; w=np.where(y>0,.5/y.mean(),.5/(1-y.mean())); L=np.r_[np.full(Z.shape[1],lam),0]
    f=lambda b:(w*np.logaddexp(0,-s*(B@b))).sum()+(L*b*b).sum(); g=lambda b:-(B.T@(w*s/(1+np.exp(np.clip(s*(B@b),-50,50)))))+2*L*b
    return minimize(f,np.zeros(B.shape[1]),jac=g,method='L-BFGS-B').x
def learn(m,y):
    """all the words, then again with only those that say the most"""
    a=A[m]-A[m].mean(0); k=np.sort(np.argsort(-np.abs(fit(np.c_[a,Z[m]],y[m],2.)[:len(V)])*a.std(0))[:KEEP])
    b=fit(np.c_[a[:,k],Z[m]],y[m],2.); return k,b[:len(k)],b[len(k):-1],b[-1]-A[m].mean(0)[k]@b[:len(k)]
say=lambda r,m:A[m][:,r[0]]@r[1]+Z[m]@r[2]+r[3]
# singers it hasn't heard before
P=np.zeros((2,len(y))); all_=sorted(set(who))
for seed in range(5):
    o=np.random.default_rng(seed).permutation(len(all_)); f=np.array([{all_[a]:q%10 for q,a in enumerate(o)}[a] for a in who])
    for k in range(10): P[0,f==k]+=say(learn((f!=k)&rap,y),f==k)/5; P[1,f==k]+=say(learn(f!=k,rap.astype(float)),f==k)/5
sad=y>0; print(f'{rap.sum()} rap songs: sad ones missed {(P[0][rap&sad]<0).sum()} of {(rap&sad).sum()}, others taken for sad {(P[0][rap&~sad]>0).sum()} of {(rap&~sad).sum()}; rap not noticed {(P[1][rap]<0).sum()} of {rap.sum()}, noticed where there is none {(P[1][~rap]>0).sum()} of {(~rap).sum()}')
F,K=learn(rap,y),learn(np.ones(len(y),bool),rap.astype(float)); w=collections.defaultdict(lambda:[0,0])
for j,r in enumerate((F,K)):
    for k,v in zip(r[0],r[1]): w[V[k]][j]=v
    name=('ACHE','RAP')[j]; b=r[2]/sd; print('const %s: [f32; SAYS] = [%s];\nconst %s_FROM: f32 = %.3f;'%(name,', '.join('%.3f'%v for v in b),name,r[3]-(b*mu).sum()))
open(HERE+'/../../crates/lamp-core/src/words.txt','w').write(''.join(f'{k} {a:.3f} {b:.3f}\n' for k,(a,b) in sorted(w.items())))
if len(sys.argv)>4:
    for n in N:
        if sys.argv[4] in n: m=np.array([a==n for a in N]); print(n,say(F,m),say(K,m))
