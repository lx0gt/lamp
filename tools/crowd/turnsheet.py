"""The car's forty sides and the piano onto their sheets (see meet.wgsl and lounge.wgsl)."""
import numpy as np, cv2, sys
O='/home/claude/src/lamp/crates/lamp-shelf/src/viz/crowd/'
def pack(i): i=i.astype(np.float32)/(65535 if i.dtype==np.uint16 else 255); a=i[...,3:]; return np.concatenate([np.sqrt(np.clip(i[...,:3],0,1))*a,a],-1)   # stays BGRA
def save(A,n): B=(np.clip(A,0,1)*255+.5).astype(np.uint8); cv2.imwrite(O+n+'.jpg',B[...,:3],[cv2.IMWRITE_JPEG_QUALITY,86,cv2.IMWRITE_JPEG_SAMPLING_FACTOR,cv2.IMWRITE_JPEG_SAMPLING_FACTOR_444]); cv2.imwrite(O+n+'-a.jpg',B[...,3],[cv2.IMWRITE_JPEG_QUALITY,88])
if 'car' in sys.argv:
    for k,n in (('a','donut'),('b','donut2')):
        A=np.zeros((2816,2048,4),np.float32)
        for f in range(40):
            i=cv2.imread(f'turn/{k}{f:02d}.png',cv2.IMREAD_UNCHANGED); r,c=divmod(f,4); A[r*256:(r+1)*256,c*512:(c+1)*512]=pack(i)
        save(A,n)
if 'piano' in sys.argv:
    A=cv2.imread(O+'lounge.jpg').astype(np.float32)/255; a=cv2.imread(O+'lounge-a.jpg',0).astype(np.float32)/255; A=np.concatenate([A,a[...,None]],-1); i=cv2.imread('piano.png',cv2.IMREAD_UNCHANGED); print(i.shape,i.dtype); A[2112:2816,0:1024]=pack(i); save(A,'lounge')
