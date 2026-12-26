"""a.png and b.png from muscle.py onto one sheet, the way the crowd's are."""
import numpy as np,cv2
O='/home/claude/src/lamp/crates/lamp-shelf/src/viz/crowd/ride'; A=np.zeros((352*8,256*8,4),np.float32)
for k,n in enumerate('ab'):
    i=cv2.imread(f'/tmp/hu/{n}.png',cv2.IMREAD_UNCHANGED).astype(np.float32)/65535; i=i[...,[2,1,0,3]]; a=i[...,3:]
    A[k*704:(k+1)*704,:1536]=np.concatenate([np.sqrt(np.clip(i[...,:3],0,1))*a,a],-1)
B=(np.clip(A,0,1)*255+.5).astype(np.uint8); cv2.imwrite(O+'.jpg',B[...,[2,1,0]],[cv2.IMWRITE_JPEG_QUALITY,90,cv2.IMWRITE_JPEG_SAMPLING_FACTOR,cv2.IMWRITE_JPEG_SAMPLING_FACTOR_444]); cv2.imwrite(O+'-a.jpg',B[...,3],[cv2.IMWRITE_JPEG_QUALITY,88])
