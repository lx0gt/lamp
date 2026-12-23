"""72 pictures into one file: colours (spilled a little past the edge) above, cut-out below."""
import cv2,numpy as np,struct,sys
D,OUT=sys.argv[1],sys.argv[2]; J=[]
for i in range(72):
    a=cv2.imread(f'{D}/{i:03}.png',-1); c=a[...,:3].astype(np.float32); al=a[...,3].astype(np.float32)/255; s=a.shape[0]
    w=(al>.9).astype(np.float32); f=c.copy()
    for r in(3,9,31): b=cv2.blur(c*w[...,None],(r,r)); k=cv2.blur(w,(r,r)); f=np.where((w>0)[...,None],f,np.where((k>.02)[...,None],b/np.maximum(k,1e-3)[...,None],f if r==3 else f)) if r==3 else np.where(((w>0)|(done>0))[...,None],f,np.where((k>.02)[...,None],b/np.maximum(k,1e-3)[...,None],0)); done=(cv2.blur(w,(r,r))>.02).astype(np.uint8)
    # a touch more life in the coat
    g=f.mean(2,keepdims=True); f=np.clip((g+(f-g)*1.18)*1.06,0,255); al=np.clip((al-.04)/.92,0,1)
    im=np.vstack([f,np.repeat(al[...,None]*255,3,2)]).astype(np.uint8); ok,b=cv2.imencode('.jpg',im,[cv2.IMWRITE_JPEG_QUALITY,82]); J.append(b.tobytes())
open(OUT,'wb').write(struct.pack('<I',s)+struct.pack('<72I',*map(len,J))+b''.join(J)); print(s,sum(map(len,J)))
