"""Learns what loud guitars sound like, and what a rock ballad does: `heavy.py m.csv genre.txt old.csv other.txt`.
m.csv: what `kind` says about songs named `1_...` (filed under metal or hard rock) and `0_...` (anything else); genre.txt isn't
needed to learn; old.csv, other.txt: the songs and corrections of learn.py. Prints HEAVY and WEEP for mood.rs."""
import numpy as np,re,sys
from scipy.optimize import minimize
g=dict(l.rstrip('\n').rsplit('=',1) for l in open(sys.argv[2]))
R=[l.strip().split(',') for l in open(sys.argv[1])]
ROCK='AC_DC Arctic_Monkeys_I_Bet Blink_182 Deftones Foo_Fighters Green_Day Guns_N_Roses_Sweet Linkin_Park Metallica My_Chemical Nirvana Paramore Rage_Ag Rammstein Slipknot System_of'.split(); MAYBE='White_Stripes Strokes Franz_Fer Killers Olivia_Rodrigo_good Queen Muse Arctic Radiohead Imagine_D Evanescence Aerosmith Extreme Prodigy'.split()
D=[]
for r in R:
    n=r[0]; y=int(n[0]); D.append((n,y,r[1:]))
for l in open(sys.argv[3]):
    r=l.strip().split(','); n=r[0]; y=0
    if any(k in n for k in ROCK) and n[0]=='0': y=1
    elif any(k in n for k in MAYBE): continue
    D.append((n,y,r[1:]))
N=[d[0] for d in D]; y=np.array([d[1] for d in D],float); X=np.array([[float(v) for v in d[2]] for d in D])
def feats(X,mode):
    if mode==0: return X
    i,j=np.triu_indices(X.shape[1]); return np.c_[X,X[:,i]*X[:,j]]
def fit(Z,y,lam):
    A=np.c_[Z,np.ones(len(Z))]; s=2*y-1; w=np.where(y>0,.5/y.mean(),.5/(1-y.mean()))
    f=lambda b:(w*np.logaddexp(0,-s*(A@b))).sum()+lam*(b[:-1]**2).sum(); h=lambda b:-(A.T@(w*s/(1+np.exp(s*(A@b)))))+2*lam*np.r_[b[:-1],0]
    return minimize(f,np.zeros(A.shape[1]),jac=h,options=dict(maxiter=400)).x
BAL='Loathe_Is_It Overgrown_Waiting Dan_Vasc_Amaz Dan_Vasc_O_H Scorpions_Still Scorpions_When_You Scorpions_Follow Scorpions_Does Scorpions_Wind Scorpions_Send Sleep_Token_The_App Disturbed_The_Sound Skid_Row_Little Skid_Row_I_Rem 1916 Roses_Patience Staind Nutshell Nothing_Else_Matter Kiss_Beth Kiss_Forever Tallulah Vermilion_Pt Creed_With Creed_One_Last In_This_River Silent_Lucid Disarm Ohne_dich Tesla_Love ROADS_UNTR Iridescent November_Rain Snuff These_Dreams Heart_Alone Heart_Stairway Seize_the_Day So_Far_Away To_Be_with Wild_World Mama_I Lips_of Knockin Every_Rose I_Am_the_High Lift_Me_Up'.split()
OUT='Fade_to_Black Unforgiven Ecstasy Crimson_Vale_I_W Floods Dream_On Like_a_Stone Aqua_Reg Estranged Coming_Home Hero_of Turn_the_Page Metallica_One Mutter Resident_Evil Odin_Chants Christmas Xmas San_Fran Piano Truce Übers_Meer Stone_Cold'.split()
has=lambda n,l:any(k in n for k in l)
heavy=y>0; bal=np.array([h and has(n,BAL) for n,h in zip(N,heavy)]); out=np.array([h and has(n,OUT) and not has(n,BAL) for n,h in zip(N,heavy)])
flip=dict(l.strip().split('=') for l in open(sys.argv[4]))
old=[l.split(',')[0] for l in open(sys.argv[3])]; olds=set(old)
def cv(X,y,N,lam,tag,show=16):
    mu,sd=X.mean(0),X.std(0); Z=(X-mu)/sd; p=np.zeros(len(y)); o=np.random.default_rng(1).permutation(len(y))
    for k in range(10): t=o[k::10]; q=np.ones(len(y),bool); q[t]=0; p[t]=np.c_[Z[t],np.ones(len(t))]@fit(Z[q],y[q],lam)
    print(tag,lam,'missed %d of %d, wrong %d of %d'%(((p<0)&(y>0)).sum(),y.sum(),((p>0)&(y==0)).sum(),(y==0).sum()),'| at 1: missed %d wrong %d'%(((p<1)&(y>0)).sum(),((p>1)&(y==0)).sum()),'| at -1.5: missed',((p<-1.5)&(y>0)).sum(),'wrong',((p>-1.5)&(y==0)).sum())
    if show: print('   wrong',[N[i][2:36]+' %.1f'%p[i] for i in np.argsort(-p) if y[i]==0][:show]); print('   missed',[N[i][2:36]+' %.1f'%p[i] for i in np.argsort(p) if y[i]>0][:show])
    b=fit(Z,y,lam); w=b[:-1]/sd; return w,b[-1]-(w*mu).sum()
def out_(w,c,n): print('const %s: [f32; SAYS] = [%s];\nconst %s_FROM: f32 = %.3f;'%(n,', '.join('%.3f'%v for v in w),n,c))
# tender: the songs of before, and the heavy ones
idx=[];lab=[]
for i,n in enumerate(N):
    if out[i]: continue
    if n in olds:
        f=flip.get(n,n[0])
        if f=='-': continue
        idx.append(i); lab.append(float(f))
    elif heavy[i]: idx.append(i); lab.append(float(bal[i]))
idx=np.array(idx); w,c=cv(X[idx],np.array(lab),[N[i] for i in idx],1,'tender'); out_(w,c,'WEEP')
# heavy
k=~(bal|out); w2,c2=cv(X[k],y[k],[N[i] for i in np.nonzero(k)[0]],1,'rock'); out_(w2,c2,'HEAVY')
