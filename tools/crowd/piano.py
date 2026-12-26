"""A concert grand for the lounge, lid up, seen from the tables: `piano.py` -> piano.png. Red light from behind, green from
the left, blue from the right, as with the people."""
import bpy, numpy as np, sys, math
from skimage import measure
from mathutils import Vector
Q='-q' in sys.argv; R=.016 if Q else .009
for o in list(bpy.data.objects): bpy.data.objects.remove(o)
def smin(a,b,k): h=np.clip(.5+.5*(b-a)/k,0,1); return b+(a-b)*h-k*h*(1-h)
def smax(a,b,k): return -smin(-a,-b,k)
from scipy.interpolate import PchipInterpolator as P_
near=P_([-.1,.60,.85,1.10,1.40,1.70,1.90,2.02,2.2],[0.,0.,.06,.22,.52,.70,.86,1.12,1.5])
def plan(x,y,g=0.): return smax(smax((near(np.clip(x,-.1,2.2))-y)*.80,y-1.50,.03),smax(-x,x-2.04,.02),.05)+g
def mesh(n,f,lo,hi,r,m,sm=1):
    A=[np.arange(a,b+r,r,dtype=np.float32) for a,b in zip(lo,hi)]; X,Y,Z=np.meshgrid(*A,indexing='ij'); v,t,_,_=measure.marching_cubes(f(X,Y,Z).astype(np.float32),0,spacing=(r,r,r)); v+=[a[0] for a in A]; me=bpy.data.meshes.new(n); me.from_pydata(v.tolist(),[],t[:,::-1].tolist()); me.update(); o=bpy.data.objects.new(n,me); bpy.context.collection.objects.link(o); o.data.materials.append(m)
    for p in me.polygons: p.use_smooth=True
    if sm: q=o.modifiers.new('s','SMOOTH'); q.factor=.5; q.iterations=sm
    return o
def mat(n,c,r,met=0,coat=0):
    m=bpy.data.materials.new(n); m.use_nodes=True; p=m.node_tree.nodes['Principled BSDF']; p.inputs['Base Color'].default_value=(c,c,c,1); p.inputs['Roughness'].default_value=r; p.inputs['Metallic'].default_value=met; p.inputs['Coat Weight'].default_value=coat; p.inputs['Coat Roughness'].default_value=.03; return m
lac=mat('lac',.006,.12,0,1); gold=mat('gold',.62,.26,1); ivory=mat('ivory',.80,.25,0,.6); ebony=mat('ebony',.01,.2,0,1); steel=mat('steel',.7,.18,1)
def rim(x,y,z): d=smax(plan(x,y),np.abs(z-.86)-.155,.012); d=smax(d,-np.maximum(plan(x,y,.035),.80-z),.006); return smax(d,-np.maximum(np.maximum(x-.42,.735-z),np.abs(y-.75)-.66),.008)   # hollow, and open where the keys are
mesh('rim',rim,(-.05,-.05,.66),(2.10,1.56,1.05),R,lac)
mesh('plate',lambda x,y,z:np.maximum(np.maximum(plan(x,y,.045),np.abs(z-.915)-.012),.50-x)-.0,(.45,-.05,.88),(2.10,1.56,.95),R,gold)
mesh('ribs',lambda x,y,z:np.maximum(np.maximum(plan(x,y,.05),np.abs(((y-.75*(x-.5)/1.5)%.24)-.12)-.018),np.maximum(np.abs(z-.94)-.018,.50-x)),(.45,-.05,.90),(2.10,1.56,.98),R*.8,gold)
mesh('strings',lambda x,y,z:np.maximum(np.maximum(plan(x,y,.06),np.abs(((y-.35*(x-.5)/1.5)%.030)-.015)-.0028),np.maximum(np.abs(z-.962)-.003,.52-x)),(.50,-.05,.955),(2.10,1.56,.970),.0045 if not Q else .008,steel,0)
mesh('keys',lambda x,y,z:np.maximum(np.maximum(np.abs(x-.165)-.125,np.abs(y-.75)-.615),np.maximum(np.abs(z-.755)-.012,.0012-np.abs((y%.0236)-.0118))),(.02,.11,.735),(.31,1.39,.775),.0036 if not Q else .008,ivory,0)
mesh('black',lambda x,y,z:np.maximum(np.maximum(np.abs(x-.215)-.075,np.abs(((y+.0118)%.0236)-.0118)-.0055),np.maximum(np.abs(z-.775)-.010,np.where(((np.floor((y+.0118)/.0236)%7)==2)|((np.floor((y+.0118)/.0236)%7)==6),.1,-1))),(.12,.13,.760),(.31,1.37,.790),.0036 if not Q else .008,ebony,0)
A=math.radians(37)
def lid(x,y,z):    # turned back about its hinge at the far side
    dy,dz=y-1.50,z-1.03; u=dy*math.cos(A)-dz*math.sin(A)*(1)*-1*-1; v=dy*math.sin(A)*1+dz*math.cos(A); yy=1.50+(dy*math.cos(A)-dz*math.sin(A)); zz=dy*math.sin(A)+dz*math.cos(A); return smax(plan(x-.0,yy,-.012)+np.where(x<.45,9,0),np.abs(zz)-.011,.006)
mesh('lid',lid,(.44,.0,.98),(2.12,1.60,2.10),R*.85,lac)
mesh('flap',lambda x,y,z:np.maximum(np.maximum(np.abs(y-.75)-.76,np.abs(x-.47-(z-1.06)*-.12)-.010),np.abs(z-1.10)-.085),(.40,-.05,1.0),(.52,1.55,1.20),R*.7,lac)
def cone(x,y,z,a,b,ra,rb): p=np.stack([x,y,z],-1); a,b=np.array(a),np.array(b); d=b-a; t=np.clip(((p-a)@d)/(d@d),0,1); return np.linalg.norm(p-a-t[...,None]*d,axis=-1)-(ra+(rb-ra)*t)
mesh('prop',lambda x,y,z:cone(x,y,z,[1.02,.22,1.0],[1.02,.50,1.80],.009,.009),(.98,.18,.98),(1.06,.56,1.84),R*.6,lac,0)
def legs(x,y,z):
    d=np.full_like(x,9.)
    for lx,ly in((.22,.12),(.22,1.38),(1.72,1.16)): r=.036+.030*np.clip((z-.28)/.42,0,1)+.012*np.exp(-((z-.40)/.03)**2); d=np.minimum(d,np.maximum(np.hypot(x-lx,y-ly)-r,np.maximum(z-.72,.07-z))); d=np.minimum(d,np.sqrt((x-lx)**2+(y-ly)**2+(z-.045)**2)-.045)
    d=np.minimum(d,np.maximum(np.maximum(np.abs(x-.42)-.035,np.abs(y-.75)-.16),np.abs(z-.13)-.035)); return np.minimum(d,np.minimum(cone(x,y,z,[.42,.64,.12],[.50,.64,.72],.012,.012),cone(x,y,z,[.42,.86,.12],[.50,.86,.72],.012,.012)))
mesh('legs',legs,(.10,.02,-.01),(1.85,1.48,.74),R,lac)
sc=bpy.context.scene; sc.render.engine='CYCLES'; sc.cycles.samples=24 if Q else 260; sc.cycles.use_denoising=True; sc.cycles.max_bounces=7; sc.render.film_transparent=True; sc.view_settings.view_transform='Raw'; sc.render.image_settings.file_format='PNG'; sc.render.image_settings.color_mode='RGBA'; sc.render.image_settings.color_depth='16'; sc.render.resolution_x,sc.render.resolution_y=(512,352) if Q else (1024,704)
sc.world=bpy.data.worlds.new('w'); sc.world.use_nodes=True; sc.world.node_tree.nodes['Background'].inputs[0].default_value=(.010,.010,.010,1)
def area(loc,to,size,col,e):
    l=bpy.data.lights.new('a','AREA'); l.shape='RECTANGLE'; l.size,l.size_y=size; l.energy=e; l.color=col; o=bpy.data.objects.new('a',l); o.location=loc; o.rotation_euler=(Vector(to)-Vector(loc)).to_track_quat('-Z','Y').to_euler(); bpy.context.collection.objects.link(o)
M=(1.,.7,1.); area((1.0,4.6,2.9),M,(4.,.8),(1,0,0),330); area((.2,.9,3.6),M,(.8,.8),(1,0,0),70); area((-3.6,-2.6,2.9),M,(1.2,2.6),(0,1,0),260); area((5.0,-2.8,2.7),M,(1.2,2.6),(0,0,1),260)
fl=bpy.data.meshes.new('f'); fl.from_pydata([(-20,-20,0),(20,-20,0),(20,20,0),(-20,20,0)],[],[(0,1,2,3)]); fo=bpy.data.objects.new('f',fl); bpy.context.collection.objects.link(fo); fo.data.materials.append(mat('floor',.06,.35)); fo.visible_camera=False
cam=bpy.data.cameras.new('c'); co=bpy.data.objects.new('c',cam); bpy.context.collection.objects.link(co); sc.camera=co; D=6.; W=1024/330; co.location=(1.05-.5,-D,1.30); cam.sensor_width=36; cam.lens=36*D/W; cam.clip_end=60; co.rotation_euler=(math.pi/2,0,math.radians(-4.7)); cam.shift_y=(704/330/2-1.30-.10)/W
sc.render.filepath='/tmp/hu/'+('q_' if Q else '')+'piano.png'; bpy.ops.render.render(write_still=True)
