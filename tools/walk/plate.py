"""The street without him and without its lights: four moments of the same fog, for lamp to put moving lights into."""
import cv2,numpy as np
v=cv2.VideoCapture('walk.mp4'); F=[]
while True:
    ok,f=v.read()
    if not ok: break
    F.append(f)
A=np.load('a.npy'); w,h=960,540; O='/home/claude/src/lamp/crates/lamp-shelf/src/viz/walk/'; S=[]
for n,i in enumerate((62,80,98,116)):
    f=np.mean([cv2.resize(F[k],(w,h),interpolation=cv2.INTER_AREA).astype(np.float32) for k in(i-2,i-1,i,i+1,i+2) if k<len(F)],0); hole=cv2.dilate((A[i]>40).astype(np.uint8),np.ones((25,25)))
    # discs: brighter than what's around them
    g=f.max(2); med=cv2.medianBlur(np.clip(g,0,255).astype(np.uint8),101).astype(np.float32); lamp=((g-med>9)&(np.arange(h)[:,None]>150)&(np.arange(h)[:,None]<330)).astype(np.uint8); lamp=cv2.dilate(lamp,np.ones((13,13))); lamp[190:262,:int(w*.45)]|=(g-med>3)[190:262,:int(w*.45)].astype(np.uint8); m=np.maximum(hole,lamp)
    # close the gaps from far to near, so the fog runs on behind him
    x=f.copy(); k=(1-m).astype(np.float32); acc=np.zeros_like(f); wt=np.zeros((h,w),np.float32)
    for s in(6,14,30,60,120):
        a=cv2.GaussianBlur(k,(0,0),s); b=cv2.GaussianBlur(f*k[...,None],(0,0),s); q=(a**1.5)*(120./s); acc+=b/np.maximum(a,1e-4)[...,None]*q[...,None]; wt+=q
    fill=cv2.GaussianBlur(acc/np.maximum(wt,1e-6)[...,None],(0,0),5); e=cv2.GaussianBlur(m.astype(np.float32),(0,0),5)[...,None]; e=np.clip(e*1.6,0,1); p=f*(1-e)+fill*e; p=cv2.GaussianBlur(p,(0,0),1.6)
    S.append(p); cv2.imwrite(O+f'fog{n}.jpg',np.clip(np.sqrt(np.clip(p/255,0,1)*1.0)*255+np.random.default_rng(n).normal(0,.6,p.shape),0,255).astype(np.uint8),[cv2.IMWRITE_JPEG_QUALITY,90])
cv2.imwrite('fog.jpg',np.clip(np.vstack([np.hstack(S[:2]),np.hstack(S[2:])])*1.0,0,255).astype(np.uint8))
