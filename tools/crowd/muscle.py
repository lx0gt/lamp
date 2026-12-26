"""The car in the rap night: a long-nosed fastback of nobody's make, sculpted out of formulas and path-traced from where the
crowd stands. `muscle.py -q` for a rough one. Red light comes from the bulbs over it, green from the left, blue from the
right. a.png: everything but the colour of the paint; b.png: how the paint catches the same light."""
import bpy, numpy as np, cv2, sys, math
from skimage import measure
from scipy import ndimage as nd
from mathutils import Vector
Q='-q' in sys.argv; R=.018 if Q else .0095
L=4.78; WF,WB,WR=3.86,1.06,.345
def ip(x,pts): a=np.array(pts,float); return np.interp(x,a[:,0],a[:,1])
def sm(x,pts):
    """through these points, without corners"""
    from scipy.interpolate import PchipInterpolator as P; a=np.array(pts,float); return P(a[:,0],a[:,1],extrapolate=False)(np.clip(x,a[0,0],a[-1,0]))
def smin(a,b,k): h=np.clip(.5+.5*(b-a)/k,0,1); return b+(a-b)*h-k*h*(1-h)
def smax(a,b,k): return -smin(-a,-b,k)
TOP=[(-.05,.90),(.06,.955),(.16,.985),(.34,.985),(.60,.975),(1.0,.965),(1.6,.945),(2.2,.945),(2.8,.965),(3.0,.985),(3.4,.985),(3.9,.965),(4.4,.925),(4.62,.895),(4.74,.855),(4.80,.80)]
WID=[(-.05,.78),(.04,.86),(.20,.905),(.6,.935),(1.06,.955),(1.5,.940),(2.1,.905),(2.8,.905),(3.4,.925),(3.86,.94),(4.3,.925),(4.58,.89),(4.72,.83),(4.79,.74)]
ROOF=[(.30,.93),(.62,1.03),(1.0,1.145),(1.4,1.245),(1.75,1.305),(2.05,1.325),(2.30,1.315),(2.45,1.285),(2.62,1.20),(2.80,1.085),(2.97,.965),(3.1,.90)]
def body(x,y,z):
    ay=np.abs(y); w=sm(x,WID)
    # sides: a crease at the shoulder, rounded under it, tucked in at the sill, and hips over the rear wheel
    side=w-.050*np.clip((z-.74)/.24,0,1)**1.6-.075*np.clip((.52-z)/.32,0,1)**1.5-.012*np.clip((.74-z)/.2,0,1)+.014*np.exp(-((z-.745)/.028)**2)
    top=sm(x,TOP)-.030*(ay/.9)**2.2+.020*np.exp(-((ay-.70)/.10)**2)*np.clip((x-3.0)/.3,0,1)
    # a bulge down the bonnet
    top=top+.026*np.clip(1-((ay)/.34)**4,0,1)*np.clip((x-3.12)/.25,0,1)*np.clip((4.60-x)/.35,0,1)
    d=smax(ay-side,z-top,.045); bot=ip(x,[(-.1,.42),(.25,.33),(.7,.24),(1.4,.215),(3.4,.215),(4.2,.24),(4.6,.27),(4.85,.31)]); d=smax(d,bot-z,.03)
    # front and back ends: the nose leans out over the grille, the tail is cut off a little hollow
    nose=x-(4.765-.055*np.clip((.86-z)/.5,0,1)-.13*(ay/.9)**3); d=smax(d,nose,.03); tail=(.03+.05*np.clip((z-.55)/.35,0,1)+.05*(ay/.9)**3)-x; d=smax(d,tail,.03)
    r=sm(np.clip(x,.3,3.1),ROOF)-.045*(ay/.62)**2.4; cw=.80-.235*np.clip((z-.95)/.38,0,1)-.05*np.clip((1.4-x)/1.0,0,1)-.03*np.clip((x-2.3)/.6,0,1)
    c=smax(z-r,ay-cw,.055); c=smax(c,.80-z,.02); c=np.where((x>.28)&(x<3.12),c,.3); d=smin(d,c,.022)
    return d
def carve(x,y,z,d):
    ay=np.abs(y)
    for cx,rr in((WF,.405),(WB,.415)): q=np.hypot(x-cx,(z-WR)*1.03)-rr; d=smax(d,-np.maximum(q,.60-ay),.012);
    # the mouth the grille and the lamps sit in
    g=np.maximum(np.maximum(np.abs(z-.655)-.105,ay-.795),4.60-x); d=smax(d,-(g-.012),.012)
    # under the bumper, an air intake; a scoop on the bonnet, open to the front
    g=np.maximum(np.maximum(np.abs(z-.345)-.040,ay-.52),4.60-x); d=smax(d,-(g-.008),.010)
    sc=np.maximum(np.maximum(ay-.235,np.abs(x-3.78)-.30),z-(1.000+.045*np.clip((x-3.48)/.45,0,1)-.015*(ay/.235)**4)); sc=np.maximum(sc,.90-z); d=smin(d,sc,.012); g=np.maximum(np.maximum(ay-.200,np.abs(z-1.018)-.013),4.00-x); d=smax(d,-(g-.004),.006)
    # behind the doors: two slats to cool the brakes that never were
    for k in(0,1): g=np.maximum(np.maximum(np.abs(x-1.62-.075*k-.25*(z-.72))-.018,np.abs(z-.70)-.085),.86-ay); d=smax(d,-g,.008)
    return d
def grid(lo,hi,r): return [np.arange(a,b+r,r,dtype=np.float32) for a,b in zip(lo,hi)]
def mesh(name,f,lo,hi,r,mirror=False,smooth=1):
    A=grid(lo,hi,r); X,Y,Z=np.meshgrid(*A,indexing='ij'); F=f(X,Y,Z).astype(np.float32); org=np.array([A[0][0],A[1][0],A[2][0]])
    if mirror: F=np.concatenate([F[:,:0:-1],F],1); org[1]=-A[1][-1]
    v,t,_,_=measure.marching_cubes(F,0,spacing=(r,r,r)); v+=org; me=bpy.data.meshes.new(name); me.from_pydata(v.tolist(),[],t[:,::-1].tolist()); me.update(); o=bpy.data.objects.new(name,me); bpy.context.collection.objects.link(o)
    for p in me.polygons: p.use_smooth=True
    if smooth: m=o.modifiers.new('s','SMOOTH'); m.factor=.5; m.iterations=smooth
    return o
for o in list(bpy.data.objects): bpy.data.objects.remove(o)
# ---- what's where on it, drawn from the side, from above, from the front: red gaps, green glass, blue stripes
K=420
def canvas(w,h): return np.zeros((int(h*K),int(w*K),3),np.uint8)
def pt(a,b,H): return (int(round(a*K*16)),int(round((H-b)*K*16)))
def poly(im,P,c,H): cv2.fillPoly(im,[np.array([pt(a,b,H) for a,b in P],np.int32)],c,cv2.LINE_AA,4)
def line(im,P,c,H,w=.0075,closed=False): cv2.polylines(im,[np.array([pt(a,b,H) for a,b in P],np.int32)],closed,c,max(1,int(round(w*K))),cv2.LINE_AA,4)
def curve(P,n=40):
    from scipy.interpolate import splprep,splev; a=np.array(P,float).T; t,_=splprep(a,s=0,k=min(3,len(P)-1)); return np.array(splev(np.linspace(0,1,n),t)).T
S=canvas(5,1.5); g=(0,255,0); r_=(0,0,255); b_=(255,0,0)      # (cv2: BGR)
roofline=[(x,float(sm(np.array([x]),ROOF)[0])-.062) for x in np.linspace(1.62,2.52,14)]
poly(S,[(1.70,.985)]+roofline+[(2.80,.985)],g,1.5); poly(S,[(1.28,1.00),(1.60,1.185),(1.655,1.19),(1.655,.985),(1.36,.985)],g,1.5)
line(S,[(1.80,.96),(1.78,.60),(1.84,.36),(1.90,.29),(2.88,.29),(2.95,.36),(2.965,.70),(2.94,.965)],r_,1.5); line(S,[(3.02,.975),(3.05,.83),(4.60,.79)],r_,1.5,.005); line(S,[(.10,.62),(.66,.60)],r_,1.5,.005)
P=np.array(curve([(1.90,.745),(1.98,.752),(2.06,.745)])); line(S,P,(255,255,255),1.5,.020)
T=canvas(5,2.0); c0=1.0
def ty(P): return [(a,c0+b) for a,b in P]+[(a,c0-b) for a,b in P[::-1]]
poly(T,ty([(2.42,0),(2.42,.50),(2.50,.565),(2.86,.69),(2.93,.60),(2.97,0)]),g,2.0); poly(T,ty([(.72,0),(.72,.50),(.80,.55),(1.52,.50),(1.60,.42),(1.62,0)]),g,2.0)
for s in(-1,1):
    line(T,[(3.07,c0+s*.0),(3.07,c0+s*.62),(3.14,c0+s*.705),(4.56,c0+s*.66),(4.62,c0+s*.58),(4.62,c0)],r_,2.0); line(T,[(.13,c0+s*.70),(.62,c0+s*.66),(.64,c0)],r_,2.0)
    line(T,[(.60,c0+s*.52),(1.66,c0+s*.52)],(0,0,0),2.0,.02)
st=canvas(5,2.0)
for s in(-1,1): poly(st,[(-.1,c0+s*.085),(-.1,c0+s*.285),(5,c0+s*.285),(5,c0+s*.085)],b_,2.0)
T[:,:,0]=np.where(T[:,:,1]>8,0,st[:,:,0])
# chrome round every window
for P in(ty([(2.42,0),(2.42,.50),(2.50,.565),(2.86,.69),(2.93,.60),(2.97,0)]),ty([(.72,0),(.72,.50),(.80,.55),(1.52,.50),(1.60,.42),(1.62,0)])): line(T,P,(255,255,255),2.0,.020,True)
for P in([(1.70,.985)]+roofline+[(2.80,.985)],[(1.28,1.00),(1.60,1.185),(1.655,1.19),(1.655,.985),(1.36,.985)]): line(S,P,(255,255,255),1.5,.016,True)
line(S,[(.30,.262),(.62,.262)],(0,0,0),1.5,.002); line(S,[(1.50,.262),(3.42,.262)],(255,255,255),1.5,.022)
fr=canvas(2.0,1.2)
for s in(-1,1): poly(fr,[(1+s*.085,.56),(1+s*.285,.56),(1+s*.285,1.2),(1+s*.085,1.2)],b_,1.2)
def image(n,a): h,w,_=a.shape; f=np.ones((h,w,4),np.float32); f[...,:3]=a[::-1,:,::-1].astype(np.float32)/255; i=bpy.data.images.new(n,w,h,float_buffer=True); i.colorspace_settings.name='Non-Color'; i.pixels.foreach_set(f.ravel()); return i
IM=dict(side=(image('side',S),5,1.5),top=(image('top',T),5,2.0),front=(image('front',fr),2.0,1.2))
def mat(name,paint=None):
    m=bpy.data.materials.new(name); m.use_nodes=True; return m
def plain(name,col,rough,metal=0,**k):
    m=mat(name); p=m.node_tree.nodes['Principled BSDF']; p.inputs['Base Color'].default_value=(col,col,col,1); p.inputs['Roughness'].default_value=rough; p.inputs['Metallic'].default_value=metal
    for a,b in k.items(): p.inputs[a.replace('_',' ')].default_value=b
    return m
def coat(second):
    """paint, glass, gaps and stripes by the three drawings. second: only what the paint gives back by itself"""
    m=mat('paint'); N=m.node_tree.nodes; K_=m.node_tree.links; out=N['Material Output']; N.remove(N['Principled BSDF']); geo=N.new('ShaderNodeNewGeometry'); tc=N.new('ShaderNodeTexCoord'); sep=N.new('ShaderNodeSeparateXYZ'); K_.new(tc.outputs['Object'],sep.inputs[0]); nr=N.new('ShaderNodeSeparateXYZ'); K_.new(geo.outputs['True Normal'],nr.inputs[0])
    def math_(op,a,b=None,c=None):
        n=N.new('ShaderNodeMath'); n.operation=op
        for i,v in enumerate((a,b,c)):
            if v is None: continue
            if isinstance(v,(int,float)): n.inputs[i].default_value=v
            else: K_.new(v,n.inputs[i])
        return n.outputs[0]
    def tex(which,a,b):
        im,w,h=IM[which]; cx=N.new('ShaderNodeCombineXYZ'); K_.new(math_('DIVIDE',a,w),cx.inputs[0]); K_.new(math_('DIVIDE',b,h),cx.inputs[1]); t=N.new('ShaderNodeTexImage'); t.image=im; t.extension='EXTEND'; K_.new(cx.outputs[0],t.inputs[0]); s=N.new('ShaderNodeSeparateColor'); K_.new(t.outputs[0],s.inputs[0]); return [s.outputs[i] for i in range(3)]
    # the car is turned: its own normal, not the world's
    vt=N.new('ShaderNodeVectorTransform'); vt.vector_type='NORMAL'; vt.convert_from='WORLD'; vt.convert_to='OBJECT'; K_.new(geo.outputs['Normal'],vt.inputs[0]); K_.new(vt.outputs[0],nr.inputs[0])
    x,y,z=sep.outputs; sd=tex('side',x,z); tp=tex('top',x,math_('ADD',y,1.0)); ft=tex('front',math_('ADD',y,1.0),z)
    ny=math_('ABSOLUTE',nr.outputs[1]); is_side=math_('GREATER_THAN',ny,.62); is_front=math_('GREATER_THAN',math_('ABSOLUTE',nr.outputs[0]),.80); up=math_('SUBTRACT',1.0,math_('MAXIMUM',is_side,is_front))
    def pick(i): return math_('ADD',math_('ADD',math_('MULTIPLY',sd[i],is_side),math_('MULTIPLY',tp[i],up)),math_('MULTIPLY',ft[i],math_('MULTIPLY',is_front,math_('SUBTRACT',1.0,is_side))))
    gap,glass,stripe=pick(0),pick(1),pick(2); white=math_('MULTIPLY',gap,glass); gap=math_('MULTIPLY',gap,math_('SUBTRACT',1.0,white))
    body_=N.new('ShaderNodeBsdfPrincipled'); body_.inputs['Roughness'].default_value=.34; body_.inputs['Coat Weight'].default_value=1.0; body_.inputs['Coat Roughness'].default_value=.035; body_.inputs['Coat IOR'].default_value=1.6
    keep=math_('MULTIPLY',math_('SUBTRACT',1.0,gap),math_('SUBTRACT',1.0,stripe)); col=N.new('ShaderNodeCombineColor')
    if second:
        v=math_('MULTIPLY',keep,math_('SUBTRACT',1.0,glass)); d=N.new('ShaderNodeBsdfPrincipled'); d.inputs['Roughness'].default_value=.36; d.inputs['Metallic'].default_value=.55; d.inputs['Specular IOR Level'].default_value=.25; [K_.new(math_('MULTIPLY',v,.80),col.inputs[i]) for i in range(3)]; K_.new(col.outputs[0],d.inputs['Base Color']); K_.new(d.outputs[0],out.inputs[0]); return m
    v=math_('ADD',.004,math_('MULTIPLY',stripe,.62)); v=math_('MULTIPLY',v,math_('SUBTRACT',1.0,gap)); [K_.new(v,col.inputs[i]) for i in range(3)]; K_.new(col.outputs[0],body_.inputs['Base Color'])
    gl=N.new('ShaderNodeBsdfPrincipled'); gl.inputs['Base Color'].default_value=(.003,.003,.003,1); gl.inputs['Roughness'].default_value=.02; gl.inputs['Specular IOR Level'].default_value=.6
    ch=N.new('ShaderNodeBsdfPrincipled'); ch.inputs['Base Color'].default_value=(.8,.8,.8,1); ch.inputs['Metallic'].default_value=1; ch.inputs['Roughness'].default_value=.12
    a=N.new('ShaderNodeMixShader'); K_.new(math_('MULTIPLY',glass,math_('SUBTRACT',1.0,white)),a.inputs[0]); K_.new(body_.outputs[0],a.inputs[1]); K_.new(gl.outputs[0],a.inputs[2]); b=N.new('ShaderNodeMixShader'); K_.new(white,b.inputs[0]); K_.new(a.outputs[0],b.inputs[1]); K_.new(ch.outputs[0],b.inputs[2]); K_.new(b.outputs[0],out.inputs[0]); return m
shell=mesh('shell',lambda x,y,z:carve(x,y,z,body(x,y,z)),(-.06,0,.16),(4.86,1.0,1.38),R,True,2)
chrome=plain('chrome',.86,.07,1); dark=plain('dark',.004,.6); rubber=plain('rubber',.012,.62); steel=plain('steel',.42,.24,1); glassy=plain('lens',.55,.04,0,Transmission_Weight=.0,Coat_Weight=1.); amber=plain('amber',.30,.1,0,Coat_Weight=1.)
def box(x,y,z,c,h,r): q=[np.abs(a-b)-d+r for a,b,d in zip((x,y,z),c,h)]; return np.sqrt(sum(np.maximum(a,0)**2 for a in q))+np.minimum(np.maximum(np.maximum(q[0],q[1]),q[2]),0)-r
r2=R*.62; parts=[]
def add(n,f,lo,hi,m,mirror=True,r=r2,s=1): o=mesh(n,f,lo,hi,r,mirror,s); o.data.materials.append(m); parts.append(o); return o
nose=lambda y:4.765-.13*(np.abs(y)/.9)**3
# bumpers that go round the corner, thicker in the middle of their face
add('bump',lambda x,y,z: smax(np.abs(z-.475)-.046,np.maximum(np.abs(x-(nose(y)+.035-.020*((z-.475)/.046)**2)-0)-.026,np.abs(y)-.90),.014),(4.40,0,.40),(4.86,.93,.55),chrome)
add('bumpb',lambda x,y,z: smax(np.abs(z-.50)-.050,np.maximum(np.abs(x-(.035+.05*(np.abs(y)/.9)**3-.02+.02*((z-.5)/.05)**2))-.028,np.abs(y)-.88),.014),(-.06,0,.42),(.16,.92,.58),chrome)
# the back of the mouth, its bars, the frame round it
add('mouth',lambda x,y,z: box(x,y,z,(4.60,0,.655),(.012,.80,.11),.004),(4.56,0,.53),(4.64,.83,.78),dark,s=0)
add('bars',lambda x,y,z: np.maximum(np.minimum(np.abs((z-.655+.0135)%.027-.0135)-.0035,np.abs((np.abs(y)+.045)%.09-.045)-.004),np.maximum(np.maximum(np.abs(x-4.632)-.010,np.abs(z-.655)-.100),np.abs(y)-.40)),(4.61,0,.545),(4.655,.42,.765),steel,r=min(r2,.0042),s=0)
add('frame',lambda x,y,z: np.maximum(np.maximum(np.abs(np.maximum(np.abs(z-.655)-.105,np.abs(y)-.795))-.009,np.abs(x-nose(y)+.028)-.022),4.5-x),(4.52,0,.53),(4.80,.83,.79),chrome,s=0)
for k,yy in enumerate((.51,.695)):
    cx=float(nose(np.array(yy)))-.075
    add(f'bez{k}',lambda x,y,z,yy=yy,cx=cx: smax(np.abs(np.hypot(y-yy,z-.655)-.086)-.009,np.abs(x-cx)-.040,.006),(cx-.06,yy-.11,.54),(cx+.06,yy+.11,.77),chrome,False); add(f'len{k}',lambda x,y,z,yy=yy,cx=cx: np.maximum(np.sqrt(((x-cx+.09)/1.0)**2+(y-yy)**2+(z-.655)**2)-.118,cx-.03-x),(cx-.05,yy-.10,.55),(cx+.05,yy+.10,.76),glassy,False)
    for o in parts[-2:]:
        c=o.copy(); c.scale=(1,-1,1); bpy.context.collection.objects.link(c); parts.append(c)
add('turn',lambda x,y,z: box(x,y,z,(nose(np.array(.66))-.075,.66,.375),(.03,.075,.022),.012),(4.55,.55,.33),(4.80,.76,.42),amber); 
add('mirror',lambda x,y,z: smin(np.sqrt(((x-2.62)/.075)**2+((np.abs(y)-1.0)/.085)**2+((z-1.045)/.058)**2)*.058-.058,box(x,y,z,(2.60,.90,1.0),(.018,.10,.014),.01),.02),(2.45,.75,.93),(2.76,1.12,1.13),chrome)
add('pipe',lambda x,y,z: np.maximum(np.abs(np.hypot(np.abs(y)-.52,z-.27)-.034)-.005,np.abs(x+.0)-.12),(-.14,.44,.21),(.14,.60,.33),chrome)
# window trim
# a wheel: tyre, deep polished lip, five fat spokes
def tyre(x,y,z): r=np.hypot(x,z); d=smax(np.abs(r-.283)-.062,np.abs(y)-.128,.035); gr=np.minimum(np.abs(np.abs(y)-.035),np.abs(np.abs(y)-.085))-.007; return np.maximum(d,-np.maximum(gr,.335-r))
def rim(x,y,z):
    r=np.hypot(x,z); a=np.arctan2(z,x); lip=np.maximum(np.abs(r-.222)-.010,np.abs(y)-.118); s=((a/(2*np.pi)*5)%1-.5)/5*2*np.pi; wide=.040+.10*np.clip(r-.05,0,1); sp=np.maximum(np.maximum(np.abs(np.sin(s)*r)-wide,r-.222),np.abs(y-(.052+.055*np.clip(r/.22,0,1)**2*-.6))-.022); hub=np.maximum(r-.062,np.abs(y-.055)-.030); cap=np.maximum(r-.030,np.abs(y-.075)-.030); return smin(np.minimum(lip,cap),smin(sp,hub,.02),.008)
w1=mesh('tyre',tyre,(-.36,-.14,-.36),(.36,.14,.36),r2,smooth=1); w2=mesh('rim',rim,(-.24,-.13,-.24),(.24,.13,.24),r2,smooth=1); w3=mesh('drum',lambda x,y,z:np.maximum(np.hypot(x,z)-.21,np.abs(y+.05)-.03),(-.22,-.09,-.22),(.22,0,.22),.02,smooth=0)
for o,m in((w1,rubber),(w2,steel),(w3,dark)): o.data.materials.append(m)
turnf=math.radians(13)
for cx in(WF,WB):
    for s in(-1,1):
        for o in(w1,w2,w3): c=o.copy(); c.location=(cx,s*(.768 if cx==WF else .775),WR); c.rotation_euler=(0,.4*cx,(turnf if cx==WF else 0)+(0 if s>0 else math.pi)); bpy.context.collection.objects.link(c); parts.append(c)
for o in(w1,w2,w3): bpy.data.objects.remove(o)
# inside: nothing to see but dark, and the seats' tops
car=bpy.data.objects.new('car',None); bpy.context.collection.objects.link(car)
for o in parts+[shell]:
    o.parent=car
    if o.name[:4] not in('tyre','rim','rim.','drum') and not o.name.startswith(('tyre','rim','drum')): o.location.z-=.050
YAW=math.radians(float(next((a[4:] for a in sys.argv if a.startswith('yaw=')),'52')))
# the car's middle over 0,0; its nose toward the camera (-y) and to the right (+x)
car.rotation_euler=(0,0,-YAW); mid=Vector((2.45,0,0)); mid.rotate(car.rotation_euler); car.location=(-mid.x,-mid.y,0)
fl=bpy.data.meshes.new('floor'); fl.from_pydata([(-30,-30,0),(30,-30,0),(30,30,0),(-30,30,0)],[],[(0,1,2,3)]); fo=bpy.data.objects.new('floor',fl); bpy.context.collection.objects.link(fo); fo.data.materials.append(plain('floor',.05,.5)); fo.is_shadow_catcher=False; fo.visible_camera=False
sc=bpy.context.scene; sc.render.engine='CYCLES'; sc.cycles.device='CPU'; sc.cycles.samples=24 if Q else 220; sc.cycles.use_denoising=True; sc.cycles.max_bounces=6; sc.render.film_transparent=True; sc.view_settings.view_transform='Raw'; sc.render.image_settings.file_format='PNG'; sc.render.image_settings.color_mode='RGBA'; sc.render.image_settings.color_depth='16'; sc.render.resolution_x,sc.render.resolution_y=(768,352) if Q else (1536,704)
sc.world=bpy.data.worlds.new('w'); sc.world.use_nodes=True; sc.world.node_tree.nodes['Background'].inputs[0].default_value=(.030,.012,.012,1)
def area(loc,to,size,col,e,shape='RECTANGLE'):
    l=bpy.data.lights.new('a','AREA'); l.shape=shape; l.size,l.size_y=size; l.energy=e; l.color=col; o=bpy.data.objects.new('a',l); o.location=loc; o.rotation_euler=(Vector(to)-Vector(loc)).to_track_quat('-Z','Y').to_euler(); bpy.context.collection.objects.link(o); return o
# bare bulbs in two rows and the light on the stage in front (red); a big soft one on either side
for x in(-2.2,.4,3.0): 
    for y in(-4.5,-1.2): area((x,y,3.1),(x,y,0),(.5,.5),(1,0,0),70,'DISK')
area((2.5,-7,2.6),(0,0,.6),(3.5,.7),(1,0,0),210)
area((-6.0,-3.0,2.2),(0,0,.5),(.8,3.4),(0,1,0),420); area((-4.5,3.0,2.6),(0,0,.9),(2.5,.5),(0,1,0),150)
area((6.5,-3.5,2.2),(0,0,.5),(.8,3.4),(0,0,1),420); area((5.0,3.0,2.6),(0,0,.9),(2.5,.5),(0,0,1),150)

if 'round' in sys.argv:
    # from where people stand in a ring round it: forty angles, nine degrees apart, on two sheets of 4 x 10
    sc.render.resolution_x,sc.render.resolution_y=512,256; sc.cycles.samples=70; W_=5.6
    cam=bpy.data.cameras.new('c'); co=bpy.data.objects.new('c',cam); bpy.context.collection.objects.link(co); sc.camera=co; D=9.; H_=1.55; co.location=(0,-D,H_); cam.sensor_width=36; cam.lens=36*D/W_; cam.clip_end=100
    co.rotation_euler=(Vector((0,0,.55))-Vector((0,-D,H_))).to_track_quat('-Z','Y').to_euler(); os_=__import__('os'); os_.makedirs('/tmp/hu/turn',exist_ok=True)
    for name,second in(('a',False),('b',True)):
        shell.data.materials.clear(); shell.data.materials.append(coat(second))
        if second:
            for m in(chrome,dark,rubber,steel,glassy,amber): p=m.node_tree.nodes['Principled BSDF']; p.inputs['Base Color'].default_value=(0,0,0,1); p.inputs['Metallic'].default_value=0; p.inputs['Specular IOR Level'].default_value=0; p.inputs['Coat Weight'].default_value=0
        for n in range(40):
            if os_.path.exists(f'/tmp/hu/turn/{name}{n:02d}.png'): continue
            car.rotation_euler=(0,0,math.radians(9*n)); mid=Vector((2.45,0,0)); mid.rotate(car.rotation_euler); car.location=(-mid.x,-mid.y,0); sc.render.filepath=f'/tmp/hu/turn/{name}{n:02d}.png'; bpy.ops.render.render(write_still=True)
    sys.exit()
cam=bpy.data.cameras.new('c'); co=bpy.data.objects.new('c',cam); bpy.context.collection.objects.link(co); sc.camera=co; D=11.3; WIDE=5.0; co.location=(0,-D,.62); co.rotation_euler=(math.pi/2,0,0); cam.sensor_width=36; cam.lens=36*D/WIDE; cam.shift_y=(704/1536*WIDE/2-.62-.30)/WIDE; cam.clip_end=100
for name,second in(('a',False),('b',True)):
    shell.data.materials.clear(); shell.data.materials.append(coat(second))
    for o in parts: o.is_holdout=False
    if second:
        for m in(chrome,dark,rubber,steel,glassy,amber): p=m.node_tree.nodes['Principled BSDF']; p.inputs['Base Color'].default_value=(0,0,0,1); p.inputs['Metallic'].default_value=0; p.inputs['Specular IOR Level'].default_value=0; p.inputs['Coat Weight'].default_value=0
    sc.render.filepath=f"/tmp/hu/{'q_' if Q else ''}{name}.png"; bpy.ops.render.render(write_still=True)
