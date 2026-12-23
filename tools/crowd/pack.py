"""The screen's pictures, pushed the way old web pictures look, with how near everything is beside them."""
import cv2,numpy as np
O='/home/claude/src/lamp/crates/lamp-shelf/src/viz/wall/'
for k in('pool','field','hall','stairs','house'):
    i=cv2.imread(f'/tmp/wc/{k}.png').astype(np.float32)/255; z=cv2.imread(f'/tmp/wc/{k}-z.png',cv2.IMREAD_UNCHANGED).astype(np.float32)[...,0]/65535
    g=i.mean(-1,keepdims=True); i=g+(i-g)*(1.75 if k in('stairs','field') else 1.45); i=np.clip(i,0,1)
    lo,hi=np.percentile(i,1),np.percentile(i,99.5); i=np.clip((i-lo)/(hi-lo),0,1); i=i*i*(3-2*i)*.55+i*.45
    i+=np.random.default_rng(3).normal(0,.018,i.shape[:2])[...,None]
    cv2.imwrite(O+k+'.jpg',(np.clip(i,0,1)*255).astype(np.uint8),[cv2.IMWRITE_JPEG_QUALITY,82])
    cv2.imwrite(O+k+'-near.jpg',(np.sqrt(np.clip(cv2.GaussianBlur(z,(0,0),1.2),0,1))*255).astype(np.uint8)[::2,::2],[cv2.IMWRITE_JPEG_QUALITY,85])
cv2.imwrite(O+'logo.png',cv2.imread('/tmp/wc/logo.png',0))
