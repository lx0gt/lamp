"""The same people when it's rock: heads down, a pit, somebody carried overhead, and four of them on the stage.
`gig.py b0 p3 s1 ...` draws one row of eight pictures each; `gig.py -q b0` a single rough one."""
import crowd
from crowd import *
TAU=2*math.pi; QUICK=False; FULL=1.38
def ease(x): x=min(max(x,0),1); return x*x*(3-2*x)
def low(p):
    """How far down a head is: quick on its way to the beat, slower back up."""
    p%=1; return ease(1-p/.55) if p<.55 else ease((p-.68)/.32)
def dn(k,sw=0.): return (V([k*.25,.10,1.00]),V([k*1.0,-.5,1.1]))
def run(o,p,far=.30,high=.32,wide=0.):
    F=[]
    for k in(-1,1):
        a=(p+(.5 if k>0 else 0))%1
        if a<.5: F.append(V([k*wide,far*(1-4*a),0]))
        else: b=(a-.5)*2; F.append(V([k*wide,far*(-1+2*ease(b)),high*math.sin(math.pi*b**.8)]))
    o['F']=F; o['hop']=.035*abs(math.sin(TAU*p+.6)); return o
def swing(p,k,h=1.16,out=.27,go=.17): s=math.sin(TAU*(p+(.5 if k<0 else 0))); return (V([k*out,.14+go*s,h+.10*s]),V([k*1.0,-.75,1.15]))
def pose(w,p):
    a=w['arms']; o=dict(hop=0,crouch=0,x=0,lean=0,roll=0,twist=0,nod=0,tuck=0,hroll=0,H=(dn(-1),dn(1)),F=[V([0,0,0])]*2); D=low(p); s=math.sin(TAU*p); c=math.cos(TAU*p)
    if a in('bang','horns','fist','arms','mild'):
        g={'bang':1.,'horns':.62,'fist':.5,'arms':.45,'mild':.30}[a]
        o.update(crouch=.02+.085*D*g,x=.012*s,lean=8+44*D*g,roll=2*s,twist=3*s,nod=-14+66*D*(.45+.55*g))
        z=1.98-.16*D*g
        H={'bang':((V([-.30,.16-.05*D,1.02-.05*D]),V([-1.1,-.4,1.1])),(V([.30,.16-.05*D,1.02-.05*D]),V([1.1,-.4,1.1]))),
           'horns':(dn(-1),(V([.24+.02*s,.16,z+.05]),V([1.15,-.05,1.4]))),
           'fist':(dn(-1),(V([.22,.16+.10*D,2.02-.34*D]),V([1.2,-.05,1.35]))),
           'arms':((V([-.30,.12,z+.03]),V([-1.2,-.05,1.4])),(V([.30,.12,z+.05]),V([1.2,-.05,1.4]))),
           'mild':((V([-.10,.28,1.17]),V([-1.0,-.1,.8])),(V([.10,.26,1.21]),V([1.0,-.1,.8])))}[a]
        o['H']=H
    elif a=='mill':        # the whole head goes round, hair after it
        o.update(crouch=.09+.03*c,x=.05*s,lean=34+16*c,roll=20*s,twist=14*s,nod=26+34*c,hroll=46*s,H=((V([-.27,.14,.86]),V([-1.1,-.3,1.1])),(V([.27,.14,.86]),V([1.1,-.3,1.1]))),F=[V([-.10,0,0]),V([.10,0,0])])
    elif a=='surf':        # on everybody's hands, on his back
        k1=.10*s; o.update(lean=-9+4*s,nod=-24+8*c,twist=5*s,roll=4*c,H=((V([-.34+.05*c,.34+.16*s,1.80+.06*c]),V([-1.1,.1,1.4])),(V([.34,.30-.18*s,1.86]),V([1.1,.1,1.4]))),F=[V([-.05,.10+.16*s,.10+.08*c]),V([.06,.26-.20*s,.22-.10*c])])
    elif a=='run': run(o,p); o.update(lean=17,twist=11*s,nod=-6+5*math.cos(2*TAU*p),crouch=.05,H=(swing(p,-1),swing(p,1)))
    elif a=='elbows': run(o,p,.27,.26); o.update(lean=24,twist=20*s,nod=8,crouch=.09,H=((V([-.12,.24+.06*s,1.24]),V([-1.4,.1,1.5])),(V([.12,.24-.06*s,1.24]),V([1.4,.1,1.5]))))
    elif a=='shove':
        P=bell(p,.30,.16); o.update(lean=8+20*P,crouch=.06+.05*P,nod=4*P-4,twist=5*s,H=((V([-.17,.22+.38*P,1.24+.12*P]),V([-1.1,-.4,1.0])),(V([.17,.22+.38*P,1.24+.12*P]),V([1.1,-.4,1.0]))),F=[V([0,.30-.10*P,0]),V([0,-.28,.03*P])])
    elif a=='wide': run(o,p,.26,.30,.03); o.update(lean=14,twist=14*s,roll=6*s,nod=-8,crouch=.05,H=((V([-.52,.16+.08*s,1.36]),V([-1.2,-.5,1.0])),(V([.52,.16-.08*s,1.40]),V([1.2,-.5,1.0]))))
    elif a=='fists':       # both arms going round like a mill, one leg up
        R=lambda k,q:(V([k*(.26+.05*math.cos(TAU*q)),.16+.34*math.cos(TAU*q),1.42+.42*math.sin(TAU*q)]),V([k*1.2,-.3,1.2])); run(o,p,.20,.36); o.update(lean=12,twist=26*s,nod=10,crouch=.08,H=(R(-1,p),R(1,p+.5)))
    elif a=='slam': run(o,p,.26,.22); o.update(lean=22,roll=-13,twist=-34+6*s,nod=10,crouch=.10,H=((V([-.10,.26,1.16]),V([-1.2,.3,1.1])),(V([.06,.28,1.30]),V([1.1,.4,1.2]))))
    elif a=='pogo': u=min(max((p-.15)/.7,0),1); h=4*u*(1-u); o.update(hop=.17*h,crouch=.12*bell(p,.02,.12),lean=8,roll=12*s,twist=16*s,nod=-6+10*bell(p,.05,.15),H=((V([-.36,.12,1.78+.1*s]),V([-1.2,-.1,1.4])),(V([.40,.10,1.72-.1*s]),V([1.2,-.1,1.4]))),F=[V([-.03,-.06*h,.10*h]),V([.03,.05*h,.16*h])])
    # on the stage
    elif a in('guitar','bass','guitar2','bass2'):
        loud=a[-1]!='2'; g=1. if loud else .16; bs=a[:4]=='bass'
        o.update(crouch=(.13 if loud else .03)+.05*D*g,x=.03*s*g,lean=8+30*D*g,roll=(4 if loud else 2)*s,twist=(8 if loud else 3)*s,nod=(4 if loud else 16)+50*D*g,F=[V([-.17,.10,0]),V([.17,-.05,0])] if loud else [V([-.04,.04,0]),V([.05,0,0])])
        n=8 if loud and not bs else 4 if loud else 2; o['strum']=math.sin(TAU*p*n/2); o['fret']=.03*math.sin(TAU*p)+(.05 if p>.5 else 0)
    elif a=='sing': o.update(crouch=.08+.05*D,x=.02*s,lean=10+22*D,roll=5*s,twist=8*s,nod=-8+26*D,H=((V([-.36,.10,1.80-.12*D]),V([-1.2,-.1,1.3])),None),F=[V([-.05,.34,.02]),V([.10,-.10,0])],mic=1)
    elif a=='sing2': o.update(crouch=.015,x=.02*s,lean=5,roll=3*s,twist=4*s,nod=6+4*c,H=((V([-.05,.235,1.40]),V([-1.0,-.2,.9])),None),mic=1)
    elif a in('drum','drum2'):
        g=1. if a=='drum' else .42; L=bell(p*2%1,.02,.22); R=bell(p,.02,.16); Q=bell(p,.52,.16)
        o.update(crouch=.20,lean=9+9*D*g,twist=9*s*g,nod=2+34*D*g,H=((V([-.30-.12*(1-Q),.40,1.26+.55*g*(1-Q)]),V([-1.2,-.1,1.1])),(V([.34+.06*(1-L),.42,1.30+.50*g*(1-L)]),V([1.2,-.1,1.1]))),F=[V([-.10,.40,.02]),V([.10,.44,.02])])
    r=np.random.default_rng(w['seed']+50); j=r.uniform(-1,1,(2,3))*V([.03,.03,.03])
    if a in('bang','horns','fist','arms','run','wide'): o['H']=tuple((h+j[i],e) for i,(h,e) in enumerate(o['H']))
    return o
def box(P,c,h,r=.01):
    q=np.abs(P-V(c))-V(h)+r; return np.linalg.norm(np.maximum(q,0),axis=1)+np.minimum(q.max(1),0)-r
def disc(P,c,ax,ra,h):
    d=P-V(c); n=V(ax,float); n/=np.linalg.norm(n); t=d@n; q=np.stack([np.linalg.norm(d-t[:,None]*n,axis=1)-ra,np.abs(t)-h],1); return np.linalg.norm(np.maximum(q,0),axis=1)+np.minimum(q.max(1),0)
AX=V([-.915,.06,.40]); AX/=np.linalg.norm(AX); UPA=np.cross(V([0,1.,0]),AX); UPA/=np.linalg.norm(UPA); FR=np.cross(AX,UPA); MID=V([.13,.185,1.00])
def axe(kind):
    """A guitar as it hangs on somebody: body, neck, head, strap. No maker's shape."""
    n=.60 if kind=='guitar' else .74
    def f(P):
        q=P-MID; u,v,t=q@AX,q@UPA,q@FR; Q=np.stack([u,v,t],1)
        if kind=='guitar':     # two long horns and a cut tail
            d=box(Q,[-.02,0,0],[.15,.105,.019],.018)
            for a,b,ra,rb in(([.08,.09],[.24,.17],.045,.012),([.08,-.09],[.20,-.15],.045,.012),([-.13,.09],[-.25,.155],.05,.018),([-.13,-.09],[-.22,-.15],.05,.018)): d=smin(d,np.maximum(cone(np.stack([u,v,t*0],1),[*a,0],[*b,0],ra,rb),np.abs(t)-.019),.02)
        else:
            d=np.maximum(smin(ell(Q,[-.09,0,0],[.15,.15,.4]),ell(Q,[.09,.01,0],[.12,.125,.4]),.05),np.abs(t)-.020)
            d=smin(d,np.maximum(cone(np.stack([u,v,t*0],1),[.10,.09,0],[.24,.15,0],.04,.016),np.abs(t)-.018),.02)
        d=np.minimum(d,box(Q,[.14+n/2,0,.014],[n/2,.026,.011],.008)); d=np.minimum(d,box(Q,[.14+n+.08,.012,.010],[.085,.040,.009],.008))
        for i in range(3): d=np.minimum(d,disc(Q,[.14+n+.03+.05*i,.062,.008],[0,1,0],.010,.012))
        d=np.minimum(d,box(Q,[-.02,0,.022],[.012,.040,.006],.004)); d=np.minimum(d,box(Q,[.06,0,.022],[.012,.040,.006],.004)); return d
    return f
def strap(P):
    a=MID-AX*.20; b=MID+AX*.24+UPA*.12; d=chain(P,[a,[.17,.02,1.18],[.115,-.115,1.36],[.03,-.09,1.50],[-.09,.03,1.505],[-.17,.115,1.36],b],.012,.012); return d
def kit():
    """The drums, and what they stand on. They stay where they are."""
    def drums(P):
        d=disc(P,[0,.86,.33],[0,1,0],.32,.22); d=np.maximum(d,-disc(P,[0,1.09,.33],[0,1,0],.285,.02))
        for c,ax,r,h in(([-.20,.80,.84],[.05,-.35,1],.165,.115),([.20,.80,.84],[-.05,-.35,1],.175,.125),([.62,.55,.42],[0,-.05,1],.215,.21),([-.36,.42,.66],[0,-.06,1],.185,.075)): d=np.minimum(d,disc(P,c,ax,r,h))
        return d
    def metal(P):
        d=np.full(len(P),9.)
        for c,ax,r in(([-.66,.92,1.36],[.22,.42,1],.245),([.62,.92,1.42],[-.22,.42,1],.255),([-.74,.42,.92],[0,.05,1],.185),([.98,.52,1.22],[-.4,.35,1],.235),([-.74,.42,.945],[0,.05,1],.185)):
            n=V(ax,float); n/=np.linalg.norm(n); q=P-V(c); t=q@n; rr=np.linalg.norm(q-t[:,None]*n,axis=1); d=np.minimum(d,np.maximum(np.abs(t+.05*(rr/r)**2-.03*(rr<.05))-.0045,rr-r))
            d=np.minimum(d,cone(P,c,[c[0]*1.02,c[1]-.02,.05],.008,.012))
            for k in(-1,0,1): d=np.minimum(d,cone(P,[c[0]*1.02,c[1],.24],[c[0]*1.02+.20*k,c[1]+(.16 if k==0 else -.10),.01],.009,.009))
        for x in(-.31,.31):
            d=np.minimum(d,cone(P,[x,.98,.42],[x*1.5,1.10,.0],.011,.011))
        return d
    def skins(P): return np.minimum(disc(P,[0,1.075,.33],[0,1,0],.288,.004),np.minimum(disc(P,[.62,.55,.632],[0,-.05,1],.205,.003),disc(P,[-.36,.415,.737],[0,-.06,1],.175,.003)))
    for n,f,col,h,ro,lo,hi in(('drums',drums,.05,.009,.25,(-.7,.2,0),(.9,1.2,1.12)),('metal',metal,.60,.0062,.30,(-1.1,.1,0),(1.3,1.3,1.62)),('skins',skins,.60,.009,.7,(-.7,.2,0),(.9,1.2,.8))):
        o=mesh(n,f,lo,hi,h if not QUICK else h*1.5); smooth(o,1); m=mat(n,G(col),ro); o.data.materials.append(m)
def make(w,out):
    a=w['arms']; stage=w.get('stage'); full=w.get('full',0); crowd.FALL=V([0,-13.,0]) if a=='surf' else V([0,0,-15.])
    sc,F,body,rig,T,cl,legs,rng=person(w)
    if a=='surf': sc.gravity=(0,-9.81,0)
    hair=Hair(F,w,rng); hatk=w['hair'] if w['hair'] in('cap','bucket') else None
    if hatk: hat(hatk,F,rig)
    toy=[]
    def thing(n,f,lo,hi,h,col,ro=.35):
        o=mesh(n,f,lo,hi,h*(1.6 if QUICK else 1)); smooth(o,1); o.data.materials.append(mat(n,G(col),ro)); return o
    if a[:6]=='guitar' or a[:4]=='bass':
        kd='guitar' if a[0]=='g' else 'bass'; toy=[thing('axe',axe(kd),(-1.05,.05,.7),(.5,.32,1.62),.0065,w.get('axe',.45),.18),thing('strap',strap,(-.35,-.25,.85),(.42,.3,1.62),.008,.03,.8)]
    mic=None
    if a[:4]=='sing':
        mic=thing('mic',lambda P:np.minimum(ell(P,[0,0,0],[.027,.027,.031]),cone(P,[0,0,-.02],[0,0,-.17],.017,.012)),(-.04,-.04,-.2),(.04,.04,.04),.004,.10,.4)
    sticks=[]
    if a[:4]=='drum':
        kit()
        for k in(-1,1): sticks.append(thing('st',lambda P:cone(P,[0,0,-.06],[0,0,.33],.0085,.006),(-.02,-.02,-.08),(.02,.02,.35),.004,.7,.6))
    sc.render.fps=34; pb=rig.pose.bones
    for b in pb: b.rotation_mode='QUATERNION'
    for k,n in((-1,'foL'),(1,'foR')): pb[n].rotation_quaternion=Quaternion(rig.data.bones[n].matrix_local.to_3x3().inverted()@Vector((0,0,1)),math.radians(35*k)); pb[n].keyframe_insert('rotation_quaternion',frame=1) # a straight arm doesn't know which way to bend
    def turn(n,ax,deg): return Quaternion(rig.data.bones[n].matrix_local.to_3x3().inverted()@Vector(ax),math.radians(deg))
    def round_(n,*t):
        """The bone's turn, about where it starts."""
        h=rig.data.bones[n].head_local; Q=Quaternion((1,0,0,0))
        for ax,deg in t: Q=Q@Quaternion(Vector(ax),math.radians(deg))
        return Matrix.Translation(h)@Q.to_matrix().to_4x4()@Matrix.Translation(-h)
    def where(o,mix):
        """The spine and the head as this pose has them, before anything is evaluated."""
        l,ro,tw,nd,hr=(o[k]*mix for k in('lean','roll','twist','nod','hroll')); M=Matrix.Translation(rig.location)@round_('hips',((1,0,0),-l*.4),((0,1,0),ro*.5)); S=M@round_('spine',((1,0,0),-l*.35),((0,0,1),tw*.5)); C=S@round_('chest',((1,0,0),-l*.25),((0,0,1),tw*.5),((0,1,0),-ro*.3))
        return np.array(S),np.array(C@round_('neck',((1,0,0),-nd*.4),((0,1,0),hr*.4))@round_('head',((1,0,0),-nd*.6),((0,1,0),hr*.6),((0,0,1),(w.get('look',0)-o['twist']*.6)*mix)))
    def apply(o,mix):
        z=(o['hop']-o['crouch'])*mix; rig.location=(o['x']*mix,-.03*o['crouch']/.1*mix,z)
        pb['hips'].rotation_quaternion=turn('hips',(1,0,0),-o['lean']*.4*mix)@turn('hips',(0,1,0),o['roll']*.5*mix); pb['spine'].rotation_quaternion=turn('spine',(1,0,0),-o['lean']*.35*mix)@turn('spine',(0,0,1),o['twist']*.5*mix); pb['chest'].rotation_quaternion=turn('chest',(1,0,0),-o['lean']*.25*mix)@turn('chest',(0,0,1),o['twist']*.5*mix)@turn('chest',(0,1,0),-o['roll']*.3*mix)
        pb['neck'].rotation_mode='QUATERNION'; pb['neck'].rotation_quaternion=turn('neck',(1,0,0),-o['nod']*.4*mix)@turn('neck',(0,1,0),o['hroll']*.4*mix)
        pb['head'].rotation_quaternion=turn('head',(1,0,0),-o['nod']*.6*mix)@turn('head',(0,1,0),o['hroll']*.6*mix)@turn('head',(0,0,1),(w.get('look',0)-o['twist']*.6)*mix)
        H=list(o['H'])
        if toy or mic:
            S,M=where(o,mix); at=lambda q:(S@np.append(q,1))[:3]-V([o['x'],0,z])
            if toy: H=[(at(MID+AX*(.47+o['fret'])-UPA*.055+FR*-.045),V([-.48,-.35,.6])),(at(MID+AX*.00+UPA*.045*o['strum']+FR*.03),V([1.0,-.6,1.15]))]
            if mic: m=(M@V([0,.150,1.585,1]))[:3]; H[1]=(m+V([.055,.045,-.215])-V([o['x'],0,z]),V([.42,.0,.4]))
            if a=='sing2': H[0]=(H[1][0]+V([-.105,.0,-.03]),V([-.42,.0,.4]))
        for i,(k,n) in enumerate(((-1,'L'),(1,'R'))):
            h,e=H[i]; h=h+V([o['x'],0,z]); e=e+V([0,0,z]); r=F.W(k); m2=mix; mid=V([k*.45*4*m2*(1-m2),.10*4*m2*(1-m2),0]); T['h'+n].location=r*(1-m2)+h*m2+mid; T['e'+n].location=(F.E(k)+V([0,-.4,0]))*(1-m2)+e*m2
            raise_=min(max((h[2]-z-1.35)/.6,0),1)*m2; pb['clav'+n].rotation_quaternion=turn('clav'+n,(0,-k,0),30*raise_)
            T['f'+n].location=F.A(k)+(V([0,0,o['hop']])+o['F'][i])*mix; T['k'+n].location=F.K(k)+V([0,.6,o['hop']*mix])+o['F'][i]*.5*mix
    yaw=w.get('yaw',0.); cd=bpy.data.cameras.new('c'); cam=bpy.data.objects.new('c',cd); sc.collection.objects.link(cam); sc.camera=cam; cd.type='ORTHO'; k_=1.95 if a[:4]=='drum' else FULL if full or stage else 1.; tall=k_*WIDE*RES[1]/RES[0]; cd.ortho_scale=tall; cam.rotation_euler=(math.radians(90),0,math.radians(yaw))
    y_=math.radians(yaw); base=-.02 if full or stage else LOW; off=w.get('off',0.); cam.location=(4*math.sin(y_)+off*math.cos(y_),-4*math.cos(y_)+off*math.sin(y_),base+tall/2)
    def sun(col,az,el,e,ang):
        az=az-yaw; l=bpy.data.lights.new('s','SUN'); l.energy=e; l.color=col; l.angle=math.radians(ang); o=bpy.data.objects.new('s',l); sc.collection.objects.link(o); d=V([math.sin(math.radians(az))*math.cos(math.radians(el)),math.cos(math.radians(az))*math.cos(math.radians(el)),math.sin(math.radians(el))]); o.rotation_euler=Vector(d).to_track_quat('Z','Y').to_euler()
    if stage: sun((1,0,0),0,24,5.,9); sun((0,1,0),-118,34,3.2,10); sun((0,0,1),122,30,3.2,10)
    else: sun((1,0,0),0,9,5.,7); sun((0,1,0),-62,42,3.4,12); sun((0,0,1),62,42,3.4,12)
    sc.render.engine='CYCLES'; cy=sc.cycles; cy.samples=6 if QUICK else 40; cy.use_denoising=False; cy.max_bounces=4; sc.render.film_transparent=True; sc.view_settings.view_transform='Raw'; sc.render.image_settings.file_format='PNG'; sc.render.image_settings.color_mode='RGBA'; sc.render.image_settings.color_depth='16'; sc.render.resolution_x,sc.render.resolution_y=RES
    per=w.get('per',16); cycles=w.get('cycles',2) if not QUICK else 1; lead=26 if not QUICK else 6; total=lead+per*cycles; sc.frame_end=total+4
    for f in range(1,total+1):
        t=f-1; ph=((t-lead)/per)%1; mix=min(t/(lead-2),1); mix=mix*mix*(3-2*mix); o=pose(w,ph); o.setdefault('strum',0); o.setdefault('fret',0); apply(o,mix)
        rig.keyframe_insert('location',frame=f)
        for b in pb:
            if b.name in('hips','spine','chest','neck','head','clavL','clavR'): b.keyframe_insert('rotation_quaternion',frame=f)
        for e in T.values(): e.keyframe_insert('location',frame=f)
        sc.frame_set(f); R=rig.evaluated_get(bpy.context.evaluated_depsgraph_get()); X=lambda n:np.array(R.matrix_world@R.pose.bones[n].matrix@rig.data.bones[n].matrix_local.inverted()); k=t-(total-per); step=per//8
        if not QUICK or k>=0 and k%4==0: hair.step(X('head'),X('chest'))
        if k>=0 and k%step==0 and (not QUICK or k//step in QUICK):
            for q in toy: q.matrix_world=Matrix(X('spine').tolist())
            if mic: q=(X('head')@V([0,.150,1.585,1]))[:3]; e=V([.05,.10,-.55]); mic.matrix_world=Matrix.Translation(q)@Vector(-e).to_track_quat('Z','Y').to_matrix().to_4x4()
            for (kk,n),q in zip(((-1,'L'),(1,'R')),sticks): hh=(X('ha'+n)@np.append(F.W(kk)+(F.W(kk)-F.E(kk))*.34,1))[:3]; up=(hh[2]-1.06)/.55; e=V([kk*(-.10+.25*up),.80,-.22+.95*up]); q.matrix_world=Matrix.Translation(hh)@Vector(e).to_track_quat('Z','Y').to_matrix().to_4x4()
            bpy.context.view_layer.update(); sc.render.filepath=f'{out}_{k//step:02d}.png'; bpy.ops.render.render(write_still=True)
metal=dict(hairlen=1.42)
ROWS=dict(
 b0=W(41,'long','bang',cloth=G(.05),haircol=.05,fist=1,cycles=4,**metal), b1=W(42,'long','mill',f=1,cloth=G(.09),sleeve=.2,hem=.90,loose=.012,haircol=.12,cycles=4,**metal), b2=W(43,'fade','horns',cloth=G(.06),fist='horns',build=1.08), b3=W(44,'messy','fist',cloth=G(.16),fist=1,sleeve=0.),
 b4=W(45,'pony','arms',f=1,cloth=G(.05),sleeve=.2,hem=.90,loose=.012,haircol=.16,fist='both'), b5=W(46,'long','mill',cloth=G(.04),haircol=.03,build=1.10,cycles=4,**metal), b6=W(47,'cap','mild',cloth=G(.10),loose=.034,build=1.12), b7=W(48,'messy','surf',cloth=G(.24),full=1,yaw=90,per=32,cycles=1),
 p0=W(51,'short','run',cloth=G(.07),fist=1,full=1,yaw=90), p1=W(52,'long','run',f=1,cloth=G(.20),sleeve=.2,hem=.90,loose=.012,haircol=.10,full=1,yaw=90), p2=W(53,'fade','shove',cloth=G(.12),full=1,yaw=90), p3=W(54,'messy','wide',cloth=G(.05),full=1), p4=W(55,'curly','elbows',cloth=G(.15),fist=1,full=1,yaw=180,face=1),
 p5=W(56,'cap','fists',cloth=G(.05),fist=1,full=1,yaw=55), p6=dict(seed=57,hair='short',arms='pogo',skin=G(.34),top='none',build=1.10,full=1,yaw=20,cycles=2), p7=W(58,'long','slam',cloth=G(.06),haircol=.05,build=1.12,full=1,yaw=90,**metal),
 s0=W(61,'messy','sing',cloth=G(.05),sleeve=0.,stage=1,yaw=180,face=1,shout=1.,fist='both'), s1=W(62,'long','guitar',cloth=G(.06),haircol=.05,fist=1,stage=1,yaw=180,face=1,axe=.62,cycles=4,off=.10,**metal), s2=W(63,'long','bass',cloth=G(.03),haircol=.14,fist=1,sleeve=.2,stage=1,yaw=180,face=1,axe=.16,build=1.10,cycles=4,off=.10,**metal), s3=dict(seed=64,hair='messy',arms='drum',skin=G(.34),top='none',fist=1,stage=1,yaw=180,face=1,build=1.08),
 s4=W(61,'messy','sing2',cloth=G(.05),sleeve=0.,stage=1,yaw=180,face=1,shout=.4,fist=1,per=32,cycles=1), s5=W(62,'long','guitar2',cloth=G(.06),haircol=.05,fist=1,stage=1,yaw=180,face=1,axe=.62,per=32,cycles=1,off=.10,**metal), s6=W(63,'long','bass2',cloth=G(.03),haircol=.14,fist=1,sleeve=.2,stage=1,yaw=180,face=1,axe=.16,build=1.10,per=32,cycles=1,off=.10,**metal), s7=dict(seed=64,hair='messy',arms='drum2',skin=G(.34),top='none',fist=1,stage=1,yaw=180,face=1,build=1.08))
if __name__=='__main__':
    A=sys.argv[1:]; O='/tmp/hu/out/g_'
    if A[0]=='-q': QUICK=(0,4); O='/tmp/hu/q/'; A=A[1:]
    os.makedirs(os.path.dirname(O),exist_ok=True)
    for a in A: make(ROWS[a],O+a)
