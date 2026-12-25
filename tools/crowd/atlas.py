"""Everyone's pictures onto two sheets, and where their phones are into the shader."""
import numpy as np, json, cv2, sys, re
O='/home/claude/src/lamp/crates/lamp-shelf/src/viz/crowd/'; import os; os.makedirs(O,exist_ok=True)
for name,k,n in(('jump','j',8),('calm','c',8),('odd','o',8)):
    A=np.zeros((352*8,256*8,4),np.float32)
    for r in range(n):
        for f in range(8):
            p=f'/tmp/hu/out/{k}{r}_{f:02d}.png'
            if not os.path.exists(p): print('missing',p); continue
            i=cv2.imread(p,cv2.IMREAD_UNCHANGED).astype(np.float32)/65535; i=i[...,[2,1,0,3]]
            a=i[...,3:]; c=np.clip(i[...,:3],0,1.)       # straight colour from the png
            # a pixel of strands is mostly noise: settle it a little where it is dark
            A[r*352:(r+1)*352,f*256:(f+1)*256]=np.concatenate([np.sqrt(c)*a,a],-1)
    if name=='calm' : pass
    B=(np.clip(A,0,1)*255+.5).astype(np.uint8)
    cv2.imwrite(O+name+'.jpg',B[...,[2,1,0]],[cv2.IMWRITE_JPEG_QUALITY,86,cv2.IMWRITE_JPEG_SAMPLING_FACTOR,cv2.IMWRITE_JPEG_SAMPLING_FACTOR_444]); cv2.imwrite(O+name+'-a.jpg',B[...,3],[cv2.IMWRITE_JPEG_QUALITY,88])
P={}
for t,f in(('PHONE_J7','j7'),('PHONE_C1','c1'),('PHONE_C2','c2'),('FLAME_C6','c6'),('FLAME_C7','c7'),('SMOKE_O0','o0'),('SMOKE_O1','o1')):
    try: m=np.array(json.load(open(f'/tmp/hu/out/{f}.json'))); print(t,m.round(3).tolist()); P[t]=m
    except Exception as e: print(t,e)
json.dump({k:v.tolist() for k,v in P.items()},open('/tmp/hu/phones.json','w'))

H=[]
for k,n in(('j',8),('c',8),('o',8)):
    for r in range(8):
        im=[]
        for f in range(8):
            p=f'/tmp/hu/out/{k}{r}_{f:02d}.png'
            im.append(cv2.imread(p,cv2.IMREAD_UNCHANGED)[...,3].astype(np.float32)/65535 if os.path.exists(p) else None)
        for f in range(8):
            A,B=im[f],im[(f+1)%8]; best=(1e9,0,0)
            if A is None or B is None: H+=[(0,0)]; continue
            # the shift that lays one outline best over the next (head and shoulders count, the cut waist doesn't)
            a_,b_=A[:300],B[:300]
            for dy in range(-46,47,2):
                for dx in range(-14,15,2):
                    M=np.float32([[1,0,dx],[0,1,dy]]); s=cv2.warpAffine(a_,M,(256,300),borderMode=cv2.BORDER_REPLICATE)
                    e=float(np.abs(s-b_)[40:260].sum())
                    if e<best[0]: best=(e,dx,dy)
            H.append((best[1]/256,best[2]/352))
H=(H+[(0,0)]*192)[:192]
print(k,[round(h[1]*352) for h in H])
open(O+'hops.rs','w').write('/// Made by tools/crowd/atlas.py: across and down, two pictures to a line of four.\nconst HOPS: [[f32; 4]; 64] = ['+', '.join('[%.4f, %.4f, %.4f, %.4f]'%(*H[i],*H[i+1]) for i in range(0,128,2))+'];\n/// The same for the third sheet.\nconst ODDS: [[f32; 4]; 32] = ['+', '.join('[%.4f, %.4f, %.4f, %.4f]'%(*H[i],*H[i+1]) for i in range(128,192,2))+'];\n')
