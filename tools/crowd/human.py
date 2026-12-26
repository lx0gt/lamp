"""People at a show, seen from behind: modelled, dressed, animated and lit here, one small picture per moment."""
import bpy, numpy as np, math, sys, json, os
from skimage.measure import marching_cubes
from mathutils import Vector
V=np.array
def smin(a,b,k): h=np.clip(.5+.5*(b-a)/k,0,1); return b+(a-b)*h-k*h*(1-h)
def cone(P,a,b,ra,rb):
    a,b=V(a,float),V(b,float); d=b-a; t=np.clip(((P-a)@d)/(d@d),0,1); return np.linalg.norm(P-a-t[:,None]*d,axis=1)-(ra+(rb-ra)*t)
def ell(P,c,r):
    q=(P-V(c))/V(r); k0=np.linalg.norm(q,axis=1); k1=np.linalg.norm(q/V(r),axis=1); return k0*(k0-1)/np.maximum(k1,1e-6)
def grid(lo,hi,h):
    ax=[np.arange(l,u,h) for l,u in zip(lo,hi)]; G=np.stack(np.meshgrid(*ax,indexing='ij'),-1); return G.reshape(-1,3),G.shape[:3]
def mesh(name,f,lo,hi,h):
    P,s=grid(lo,hi,h); D=np.concatenate([f(p) for p in np.array_split(P,12)]).reshape(s)
    v,t,_,_=marching_cubes(D,0,spacing=(h,)*3); v+=V(lo); me=bpy.data.meshes.new(name); me.from_pydata(v.tolist(),[],t.tolist()); me.update()
    o=bpy.data.objects.new(name,me); bpy.context.collection.objects.link(o)
    for p in me.polygons: p.use_smooth=True
    return o
class Fig:
    def __init__(s,w):
        s.w=w; s.f=w.get('f',0); g=s.f; b=w.get('build',1.)
        s.sh=.185*(1-.10*g)*b; s.hip=.088*(1+.08*g); s.arm=.29; s.fore=.255
        s.S=lambda d:V([d*s.sh,0,1.43]); up=math.radians(12)
        s.E=lambda d:s.S(d)+V([d*math.cos(up),0,math.sin(up)])*s.arm; s.W=lambda d:s.E(d)+V([d*math.cos(up),0,math.sin(up)])*s.fore
        s.H=lambda d:V([d*s.hip,0,.92]); s.K=lambda d:V([d*.095,.012,.49]); s.A=lambda d:V([d*.10,-.012,.085])
    def torso(s,P,x=0.):
        g=s.f;b=s.w.get('build',1.); bw=s.w.get('waist',b)
        d=ell(P,[0,.0,1.28],[(.158-.014*g)*b+x,.108*b+x,.215+x]); d=smin(d,ell(P,[0,-.005,1.06],[(.132-.012*g)*bw+x,.095*bw+x,.14+x]),.07); d=smin(d,ell(P,[0,-.012,.94],[(.158+.012*g)*bw+x,.112+x,.125+x]),.06)
        for k in(-1,1):
            d=smin(d,ell(P,[k*.075,-.055,1.30],[.075*b+x,.055+x,.13+x]),.035)      # shoulder blades, lats
            t=s.w.get('delts',1.); d=smin(d,cone(P,[k*.02,-.012,1.53],s.S(k)+V([-k*.02,0,.012]),.045*t+x,.045*t+x),.045)
            d=smin(d,ell(P,[k*.075,-.075,.90],[.078+x,.065+x,.085+x]),.03)
            if g: d=smin(d,ell(P,[k*.07,.085,1.27],[.06+x,.05+x,.06+x]),.03)
        return d
    def arms(s,P,x=0.,hand=True):
        d=np.full(len(P),9.); b=s.w.get('build',1.)*(1-.13*s.f)
        for k in(-1,1):
            S,E,W=s.S(k),s.E(k),s.W(k); u=(W-S)/np.linalg.norm(W-S)
            a=smin(ell(P,S+u*.015,[.062*b*s.w.get('delts',1.)+x,.060*b*s.w.get('delts',1.)+x,.060*b*s.w.get('delts',1.)+x]),cone(P,S,E,.047*b+x,.039*b+x),.03); a=smin(a,ell(P,S+u*.15+V([0,.012,0]),[.085+x,.045*b+x,.043*b+x]),.03)
            a=smin(a,cone(P,E,E+u*.09,.039*b+x,.042*b+x),.02); a=smin(a,cone(P,E+u*.09,W,.042*b+x,.026*b+x),.02)
            if hand:
                a=smin(a,ell(P,W+u*.055,[.052,.040,.017]),.015)
                fist=s.w.get('fist',0)
                for i,(o,l) in enumerate([(-.030,.062),(-.010,.074),(.010,.070),(.029,.054)]):
                    fold=fist and not (fist=='horns' and k>0 and i in(0,3) or fist=='both' and i in(0,3) or fist=='point' and k>0 and i==3 or fist=='gun' and k>0 and i in(2,3)); l=l*(1. if fist in(0,1) else 1.22); p=W+u*.088+V([0,o,0]); q=p+u*l*(.35 if fold else 1.)+V([0,o*(.28 if fist in(0,1) else .75),-.004 if not fold else -.03]); a=smin(a,cone(P,p,q,.0092,.0075),.006)
                p=W+u*.03+V([0,.03,0]); a=smin(a,cone(P,p,p+u*.045+V([0,.034,-.006]),.012,.0088),.01)
            d=np.minimum(d,a)
        return d
    def legs(s,P,x=0.):
        d=np.full(len(P),9.)
        for k in(-1,1):
            H,K,A=s.H(k),s.K(k),s.A(k); a=cone(P,H,K,.088+x,.055+x); a=smin(a,cone(P,K,A,.052+x,.037+x),.03); a=smin(a,ell(P,K*.68+A*.32+V([0,-.03,0]),[.05+x,.052+x,.11+x]),.03)
            if x==0: a=smin(a,ell(P,A+V([k*.01,.06,-.045]),[.045,.135,.045]),.02)
            d=smin(d,a,.02)
        return d
    def head(s,P):
        d=ell(P,[0,.002,1.665],[.074,.094,.098]); d=smin(d,ell(P,[0,.035,1.60],[.055,.062,.062]),.035); d=smin(d,cone(P,[0,-.012,1.44],[0,.0,1.60],.057-.010*s.f,.052-.008*s.f),.03)
        for k in(-1,1): d=smin(d,ell(P,[k*.079,-.004,1.640],[.009,.020,.031]),.006)
        if s.w.get('face'):
            d=smin(d,cone(P,[0,.088,1.662],[0,.108,1.622],.007,.012),.010); d=smin(d,ell(P,[0,.078,1.683],[.040,.018,.009]),.012); d=smin(d,ell(P,[0,.072,1.560],[.026,.026,.018]),.02)
            for k in(-1,1): d=np.maximum(d,-ell(P,[k*.030,.100,1.660],[.017,.016,.011])); d=smin(d,ell(P,[k*.040,.066,1.632],[.020,.022,.016]),.02)
            o=s.w.get('shout',0.); d=np.maximum(d,-ell(P,[0,.098,1.590-.006*o],[.022,.022,.005+.012*o]))
        return d
    def body(s,P): return smin(smin(smin(s.torso(P),s.arms(P),.03),s.legs(P),.04),s.head(P),.025)
def smooth(o,n,f=.5):
    m=o.modifiers.new('s','SMOOTH'); m.iterations=n; m.factor=f
    bpy.context.view_layer.objects.active=o; bpy.ops.object.modifier_apply(modifier='s')
def cut(o,keep):
    import bmesh
    b=bmesh.new(); b.from_mesh(o.data); bmesh.ops.delete(b,geom=[v for v in b.verts if not keep(v.co)],context='VERTS'); b.to_mesh(o.data); b.free()
def mat(name,col,rough=.8,sheen=0.,hair=False):
    m=bpy.data.materials.new(name); m.use_nodes=True; n=m.node_tree.nodes; p=n.get('Principled BSDF')
    if hair:
        n.remove(p); h=n.new('ShaderNodeBsdfHairPrincipled'); h.inputs['Color'].default_value=(*col,1) if 'Color' in h.inputs else (0.03,.02,.01,1); h.inputs['Roughness'].default_value=.35; m.node_tree.links.new(h.outputs[0],n.get('Material Output').inputs[0]); return m
    p.inputs['Base Color'].default_value=(*col,1); p.inputs['Roughness'].default_value=rough
    if sheen: p.inputs['Sheen Weight'].default_value=sheen
    return m
def skin(o,rig,F,it=14):
    """Which bone moves which bit of skin: by the part it belongs to, blended across joints."""
    n=len(o.data.vertices); P=np.empty(n*3); o.data.vertices.foreach_get('co',P); P=P.reshape(-1,3)
    D={'hips':ell(P,[0,-.012,.93],[.17,.13,.10]),'spine':cone(P,[0,0,1.06],[0,0,1.16],.125,.13),'chest':smin(ell(P,[0,0,1.31],[.165,.115,.17]),cone(P,[-.09,0,1.42],[.09,0,1.42],.06,.06),.03),
       'neck':cone(P,[0,-.01,1.49],[0,0,1.55],.06,.055),'head':smin(ell(P,[0,.002,1.67],[.085,.1,.105]),ell(P,[0,.04,1.60],[.06,.065,.05]),.03)}
    for k,m in((-1,'L'),(1,'R')):
        S,E,W=F.S(k),F.E(k),F.W(k); u=(W-S)/np.linalg.norm(W-S)
        D['clav'+m]=cone(P,[k*.07,0,1.45],S-u*.035,.045,.062); D['up'+m]=cone(P,S+u*.045,E-u*.02,.055,.045); D['fo'+m]=cone(P,E+u*.02,W-u*.01,.045,.03); D['ha'+m]=cone(P,W+u*.02,W+u*.2,.045,.045)
        D['th'+m]=cone(P,F.H(k)-V([0,0,.05]),F.K(k)+V([0,0,.03]),.10,.06); D['sh'+m]=np.minimum(cone(P,F.K(k)-V([0,0,.03]),F.A(k),.058,.05),cone(P,F.A(k),F.A(k)+V([0,.15,-.03]),.05,.05))
    names=list(D); M=np.stack([D[k] for k in names],1); W=np.exp(-(M-M.min(1,keepdims=True))/.012); W/=W.sum(1,keepdims=True)
    from scipy.sparse import coo_matrix
    e=np.empty(len(o.data.edges)*2,int); o.data.edges.foreach_get('vertices',e); e=e.reshape(-1,2); A=coo_matrix((np.ones(len(e)*2),(np.r_[e[:,0],e[:,1]],np.r_[e[:,1],e[:,0]])),(n,n)).tocsr(); dg=np.maximum(np.asarray(A.sum(1)),1)
    for _ in range(it): W=.3*W+.7*(A@W)/dg
    W[W<.004]=0; W/=W.sum(1,keepdims=True)
    for j,k in enumerate(names):
        g=o.vertex_groups.new(name=k); q=np.round(W[:,j],2)
        for v in np.unique(q):
            if v>0: g.add(np.nonzero(q==v)[0].tolist(),float(v),'REPLACE')
    m=o.modifiers.new('rig','ARMATURE'); m.object=rig; m.use_deform_preserve_volume=True; o.parent=rig
def person(w):
    bpy.ops.wm.read_factory_settings(use_empty=True); sc=bpy.context.scene; rng=np.random.default_rng(w['seed']); F=Fig(w)
    body=mesh('body',F.body,(-.95,-.24,-.02),(.95,.26,1.80),.0085); smooth(body,4); body.data.materials.append(mat('skin',w.get('skin',(.42,.26,.18)),.42))
    # skeleton
    ar=bpy.data.armatures.new('a'); rig=bpy.data.objects.new('rig',ar); sc.collection.objects.link(rig); bpy.context.view_layer.objects.active=rig; bpy.ops.object.mode_set(mode='EDIT'); eb=ar.edit_bones
    def bone(n,a,b,p=None,con=False):
        x=eb.new(n); x.head=Vector(a); x.tail=Vector(b); 
        if p: x.parent=eb[p]; x.use_connect=con
    bone('hips',(0,0,.93),(0,0,1.06)); bone('spine',(0,0,1.06),(0,0,1.25),'hips',True); bone('chest',(0,0,1.25),(0,0,1.47),'spine',True); bone('neck',(0,0,1.47),(0,0,1.57),'chest',True); bone('head',(0,0,1.57),(0,0,1.76),'neck',True)
    for k,n in((-1,'L'),(1,'R')):
        bone('clav'+n,(k*.03,0,1.44),F.S(k),'chest'); bone('up'+n,F.S(k),F.E(k),'clav'+n,True); bone('fo'+n,F.E(k),F.W(k),'up'+n,True); bone('ha'+n,F.W(k),F.W(k)+(F.W(k)-F.E(k))*.4,'fo'+n,True)
        bone('th'+n,F.H(k),F.K(k),'hips'); bone('sh'+n,F.K(k),F.A(k),'th'+n,True)
    bpy.ops.object.mode_set(mode='OBJECT'); bpy.ops.object.select_all(action='DESELECT'); body.select_set(True); rig.select_set(True); bpy.context.view_layer.objects.active=rig; skin(body,rig,F)
    # clothes
    cl=[]; loose=w.get('loose',.022); sleeve=w.get('sleeve',.62); hem=w.get('hem',.84)
    if w.get('top','tee')!='none':
        def shirt(P): 
            t=F.torso(P,loose*.75); t=np.minimum(t,cone(P,[0,0,1.33],[0,-.004,hem-.05],.10,.10)); 
            return smin(t,F.arms(P,loose*.72,False),.05) if sleeve>0 else t
        o=mesh('shirt',shirt,(-.95,-.26,.7),(.95,.28,1.62),.014)
        L=np.linalg.norm(F.E(1)-F.S(1)); reach=F.sh+L*sleeve if sleeve>0 else F.sh-.045
        cut(o,lambda c: c.z>hem and abs(c.x)<reach and not (math.hypot(c.x*.95,c.y+.004)<.082 and c.z>1.44)); smooth(o,3)
        o.data.materials.append(mat('cloth',w.get('cloth',(.05,.05,.055)),.88,.35))
        c=o.modifiers.new('cloth','CLOTH'); q=c.settings; q.quality=6; q.mass=.22; q.tension_stiffness=q.compression_stiffness=14; q.shear_stiffness=6; q.bending_stiffness=w.get('bend',.25); q.air_damping=1.2; q.tension_damping=q.compression_damping=6; q.shear_damping=6
        k=c.collision_settings; k.collision_quality=3; k.distance_min=.004; k.use_self_collision=False
        cl.append(o)
    legs=mesh('jeans',lambda P:smin(F.legs(P,.012),F.torso(P,.012),.03),(-.3,-.25,.05),(.3,.25,1.02),.0125); cut(legs,lambda c:c.z<1.0 and c.z>.10); smooth(legs,3); legs.data.materials.append(mat('denim',(.03,.04,.07),.9))
    skin(legs,rig,F)
    # targets
    def empty(n,p): e=bpy.data.objects.new(n,None); e.location=p; sc.collection.objects.link(e); return e
    T={}
    for k,n in((-1,'L'),(1,'R')):
        T['h'+n]=empty('h'+n,F.W(k)); T['e'+n]=empty('e'+n,F.E(k)+V([0,-.4,0])); T['f'+n]=empty('f'+n,F.A(k)); T['k'+n]=empty('k'+n,F.K(k)+V([0,.6,0]))
        c=rig.pose.bones['fo'+n].constraints.new('IK'); c.target=T['h'+n]; c.chain_count=2; c.pole_target=T['e'+n]; c.pole_angle=math.radians(w.get('pole',{}).get(n,-90 if k<0 else -90))
        c=rig.pose.bones['sh'+n].constraints.new('IK'); c.target=T['f'+n]; c.chain_count=2; c.pole_target=T['k'+n]; c.pole_angle=math.radians(-90)
    m=body.modifiers.new('hit','COLLISION'); body.collision.thickness_outer=.006; body.collision.thickness_inner=.05; body.collision.cloth_friction=12
    # the pole angle that leaves everybody standing as they were made
    dg=bpy.context.evaluated_depsgraph_get
    for bn,first in(('foL','upL'),('foR','upR'),('shL','thL'),('shR','thR')):
        c=rig.pose.bones[bn].constraints[0]; best=(9,0)
        for a in range(-180,180,5):
            c.pole_angle=math.radians(a); bpy.context.view_layer.update(); q=rig.pose.bones[first].matrix.to_quaternion().rotation_difference(rig.data.bones[first].matrix_local.to_quaternion()).angle
            q=min(q,2*math.pi-q); best=min(best,(q,a))
        c.pole_angle=math.radians(best[1])
        if best[0]>.3: print('pole',bn,best)
    return sc,F,body,rig,T,cl,legs,rng
