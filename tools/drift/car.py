"""The car: a body carved out of its four outlines, each side wearing the picture it was measured from."""
import numpy as np,cv2,struct,sys
from skimage import measure
from scipy import ndimage as nd
L,W,PX=4.55,1.70,260.; HALF=W/2
R=.022
xs=np.arange(-.12,L+.12,R); ys=np.arange(0,1.02,R); zs=np.arange(.10,1.56,R)
def dist(poly,A,B):
    """signed distance to an outline on a grid (inside is negative)"""
    k=400; a0,b0=A[0]-.1,B[0]-.1; w,h=int((A[-1]-a0+.1)*k),int((B[-1]-b0+.1)*k); m=np.zeros((h,w),np.uint8); cv2.fillPoly(m,[np.round((np.array(poly)-[a0,b0])*k).astype(np.int32)],1)
    d=(cv2.distanceTransform(1-m,cv2.DIST_L2,5)-cv2.distanceTransform(m,cv2.DIST_L2,5))/k; return cv2.GaussianBlur(d,(0,0),4),a0,b0,k
def look(D,a,b):
    d,a0,b0,k=D; return nd.map_coordinates(d,[((b-b0)*k).ravel(),((a-a0)*k).ravel()],order=1,mode='nearest').reshape(a.shape)
side=[(91,517),(91,474),(94,457),(103,444),(112,430),(126,414),(150,402),(200,390),(250,381),(300,373),(350,366),(400,360),(424,357),(450,344),(500,314),(550,283),(580,262),(602,251),(650,243),(700,239),(760,237),(820,238),(880,243),(925,249),(955,256),(1000,281),(1050,310),(1098,336),(1120,340),(1180,343),(1225,349),(1242,357),(1251,378),(1253,440),(1266,446),(1273,456),(1273,497),(1264,520),(1250,531),(1200,545),(1110,556),(900,560),(420,562),(230,560),(120,548),(100,532)]
S=dist([((x-90)/PX,(617-y)/PX) for x,y in side],xs,zs)
plan=[(140,0),(141,45),(147,95),(154,122),(175,150),(200,161),(250,172),(300,178),(400,181),(1000,181),(1050,177),(1100,172),(1150,165),(1188,153),(1203,137),(1212,112),(1221,60),(1228,0)]
P=[((x-140)/1088*L,h/181*HALF) for x,h in plan]; T=dist(P+[(x,-h) for x,h in P[::-1]],xs,np.array([-1.0,1.02]))
fr=[(178,0),(180,90),(186,160),(197,186),(250,215),(300,246),(330,262),(350,274),(375,287),(400,297),(430,305),(470,309),(520,305),(560,295),(585,285),(600,280)]
Q=[(w/309*HALF,(647-y)/321) for y,w in fr]; F=dist(Q+[(-a,b) for a,b in Q[::-1]],np.array([-1.02,1.02]),zs)
X,Y,Z=np.meshgrid(xs,ys,zs,indexing='ij')
def smax(a,b,k): h=np.clip(.5+.5*(a-b)/k,0,1); return b+(a-b)*h+k*h*(1-h)
# glass and bonnet curve back towards the sides, roof and bonnet are a little domed
t=np.clip((1.40-Z)/.45,0,1); up=np.clip((Z-.78)/.12,0,1); bend=np.where(X<2.2,-(.05+.21*t),(.04+.09*t))*(Y/.73)**2*up; dome=.030*(Y/.7)**2*np.clip((Z-.6)/.2,0,1)
f=smax(look(S,X+bend,Z+dome),look(F,Y,Z),.075); f=smax(f,look(T,X,Y),.06)
WH=[(.858,.327),(3.562,.327)]
for cx,cz in WH: f=np.maximum(f,-np.maximum(np.hypot(X-cx,(Z-cz)*1.02)-.372,.52-Y))
g=np.concatenate([f[:,:0:-1],f],1); yy=np.concatenate([-ys[:0:-1],ys])
v,tri,n,_=measure.marching_cubes(g,0,spacing=(R,R,R)); v+=[xs[0],yy[0],zs[0]]
G=np.stack(np.gradient(nd.gaussian_filter(g,.9),R),-1); ix=((v-[xs[0],yy[0],zs[0]])/R).T; n=np.stack([nd.map_coordinates(G[...,k],ix,order=1) for k in range(3)],1); n/=np.linalg.norm(n,axis=1,keepdims=True)+1e-9
# how much light gets there: wheel arches and the floor are dark
ao=np.ones(len(v))
for cx,cz in WH: d=np.hypot(v[:,0]-cx,v[:,2]-cz); ao=np.minimum(ao,np.where((d<.392)&(np.abs(v[:,1])<.80),np.clip((np.abs(v[:,1])-.70)/.10,0,1)*np.clip((d-.36)/.03,0,1),1))
ao*=np.clip((v[:,2]-.20)/.06,0,1)
print('points',len(v),'faces',len(tri),'size',v.min(0).round(2),v.max(0).round(2))
np.savez('out/body.npz',v=v.astype(np.float32),n=n.astype(np.float32),ao=ao.astype(np.float32),t=tri.astype(np.int32))
# ---- parts that aren't body: mirrors, and one wheel (a lathe: tread, shoulders, the face)
def ball(c,r,n=14):
    a=np.linspace(0,np.pi,n); b=np.linspace(0,2*np.pi,2*n); A,B=np.meshgrid(a,b,indexing='ij'); N=np.stack([np.sin(A)*np.cos(B),np.sin(A)*np.sin(B),np.cos(A)],-1); sg=np.sign(N)*np.abs(N)**.55; V=sg*r+c; q=[]
    for i in range(n-1):
        for j in range(2*n-1): k=i*2*n+j; q+=[(k,k+2*n,k+1),(k+1,k+2*n,k+2*n+1)]
    return V.reshape(-1,3),N.reshape(-1,3),np.array(q)
parts=[(v,n,ao,np.zeros(len(v)),tri)]
for s in(-1,1):
    V,N,q=ball(np.array([1.66,s*.955,1.035]),np.array([.055,.105,.070])); parts.append((V,N,np.full(len(V),.8),np.ones(len(V)),q))
    V,N,q=ball(np.array([1.72,s*.86,1.00]),np.array([.05,.06,.035])); parts.append((V,N,np.full(len(V),.5),np.ones(len(V)),q))
VV,NN,AO,KI,TT=[],[],[],[],[]; o=0
for a,b,c,k,q in parts: VV.append(a);NN.append(b);AO.append(c);KI.append(k);TT.append(q+o);o+=len(a)
V=np.concatenate(VV);N=np.concatenate(NN);A=np.concatenate(AO);K=np.concatenate(KI);I=np.concatenate(TT)
V=V-[ (WH[0][0]+WH[1][0])/2,0,0]; V[:,0]*=-1; N=N.copy(); N[:,0]*=-1; I=I[:,::-1]   # nose towards +x, middle between the axles
prof=[(.10,.052,0),(.20,.058,0),(.235,.060,0),(.245,.075,1),(.262,.092,1),(.292,.094,1),(.314,.082,1),(.325,.062,1),(.327,.030,1),(.327,-.030,1),(.325,-.062,1),(.312,-.085,1),(.28,-.09,1),(.10,-.05,1)]
m=40; WV,WN,WK,WI=[],[],[],[]
prof=[(.0,.052,0)]+prof
for i,(r,y,k) in enumerate(prof):
    p0=prof[max(i-1,0)]; p1=prof[min(i+1,len(prof)-1)]; d=np.array([p1[0]-p0[0],p1[1]-p0[1]]); nn=np.array([-d[1],d[0]]); nn=nn/np.linalg.norm(nn)
    for j in range(m): a=2*np.pi*j/m; WV.append((r*np.cos(a),y,r*np.sin(a))); WN.append((nn[0]*np.cos(a),nn[1],nn[0]*np.sin(a))); WK.append(2+k)
for i in range(len(prof)-1):
    for j in range(m): a=i*m+j; b=i*m+(j+1)%m; WI+=[(a,a+m,b),(b,a+m,b+m)]
WV,WN,WK,WI=map(np.array,(WV,WN,WK,WI))
def pack(v,n,ao,k,t):
    b=np.zeros(len(v),dtype=[('p','<i2',4),('n','i1',4)]); b['p'][:,:3]=np.round(v*8000); b['p'][:,3]=k; b['n'][:,:3]=np.round(n*127); b['n'][:,3]=np.round(np.clip(ao,0,1)*127); return b.tobytes(),t.astype('<u4').tobytes()
b0,i0=pack(V,N,A,K,I); b1,i1=pack(WV,WN,np.ones(len(WV)),WK,WI)
open('out/car.bin','wb').write(struct.pack('<4I',len(V),len(I)*3,len(WV),len(WI)*3)+b0+i0+b1+i1); print('file',len(b0+i0+b1+i1),'normals out?',np.mean(np.einsum('ij,ij->i',np.cross(V[I[:,1]]-V[I[:,0]],V[I[:,2]]-V[I[:,0]]),N[I[:,0]])>0),np.mean(np.einsum('ij,ij->i',np.cross(WV[WI[:,1]]-WV[WI[:,0]],WV[WI[:,2]]-WV[WI[:,0]]),WN[WI[:,0]])>0))
