"""Six nods that follow each other for ever: cut out, held still in the frame, every nod's lowest point at a known picture."""
import cv2,numpy as np,json,struct,sys
from scipy.signal import savgol_filter
A=np.load('a.npy').astype(np.float32)/255; v=cv2.VideoCapture('walk.mp4'); F=[]
while True:
    ok,f=v.read()
    if not ok: break
    F.append(f)
N=len(F); nods=json.load(open('nods.json'))['nods']; H,W=F[0].shape[:2]
def box(x,r): return cv2.blur(x,(2*r+1,)*2)
def guided(I,p,r,e):
    mi,mp=box(I,r),box(p,r); c=box(I*p,r)-mi*mp; va=box(I*I,r)-mi*mi; a=c/(va+e); b=mp-a*mi; return box(a,r)*I+box(b,r)
g=[cv2.cvtColor(f,cv2.COLOR_BGR2GRAY).astype(np.float32)/255 for f in F]; M=[]
for i in range(N):
    a=cv2.resize(A[i],(W,H),interpolation=cv2.INTER_CUBIC); I=np.clip(g[i]*3,0,1); q=guided(I,a,7,2e-3); d=cv2.GaussianBlur(a,(0,0),9); M.append(np.clip((np.where((d>.04)&(d<.96),q,a)-.12)/.76,0,1))
# where his head is, against the first picture; what's slow in it is the camera's drift
c0=M[0][330:760,640:900]; T=[]
for i in range(N):
    r=cv2.matchTemplate(M[i][230:880,520:1040],c0,cv2.TM_CCOEFF_NORMED); _,_,_,at=cv2.minMaxLoc(r); 
    x,y=at; sx=sy=0.
    if 0<x<r.shape[1]-1: a,b,c=r[y,x-1:x+2]; sx=.5*(a-c)/(a-2*b+c)
    if 0<y<r.shape[0]-1: a,b,c=r[y-1:y+2,x]; sy=.5*(a-c)/(a-2*b+c)
    T.append((x+sx-120,y+sy-100))
T=np.array(T)
# lights right behind his brow bite into it for a few pictures: the ones around know better
Q=[m.copy() for m in M]; G0={}
for i in range(N):
    nb=[]
    for k in(i-5,i-4,i-3,i+3,i+4,i+5):
        if 0<=k<N: nb.append(cv2.warpAffine(Q[k],np.float32([[1,0,T[i,0]-T[k,0]],[0,1,T[i,1]-T[k,1]]]),(W,H)))
    # only a bite that's narrower than a brow is one: filled no further than closing it would
    z=np.minimum(np.median(nb,0),cv2.morphologyEx(Q[i],cv2.MORPH_CLOSE,cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(61,61)))); r=np.zeros((H,W),np.float32); cv2.rectangle(r,(560,300),(1000,470),1,-1); r=cv2.GaussianBlur(r,(0,0),14)
    core=((z-Q[i]>.10)*r>.5).astype(np.uint8); big=cv2.erode(core,np.ones((9,9))); 
    if big.any() or i in(78,79,80,81): near=cv2.GaussianBlur(cv2.dilate(np.maximum(big,cv2.erode(core,np.ones((3,3)))) if i<90 else big,cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(41,41))).astype(np.float32),(0,0),5); M[i]=np.maximum(M[i],np.clip((z-.08)/.35,0,1)*near); G0[i]=near; print('bite at',i,int(core.sum()))
mid=[(a+b)/2 for a,b in zip(nods,nods[1:])]; me=np.array([T[a:b].mean(0) for a,b in zip(nods,nods[1:])]); D=np.stack([np.interp(np.arange(N),mid,me[:,k]) for k in(0,1)],1); D=np.stack([savgol_filter(D[:,k],41,2) for k in(0,1)],1)-me.mean(0)
print('drift taken out: x %.0f..%.0f y %.0f..%.0f'%(D[:,0].min(),D[:,0].max(),D[:,1].min(),D[:,1].max()))
mv=lambda im,i,ex=(0,0): cv2.warpAffine(im,np.float32([[1,0,-D[i,0]+ex[0]],[0,1,-D[i,1]+ex[1]]]),(W,H),flags=cv2.INTER_LINEAR,borderMode=cv2.BORDER_REPLICATE)
er=lambda x: cv2.erode(x,np.ones((9,9))); sd=lambda al: (lambda m: cv2.distanceTransform(m,cv2.DIST_L2,5)-cv2.distanceTransform(1-m,cv2.DIST_L2,5))((al>.5).astype(np.uint8))
R=T-D; a0,z0=nods[1],nods[-1]; last=nods[-2]
X0,X1=600,1860; w,h=int((X1-X0)*.7)//8*8,int(H*.7)//8*8; out=[]; pos=[]
for i in range(a0,z0):
    al,de=mv(M[i],i),mv(cv2.GaussianBlur(g[i],(0,0),1.2),i); p=R[i].copy()
    if i>=last:
        # over the whole last nod he turns into himself at the same moment of the first one
        t=(i-last)/(z0-last); u=t*t*(3-2*t); kf=nods[0]+t*(nods[1]-nods[0]); k=int(round(kf)); s=(R[i]-R[k]); al0=al; al2,de2=mv(M[k],k,s),mv(cv2.GaussianBlur(g[k],(0,0),1.2),k,s)
        m=sd(al)*(1-u)+sd(al2)*u; hard=np.clip(m*.6+.5,0,1); fuzz=al*(1-u)+al2*u; edge=np.clip(1-np.abs(sd(al)-sd(al2))/5,0,1); al=hard*(1-edge)+fuzz*edge; de=de*er(al0)*(1-u)+de2*er(al2)*u
        ex=(R[k]-R[i])*u; M_=np.float32([[1,0,ex[0]],[0,1,ex[1]]]); al=cv2.warpAffine(al,M_,(W,H),borderMode=cv2.BORDER_REPLICATE); de=cv2.warpAffine(de,M_,(W,H),borderMode=cv2.BORDER_REPLICATE); p+=ex
    al=cv2.resize(al[:,X0:X1],(w,h),interpolation=cv2.INTER_AREA); de=cv2.resize(np.clip((de-.018)*4.5,0,1)[:,X0:X1],(w,h),interpolation=cv2.INTER_AREA)*cv2.GaussianBlur(cv2.erode((al>.97).astype(np.float32),np.ones((5,5))),(0,0),1)
    im=np.vstack([al,de]); ok,b=cv2.imencode('.jpg',(im*255+.5).astype(np.uint8),[cv2.IMWRITE_JPEG_QUALITY,78]); out.append(b.tobytes()); pos.append(p)
pos=np.array(pos); step=np.roll(pos,-1,0)-pos; low=[n-a0 for n in nods if a0<=n<z0]; print('pictures',len(out),'nods at',low,'size',w,h,'bytes',sum(map(len,out)),'biggest step',np.abs(step).max().round(1))
b=struct.pack('<4sIIII',b'WALK',len(out),w,h,len(low))+struct.pack('<%dI'%len(low),*low)
for s,o in zip(step,out): b+=struct.pack('<ffI',s[0]/H,s[1]/H,len(o))
b+=b''.join(out); open('walk.bin','wb').write(b); np.save('pos.npy',pos)
s=[cv2.imdecode(np.frombuffer(out[i],np.uint8),0) for i in(0,40,73,80,87,len(out)-1)]; cv2.imwrite('p.jpg',np.hstack(s)[:, ::2][::2])
