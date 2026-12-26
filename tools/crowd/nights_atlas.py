"""The other nights' people onto their sheets, eight to a sheet: see mob() in viz.rs, and nights.wgsl for who is who."""
import numpy as np, cv2, os
O='/home/claude/src/lamp/crates/lamp-shelf/src/viz/crowd/'; miss=[]
SHEETS=dict(hoods='r0 r1 r2 r3 r4 r6 t4 t5',crew='t0 t1 t2 t3',gulf='g0 g1 g2 g4 g5 g6 g7 a7',ayyala='a0 a1 a2 a3 a5 a6',disco='d0 d1 d2 d4 d5 d6 d7',group='k0 k1 k2 k3',yard='h0 h1 h2 h3 h4',club='u0 u1 u2 u3 u4 u5 u6 u7',hall='c0 c1 c2 c3 c4 c5 c6 c7',lounge='l0 l1 l2 l3 l4 l5',feast='w0 w1 w2 w3')
import sys
if len(sys.argv)>1: SHEETS={k:SHEETS[k] for k in sys.argv[1:]}
for name,rows in SHEETS.items():
    A=np.zeros((352*8,256*8,4),np.float32)
    for r,k in enumerate(rows.split()):
        for f in range(8):
            i=None
            for q in(f'/tmp/hu/out/n_{k}_{f:02d}.png',f'/tmp/hu/q/n_{k}_{f:02d}.png',f'/tmp/hu/q/n_{k}_{f//4*4:02d}.png'):
                if os.path.exists(q): i=cv2.imread(q,cv2.IMREAD_UNCHANGED); break
            if i is None or '/q/' in q: miss.append(k)
            if i is None: continue
            i=i.astype(np.float32)/65535; i=i[...,[2,1,0,3]]; a=i[...,3:]; A[r*352:(r+1)*352,f*256:(f+1)*256]=np.concatenate([np.sqrt(np.clip(i[...,:3],0,1))*a,a],-1)
    B=(np.clip(A,0,1)*255+.5).astype(np.uint8); cv2.imwrite(O+name+'.jpg',B[...,[2,1,0]],[cv2.IMWRITE_JPEG_QUALITY,85,cv2.IMWRITE_JPEG_SAMPLING_FACTOR,cv2.IMWRITE_JPEG_SAMPLING_FACTOR_444]); cv2.imwrite(O+name+'-a.jpg',B[...,3],[cv2.IMWRITE_JPEG_QUALITY,87])
print('still to come:',' '.join(sorted(set(miss))))
