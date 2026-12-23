"""Follows his nose through the clip; every time it's lowest is a nod."""
import cv2,numpy as np,sys,json
from scipy.signal import find_peaks,savgol_filter
v=cv2.VideoCapture(sys.argv[1]); fps=v.get(5); F=[]
while True:
    ok,f=v.read()
    if not ok: break
    F.append(f)
H,W=F[0].shape[:2]; print(len(F),'frames',fps,W,H)
g=[cv2.cvtColor(f,cv2.COLOR_BGR2GRAY).astype(np.float32)/255 for f in F]
# start from the nose of the first picture and follow the patch around it
m=(cv2.GaussianBlur(g[0],(0,0),3)<.085).astype(np.uint8); n,l,s,_=cv2.connectedComponentsWithStats(m); big=1+np.argmax(s[1:,4]); m=(l==big)
rows=np.arange(int(H*.25),int(H*.68)); lx=np.array([np.argmax(m[r]) if m[r].any() else W for r in rows]); k=lx.argmin(); nose=(int(lx[k]),int(rows[k])); print('nose',nose)
P=np.array([[nose]],np.float32); pts=[(nose[0]+dx,nose[1]+dy) for dx in(6,24,44) for dy in(-60,-30,-8,8,60,90)]; p=np.array(pts,np.float32).reshape(-1,1,2); a0=(np.clip(g[0]*3,0,1)*255).astype(np.uint8); T=[]
flow=cv2.DISOpticalFlow_create(cv2.DISOPTICAL_FLOW_PRESET_MEDIUM)
for i in range(len(F)):
    # straight from the first picture each time, so nothing drifts
    b=(np.clip(g[i]*3,0,1)*255).astype(np.uint8); x0,x1,y0,y1=nose[0]-60,nose[0]+150,nose[1]-150,nose[1]+190; t=a0[y0:y1,x0:x1]; q=120; R=b[max(0,y0-q):y1+q,max(0,x0-q):x1+q]; r=cv2.matchTemplate(R,t,cv2.TM_CCOEFF_NORMED); _,c,_,at=cv2.minMaxLoc(r); T.append((at[0]+max(0,x0-q)-x0,at[1]+max(0,y0-q)-y0,c))
T=np.array(T); y=savgol_filter(T[:,1],9,2); pk,_=find_peaks(y,prominence=max(3,np.ptp(y)*.18),distance=fps*.3)
print('moves x %.0f y %.0f px, match %.2f..%.2f'%(np.ptp(T[:,0]),np.ptp(T[:,1]),T[:,2].min(),T[:,2].max())); print('nods at frames',pk.tolist(),'gaps',np.diff(pk).tolist(),'-> bpm',[round(60*fps/d) for d in np.diff(pk)])
json.dump(dict(fps=fps,n=len(F),nods=pk.tolist(),y=y.tolist()),open('/tmp/clip/nods.json','w'))
