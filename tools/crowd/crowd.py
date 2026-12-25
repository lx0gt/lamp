from human import *
from mathutils import Quaternion, Matrix
FALL=V([0,0,-15.]); RES=(256,352); WIDE=1.13; LOW=.80; SUB=16
def bell(x,c,w): d=(x-c+.5)%1-.5; return math.exp(-(d/w)**2)
def head_sdf(P): return smin(ell(P,[0,.002,1.665],[.076,.096,.100]),ell(P,[0,.035,1.60],[.057,.064,.064]),.035)
def lift(P,f,by):
    """Points inside (or closer than `by`) come out along the surface."""
    d=f(P); e=.004; g=np.stack([f(P+V(a)*e)-d for a in np.eye(3)],1); g/=np.linalg.norm(g,axis=1,keepdims=True)+1e-9; return P+g*np.maximum(by-d,0)[:,None],g
class Hair:
    def __init__(s,F,w,rng):
        s.kind=w['hair']; N={'short':5200,'fade':4200,'messy':5200,'curly':5200,'long':5200,'pony':5200,'cap':1700,'bucket':1500}[s.kind]
        s.long=s.kind in('long','pony'); u=rng.normal(size=(N*5,3)); u/=np.linalg.norm(u,axis=1,keepdims=True); P=V([0,.002,1.665])+u*V([.076,.096,.100]); P,g=lift(P,head_sdf,0.)
        line=np.where(P[:,1]>.02,1.665+(P[:,1]-.02)*.75,1.588-.012*np.sign(.03-abs(P[:,0])*.6)); ok=P[:,2]>line
        if s.kind in('cap','bucket'): ok&=P[:,2]<1.665
        P=P[ok][:N]; g=g[ok][:N]; s.n=len(P); K=s.k={'long':20,'pony':22}.get(s.kind,9)
        L={'short':.030,'fade':.022,'messy':.075,'curly':.085,'long':.40,'pony':.44,'cap':.028,'bucket':.03}[s.kind]*rng.uniform(.65,1.15,s.n)*w.get('hairlen',1.)
        if s.kind=='fade': L*=np.clip((P[:,2]-1.60)/.10,.18,1.4)
        X=np.zeros((s.n,K,3)); X[:,0]=P; d=g.copy(); cl=rng.normal(size=(s.n,3))*.25; tie=V([0,-.108,1.69])
        for k in range(1,K):
            t=k/(K-1); st=(L/(K-1))[:,None]
            if s.kind=='pony':
                q=tie-X[:,k-1]; r=np.linalg.norm(q,axis=1,keepdims=True); d=np.where(r>.02,q/np.maximum(r,1e-6),V([0,-.55,-.8])) if k<9 else V([0,-.4+.12*k*.2,-.9])+cl*.35
                st=np.where(r>.02,np.maximum(st*0,np.maximum(r/(9-k) if k<9 else .02,.004)),.03) if k<9 else np.full((s.n,1),.030)
            else:
                grav={'long':.55,'short':.18,'fade':.12,'messy':.22,'curly':.05,'cap':.45,'bucket':.45}[s.kind]
                d=d*(1-grav)+V([0,-.12,-1])*grav+cl*(.5 if s.kind in('messy','curly') else .12)
                if s.kind=='curly': a=k*1.9+cl[:,0]*20; d=d*.55+np.stack([np.cos(a),np.sin(a),np.sin(a*.7)],1)*.75
            d=d/np.linalg.norm(d,axis=1,keepdims=True); Y=X[:,k-1]+d*st; Y,_=lift(Y,head_sdf,.004+.010*t+abs(cl[:,1])*.02); X[:,k]=Y
        s.rest=X; s.seg=np.linalg.norm(X[:,1:]-X[:,:-1],axis=2); s.pos=X.copy(); s.old=X.copy(); s.F=F; s.stiff=9 if s.kind=='pony' else 3
        c=bpy.data.hair_curves.new('hair'); c.add_curves([K]*s.n); s.c=c; o=bpy.data.objects.new('hair',c); bpy.context.collection.objects.link(o)
        c.materials.append(mat('hair',(w.get('haircol',.05),)*3,hair=True)); rad=np.tile(np.linspace(.00042,.00016,K),s.n)*(1.5 if s.kind!='long' else 1.35); r=c.attributes.get('radius') or c.attributes.new('radius','FLOAT','POINT'); r.data.foreach_set('value',rad.astype('f4')); s.put(X)
    def put(s,X): a=s.c.attributes['position']; a.data.foreach_set('vector',X.reshape(-1).astype('f4')); s.c.update_tag()
    def step(s,M,C):
        """M: head, C: chest: how they moved from where they were made."""
        t=lambda M,X:(X.reshape(-1,3)@M[:3,:3].T+M[:3,3]).reshape(X.shape); T=t(M,s.rest)
        if s.long:
            dt=1/34; new=s.pos+(s.pos-s.old)*.90+FALL*dt*dt; s.old=s.pos; new[:,:s.stiff]=T[:,:s.stiff]
            Mi,Ci=np.linalg.inv(M),np.linalg.inv(C)
            for it in range(9):
                for k in range(s.stiff,s.k):
                    d=new[:,k]-new[:,k-1]; l=np.linalg.norm(d,axis=1,keepdims=True)+1e-9; new[:,k]=new[:,k-1]+d/l*s.seg[:,k-1:k]
                if it in(3,6,8):
                    q=new[:,s.stiff:].reshape(-1,3); q=t(M,lift(t(Mi,q),head_sdf,.006)[0]); q=t(C,lift(t(Ci,q),lambda P:s.F.torso(P,.016),.004)[0]); new[:,s.stiff:]=q.reshape(new[:,s.stiff:].shape)
            s.pos=new
        else: s.pos=T
        s.put(s.pos)
def hat(kind,F,rig):
    if kind=='cap': f=lambda P:np.maximum(np.minimum(ell(P,[0,.002,1.672],[.086,.107,.112]),np.maximum(ell(P,[0,-.13,1.652],[.062,.080,.030]),-ell(P,[0,-.13,1.640],[.075,.09,.030]))),1.648-P[:,2]-.02*(P[:,1]<-.05))
    else: f=lambda P:np.minimum(np.maximum(ell(P,[0,.002,1.670],[.090,.111,.118]),1.668-P[:,2]),np.maximum(abs(P[:,2]-(1.680-.42*(np.hypot(P[:,0],P[:,1]*.86)-.085)))-.006,np.maximum(np.hypot(P[:,0],P[:,1]*.86)-.150,.080-np.hypot(P[:,0],P[:,1]*.86))))
    o=mesh('hat',f,(-.2,-.24,1.55),(.2,.2,1.84),.006); smooth(o,3); o.data.materials.append(mat('hat',(.09,)*3,.85,.4)); g=o.vertex_groups.new(name='head'); g.add(range(len(o.data.vertices)),1,'REPLACE'); m=o.modifiers.new('r','ARMATURE'); m.object=rig; o.parent=rig; return o
def pose(w,p,calm):
    """Where everything is at moment p (0..1) of a beat (or of a slow sway)."""
    o={}; a=w['arms']; TAU=2*math.pi; b=w.get('bias',0.)
    if calm:
        sw=math.sin(TAU*p); o.update(hop=0,crouch=.012+.012*math.cos(2*TAU*p),x=.035*sw,lean=2,roll=3.5*sw,twist=4*math.sin(TAU*p+.6),nod=3*math.cos(2*TAU*p)-4,tuck=0)
        dn=lambda k:(V([k*(.235+.01*sw*k),.05,.93]),V([k*.9,-.6,1.1]))
        up=lambda k,x,y,z:(V([k*x+.05*sw,y,z]),V([k*1.0,-.1,.75]))
        H={'down':(dn(-1),dn(1)),'phone':(dn(-1),up(1,.10,.34,1.80)),'phone2':(up(-1,.085,.36,1.76),up(1,.085,.36,1.76)),'cross':(up(-1,.10,.27,1.18),up(1,.10,.25,1.22)),'wave':(dn(-1),(V([.24+.13*sw,.08,1.99]),V([1.1,-.1,1.4]))),'waves':((V([-.24+.12*sw,.08,1.97]),V([-1.1,-.1,1.4])),(V([.24+.12*sw,.08,1.97]),V([1.1,-.1,1.4]))),'drink':(dn(-1),up(1,.17,.27,1.36)),'smoke':(dn(-1),(V([.275+.02*sw,.19,1.66+.03*math.sin(TAU*p+1.2)]),V([.80,-.5,1.0]))),'smoke2':((V([-.265+.02*sw,.19,1.68+.03*math.sin(TAU*p)]),V([-.80,-.5,1.0])),dn(1)),'cup':(dn(-1),(V([.24+.07*sw,.12,1.80+.03*math.cos(TAU*p)]),V([1.0,-.2,1.35]))),'cup2':((V([-.21+.08*sw,.12,1.82]),V([-1.0,-.2,1.4])),(V([.36,.12,1.50]),V([.9,-.4,1.0]))),'devil':((V([-.375+.03*sw,.10,1.80]),V([-1.0,-.4,1.15])),(V([.375+.03*sw,.10,1.84]),V([1.0,-.4,1.15]))),'zyzz':((V([-.545,.03,1.585+.015*sw]),V([-.75,-.7,1.05])),(V([-.085+.01*sw,.0,1.90]),V([.85,-.25,2.75]))),'light':(dn(-1),(V([.16+.15*sw,.15,2.02]),V([.85,-.2,1.45]))),'light2':((V([-.17+.15*sw,.13,1.98]),V([-.9,-.2,1.42])),(V([.10+.02*sw,.20,1.20]),V([.9,-.3,1.1])))}[a]
    else:
        u=min(max((p-.22)/.68,0),1); o.update(hop=.20*4*u*(1-u),crouch=.115*bell(p,.10,.115),x=.012*math.sin(TAU*p+b),lean=6+9*bell(p,.10,.16),roll=2.*math.sin(TAU*p+b),twist=3*math.sin(TAU*p+b*2),nod=11*bell(p,.08,.14)-9,tuck=.10*4*u*(1-u))
        P=bell(p,.02+b*.03,.20); z=2.0+.07*P-.10*bell(p,.52,.2)
        hi=lambda k,x,y=.10,dz=0.:(V([k*(x+.04*(1-P)),y+.05*P,z+dz]),V([k*1.2,.05,1.45]))
        lo=lambda k:(V([k*(.27+.03*P),.17,1.16+.09*P]),V([k*1.0,-.6,1.05]))
        pump=(V([.20,.10+.07*P,1.72+.33*P]),V([1.2,-.05,1.35]))
        H={'both':(hi(-1,.20),hi(1,.20)),'vee':(hi(-1,.36,.05,-.04),hi(1,.36,.05,-.04)),'pump':(lo(-1),pump),'one':(lo(-1),hi(1,.17)),'clap':(hi(-1,.05+.16*(1-P),.14,-.05),hi(1,.05+.16*(1-P),.14,-.05)),'half':((V([-.33,.20,1.52+.16*P]),V([-1.1,-.3,1.2])),(V([.33,.20,1.52+.16*bell(p,.5,.2)]),V([1.1,-.3,1.2]))),'phone':(hi(-1,.18),(V([.12,.32,1.80]),V([1.0,-.1,.75]))),'none':(lo(-1),lo(1)),'cup':(lo(-1),(V([.21,.12,1.76+.08*P]),V([1.2,-.05,1.4]))),'devil':(hi(-1,.32,.05,-.10),hi(1,.32,.05,-.06))}[a]
    r=np.random.default_rng(w['seed']+50); j=r.uniform(-1,1,(2,3))*V([.05,.04,.055])*(1. if not calm else .5)
    if a not in('clap','phone2'): H=tuple((h+j[i],e+V([0,r.uniform(-.3,.2),0])) for i,(h,e) in enumerate(H))
    o['H']=H; return o
HELD=('smoke','cup','cup2','smoke2')
def chain(P,pts,ra,rb):
    q=[V(x,float) for x in pts]; q=[2*q[0]-q[1]]+q+[2*q[-1]-q[-2]]; pts=[.5*(2*b+(c-a)*t+(2*a-5*b+4*c-d)*t*t+(3*b-a-3*c+d)*t**3) for a,b,c,d in zip(q,q[1:],q[2:],q[3:]) for t in(0,.25,.5,.75)]+[q[-2]]
    n=len(pts)-1; d=np.full(len(P),9.)
    for i in range(n): d=smin(d,cone(P,pts[i],pts[i+1],ra+(rb-ra)*i/n,ra+(rb-ra)*(i+1)/n),.006)
    return d
def horns(rig):
    """What makes a devil: horns, ears, and a tail."""
    dark=mat('devil',(.012,)*3,.5); r=[]
    def top(P):
        d=np.full(len(P),9.)
        for k in(-1,1): d=np.minimum(d,chain(P,[[k*.042,.02,1.735],[k*.076,.01,1.772],[k*.093,0,1.820],[k*.088,-.008,1.868],[k*.068,-.012,1.905]],.021,.003)); d=np.minimum(d,chain(P,[[k*.072,0,1.64],[k*.112,-.01,1.69],[k*.150,-.02,1.755]],.020,.003))
        return d
    line=[[0,-.10,.95],[.09,-.22,.90],[.20,-.27,.96],[.265,-.28,1.08],[.27,-.28,1.20]]
    def tail(P):
        d=chain(P,line,.026,.013); d=np.minimum(d,chain(P,[[.31,-.28,1.175],[.27,-.28,1.21],[.262,-.28,1.33]],.012,.003)); d=np.minimum(d,chain(P,[[.225,-.28,1.175],[.262,-.28,1.21],[.262,-.28,1.33]],.012,.003))
        for (a,b) in zip(line,line[1:]):      # spikes down its back
            for t in(.25,.75): q=V(a)*(1-t)+V(b)*t; e=V(b)-V(a); n=V([e[2],0,-e[0]]); n/=np.linalg.norm(n)+1e-9; d=np.minimum(d,cone(P,q,q+n*.060+e/np.linalg.norm(e)*.020,.014,.0015))
        return d
    for n,f,lo,hi,b in(('horns',top,(-.2,-.06,1.6),(.2,.08,2.06),'head'),('tail',tail,(-.05,-.36,.78),(.52,-.04,1.6),'hips')):
        o=mesh(n,f,lo,hi,.006); smooth(o,2); o.data.materials.append(dark); g=o.vertex_groups.new(name=b); g.add(range(len(o.data.vertices)),1,'REPLACE'); m=o.modifiers.new('r','ARMATURE'); m.object=rig; o.parent=rig
def make(w,calm,out):
    sc,F,body,rig,T,cl,legs,rng=person(w); hair=Hair(F,w,rng); hatk=w['hair'] if w['hair'] in('cap','bucket') else None
    if hatk: hat(hatk,F,rig)
    phone=None
    if w['arms']=='devil': horns(rig)
    prop=None
    if w['arms'] in HELD:
        if 'smoke' in w['arms']: bpy.ops.mesh.primitive_cylinder_add(radius=.0045,depth=.085)
        else: bpy.ops.mesh.primitive_cone_add(radius1=.033,radius2=.047,depth=.125,vertices=40)
        prop=bpy.context.object; prop.data.materials.append(mat('prop',(.75,)*3 if 'smoke' in w['arms'] else (.5,)*3,.4))
    if 'phone' in w['arms'] :
        bpy.ops.mesh.primitive_cube_add(size=1); phone=bpy.context.object; phone.scale=(.148,.009,.072); m=phone.modifiers.new('b','BEVEL'); phone.data.materials.append(mat('phone',(.02,)*3,.3))
    a_=w['arms']; sc.render.fps=34; pb=rig.pose.bones
    for b in pb: b.rotation_mode='QUATERNION'
    def turn(n,ax,deg):
        M=rig.data.bones[n].matrix_local.to_3x3().inverted(); return Quaternion(M@Vector(ax),math.radians(deg))
    def apply(o,mix):
        z=(o['hop']-o['crouch'])*mix; rig.location=(o['x']*mix,-.03*o['crouch']/.1*mix,z)
        pb['hips'].rotation_quaternion=turn('hips',(1,0,0),-o['lean']*.4*mix)@turn('hips',(0,1,0),o['roll']*.5*mix); pb['spine'].rotation_quaternion=turn('spine',(1,0,0),-o['lean']*.35*mix)@turn('spine',(0,0,1),o['twist']*.5*mix); pb['chest'].rotation_quaternion=turn('chest',(1,0,0),-o['lean']*.25*mix)@turn('chest',(0,0,1),o['twist']*.5*mix)@turn('chest',(0,1,0),-o['roll']*.3*mix)
        pb['head'].rotation_quaternion=turn('head',(1,0,0),-o['nod']*mix)@turn('head',(0,0,1),(w.get('look',0)-o['twist']*.6)*mix)
        for i,(k,n) in enumerate(((-1,'L'),(1,'R'))):
            h,e=o['H'][i]; h=h+V([o['x'],0,z]); e=e+V([0,0,z]); r=F.W(k); m2=mix; mid=V([k*.45*4*m2*(1-m2),.10*4*m2*(1-m2),0]); T['h'+n].location=r*(1-m2)+h*m2+mid; T['e'+n].location=(F.E(k)+V([0,-.4,0]))*(1-m2)+e*m2
            raise_=min(max((h[2]-z-1.35)/.6,0),1)*m2; pb['clav'+n].rotation_quaternion=turn('clav'+n,(0,-k,0),30*raise_)
            T['f'+n].location=F.A(k)+V([0,-.02*o['tuck']/.1,o['hop']+o['tuck']*.6])*mix; T['k'+n].location=F.K(k)+V([0,.6,o['hop']*mix])
        return z
    # camera and the three lights, one to a colour
    cd=bpy.data.cameras.new('c'); cam=bpy.data.objects.new('c',cd); sc.collection.objects.link(cam); sc.camera=cam; cd.type='ORTHO'; k_=1.2 if w['arms']=='zyzz' else 1.; cd.ortho_scale=k_*WIDE*RES[1]/RES[0]; cam.rotation_euler=(math.radians(90),0,0)
    def sun(col,az,el,e,ang):
        l=bpy.data.lights.new('s','SUN'); l.energy=e; l.color=col; l.angle=math.radians(ang); o=bpy.data.objects.new('s',l); sc.collection.objects.link(o); d=V([math.sin(math.radians(az))*math.cos(math.radians(el)),math.cos(math.radians(az))*math.cos(math.radians(el)),math.sin(math.radians(el))]); o.rotation_euler=Vector(d).to_track_quat('Z','Y').to_euler()
    sun((1,0,0),0,9,5.,7); sun((0,1,0),-62,42,3.4,12); sun((0,0,1),62,42,3.4,12)
    sc.render.engine='CYCLES'; cy=sc.cycles; cy.samples=110; cy.use_denoising=False; cy.max_bounces=5; sc.render.film_transparent=True; sc.view_settings.view_transform='Raw'; sc.render.image_settings.file_format='PNG'; sc.render.image_settings.color_mode='RGBA'; sc.render.image_settings.color_depth='16'; sc.render.resolution_x,sc.render.resolution_y=RES
    cycles=3 if not calm else 2; per=SUB if not calm else 32; lead=26; total=lead+per*cycles; sc.frame_end=total+4; meta=[]
    for f in range(1,total+1):
        t=f-1; ph=((t-lead)/per)%1; mix=min(t/(lead-2),1); mix=mix*mix*(3-2*mix)
        def on(sc2,ph=ph,mix=mix): pass
        z=apply(pose(w,ph,calm),mix)
        # cloth reads the animation, so the pose has to be in it
        rig.keyframe_insert('location',frame=f)
        for b in pb:
            if b.name in('hips','spine','chest','head','clavL','clavR'): b.keyframe_insert('rotation_quaternion',frame=f)
        for e in T.values(): e.keyframe_insert('location',frame=f)
        sc.frame_set(f); dg=bpy.context.evaluated_depsgraph_get(); R=rig.evaluated_get(dg)
        X=lambda n:np.array(R.matrix_world@R.pose.bones[n].matrix@rig.data.bones[n].matrix_local.inverted()); hair.step(X('head'),X('chest'))
        k=t-(total-per); step=2 if not calm else 4
        if k>=0 and k%step==0:
            cam.location=(-.28 if a_=='zyzz' else 0,-4,k_*(LOW+WIDE*RES[1]/RES[0]/2)+z+(pose(w,ph,calm)['crouch'])) # the hop itself is added later
            i=k//step
            if phone:
                hw=X('haR')@np.append(F.W(1)+(F.W(1)-F.E(1))*.38,1); c=hw[:3]; 
                if w['arms']=='phone2': c=(c+(X('haL')@np.append(F.W(-1)+(F.W(-1)-F.E(-1))*.38,1))[:3])/2
                c=c+V([0,-.012,.03]); phone.location=c; bpy.context.view_layer.update(); meta.append([float((c[0])/WIDE+.5),float((c[2]-cam.location.z)/(WIDE*RES[1]/RES[0])+.5)])
            if prop:
                n,k2=('L',-1) if a_ in('smoke2','cup2') else ('R',1); c=(X('ha'+n)@np.append(F.W(k2)+(F.W(k2)-F.E(k2))*(.42 if 'smoke' in a_ else .34),1))[:3]
                if 'smoke' in a_: prop.rotation_euler=(math.radians(20),math.radians(62*k2),0); c=c+V([k2*.030,0,.022]); tip=c+V([k2*.040,0,.02])
                else: c=c+V([0,0,.045]); tip=c
                prop.location=c; bpy.context.view_layer.update(); meta.append([float(tip[0]/WIDE+.5),float((tip[2]-cam.location.z)/(WIDE*RES[1]/RES[0])+.5)])
            if a_[:5]=='light':
                n,k2=('L',-1) if a_=='light2' else ('R',1); c=(X('ha'+n)@np.append(F.W(k2)+(F.W(k2)-F.E(k2))*.34,1))[:3]; meta.append([float(c[0]/WIDE+.5),float((c[2]-cam.location.z)/(WIDE*RES[1]/RES[0])+.5)])
            sc.render.filepath=f'{out}_{i:02d}.png'; bpy.ops.render.render(write_still=True)
    json.dump(meta,open(out+'.json','w'))
G=lambda v:(v,)*3
def W(seed,hair,arms,top=1,**k): return dict(seed=seed,hair=hair,arms=arms,skin=G(.34),**k)
JUMP=[W(1,'short','both',cloth=G(.06)),W(2,'long','vee',f=1,cloth=G(.22),sleeve=.22,hem=.90,loose=.012,haircol=.10),W(3,'cap','pump',cloth=G(.10),fist=1,loose=.034),W(4,'pony','one',f=1,cloth=G(.05),sleeve=.35,hem=.90,loose=.012,haircol=.16),W(5,'messy','clap',cloth=G(.30),build=.95),W(6,'curly','half',cloth=G(.08),loose=.03,sleeve=.7),W(7,'bucket','both',cloth=G(.14),fist=1,bias=.8),W(8,'fade','phone',cloth=G(.04),build=1.07)]
CALM=[W(11,'short','down',cloth=G(.07)),W(12,'long','phone',f=1,cloth=G(.2),sleeve=.35,hem=.92,loose=.012,haircol=.08),W(13,'messy','phone2',cloth=G(.12)),W(14,'pony','waves',f=1,cloth=G(.06),sleeve=.22,hem=.88,loose=.012,haircol=.14),W(15,'cap','drink',cloth=G(.1),loose=.034),W(16,'curly','wave',cloth=G(.25),loose=.028),W(17,'messy','light',cloth=G(.09),loose=.030,fist=1),W(18,'long','light2',f=1,cloth=G(.16),sleeve=.5,hem=.92,loose=.014,haircol=.10,fist=1)]
# the odd ones: True for those who sway
ODD=[(W(21,'fade','smoke',cloth=G(.07),fist=1),True),(W(22,'long','smoke2',f=1,cloth=G(.18),sleeve=.22,hem=.90,loose=.012,haircol=.12,fist=1),True),(W(23,'cap','cup',cloth=G(.12),loose=.03,fist=1),True),(W(24,'pony','cup2',f=1,cloth=G(.06),sleeve=.22,hem=.88,loose=.012,haircol=.10,fist=1),True),(W(25,'messy','cup',cloth=G(.20),fist=1),False),(dict(seed=26,hair='fade',arms='devil',skin=G(.015),cloth=G(.01),top='none',build=1.36,waist=1.12,delts=1.22,haircol=.01),False),(dict(seed=26,hair='fade',arms='devil',skin=G(.015),cloth=G(.01),top='none',build=1.36,waist=1.12,delts=1.22,haircol=.01),True),(dict(seed=28,hair='messy',arms='zyzz',skin=G(.40),top='none',build=1.20,haircol=.12),True)]
if __name__=='__main__':
    os.makedirs('/tmp/hu/out',exist_ok=True)
    for a in sys.argv[1:]:
        calm=a[0]=='c'; i=int(a[1:]); 
        if a[0]=='o': make(*ODD[i],f'/tmp/hu/out/{a}')
        else: make((CALM if calm else JUMP)[i],calm,f'/tmp/hu/out/{a}')
