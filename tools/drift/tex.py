"""The pictures the car wears, each cropped to the same rectangle of the car: side, front, rear, top. 1024 x 512."""
import cv2,numpy as np
def crop(n,ax,bx,ay,by,out,size=(1024,512)):
    # u -> x = ax + bx*u, v -> y = ay + by*v in the half-size picture
    a=cv2.imread(n+'.png'); u,v=np.meshgrid((np.arange(size[0])+.5)/size[0],(np.arange(size[1])+.5)/size[1]); x=(ax+bx*u)*2; y=(ay+by*v)*2
    s=cv2.GaussianBlur(a,(0,0),max(abs(bx)*2/size[0],abs(by)*2/size[1])*.35+.01); t=cv2.remap(s,x.astype(np.float32),y.astype(np.float32),cv2.INTER_AREA,borderMode=cv2.BORDER_REPLICATE); cv2.imwrite(out,t); return t
L,H,W=4.8,1.6,2.0
# car space covered: x -.125..4.675, z 0..1.6, y -1..1 (top is stored with y downwards)
o=[crop('side',90-.125*260,L*260,617-H*260,H*260,'out/t0.png'),
   crop('front',668-1.0*309/.85,W*309/.85,647-H*321,H*321,'out/t1.png'),
   crop('rear',675-1.0*309/.85,W*309/.85,650-H*330,H*330,'out/t2.png'),
   crop('top',140-.125*1088/4.55,L*1088/4.55,387-1.0*181/.85,W*181/.85,'out/t3.png')]
cv2.imwrite('out/t.jpg',np.vstack([np.hstack(o[:2]),np.hstack(o[2:])]))
