"""Him alone: dark shape against lit fog. The front comes from brightness, the back of the hood from where colour and light change."""
import cv2,numpy as np
v=cv2.VideoCapture('walk.mp4'); F=[]
while True:
    ok,f=v.read()
    if not ok: break
    F.append(f)
S=.5; H,W=1080,1920; prev=None; A=[]
for i,f in enumerate(F):
    s=cv2.resize(f,None,fx=S,fy=S,interpolation=cv2.INTER_AREA); lab=cv2.cvtColor(np.clip(s.astype(np.float32)*2.6,0,255).astype(np.uint8),cv2.COLOR_BGR2LAB); L=cv2.GaussianBlur(cv2.cvtColor(s,cv2.COLOR_BGR2GRAY).astype(np.float32),(0,0),1.5)
    h,w=L.shape; m=np.full((h,w),cv2.GC_PR_BGD,np.uint8)
    if prev is None:
        m[L<17]=cv2.GC_PR_FGD; m[:, :int(w*.33)]=cv2.GC_BGD; m[:int(h*.03)]=cv2.GC_BGD; m[:int(h*.75),int(w*.945):]=cv2.GC_BGD
        cv2.ellipse(m,(int(w*.68),int(h*.42)),(int(w*.17),int(h*.30)),0,0,360,int(cv2.GC_FGD),-1); m[int(h*.86):,int(w*.50):int(w*.80)]=cv2.GC_FGD
    else:
        d=cv2.distanceTransform(prev,cv2.DIST_L2,5)-cv2.distanceTransform(1-prev,cv2.DIST_L2,5); m[:]=np.where(d>16,cv2.GC_FGD,np.where(d<-16,cv2.GC_BGD,np.where(L<17,cv2.GC_PR_FGD,cv2.GC_PR_BGD)))
    cv2.grabCut(lab,m,None,np.zeros((1,65)),np.zeros((1,65)),4 if prev is None else 2,cv2.GC_INIT_WITH_MASK)
    b=((m==1)|(m==3)).astype(np.uint8); b=cv2.morphologyEx(b,cv2.MORPH_CLOSE,np.ones((7,7),np.uint8)); b=cv2.morphologyEx(b,cv2.MORPH_OPEN,np.ones((5,5),np.uint8)); n,l,st,_=cv2.connectedComponentsWithStats(b); b=(l==1+np.argmax(st[1:,4])).astype(np.uint8)
    inv=1-b; n,l,st,_=cv2.connectedComponentsWithStats(inv); 
    for k in range(1,n):
        x,y,ww,hh,a=st[k]
        if x>0 and y>0 and x+ww<w and y+hh<h: b[l==k]=1
    prev=b; A.append(b)
A=np.stack(A).astype(np.float32); T=np.stack([A[max(0,i-1):i+2].mean(0) for i in range(len(A))]); np.save('a.npy',(T*255).astype(np.uint8))
out=[]
for i in (0,20,42,59,78,96,110,120):
    e=cv2.resize(F[i],None,fx=S,fy=S); c,_=cv2.findContours((T[i]>.5).astype(np.uint8),cv2.RETR_EXTERNAL,cv2.CHAIN_APPROX_NONE); e=np.clip(e.astype(np.float32)*2,0,255).astype(np.uint8); cv2.drawContours(e,c,-1,(60,255,60),1); out.append(e)
cv2.imwrite('see.jpg',np.vstack([np.hstack(out[:4]),np.hstack(out[4:])]))
