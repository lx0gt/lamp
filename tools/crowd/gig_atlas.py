"""The rock show's people onto their three sheets: heads going, the pit, the band."""
import numpy as np, cv2, os
O='/home/claude/src/lamp/crates/lamp-shelf/src/viz/crowd/'; miss=0
for name,k in(('bang','b'),('pit','p'),('band','s')):
    A=np.zeros((352*8,256*8,4),np.float32)
    for r in range(8):
        for f in range(8):
            i=None
            for q in(f'/tmp/hu/out/g_{k}{r}_{f:02d}.png',f'/tmp/hu/q/{k}{r}_{f:02d}.png',f'/tmp/hu/q/{k}{r}_{f//4*4:02d}.png'):
                if os.path.exists(q): i=cv2.imread(q,cv2.IMREAD_UNCHANGED); break
                miss+=1
            if i is None: continue
            i=i.astype(np.float32)/65535; i=i[...,[2,1,0,3]]; a=i[...,3:]; A[r*352:(r+1)*352,f*256:(f+1)*256]=np.concatenate([np.sqrt(np.clip(i[...,:3],0,1))*a,a],-1)
    B=(np.clip(A,0,1)*255+.5).astype(np.uint8); cv2.imwrite(O+name+'.jpg',B[...,[2,1,0]],[cv2.IMWRITE_JPEG_QUALITY,86,cv2.IMWRITE_JPEG_SAMPLING_FACTOR,cv2.IMWRITE_JPEG_SAMPLING_FACTOR_444]); cv2.imwrite(O+name+'-a.jpg',B[...,3],[cv2.IMWRITE_JPEG_QUALITY,88])
print('not there',miss)
