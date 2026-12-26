"""The other nights in the rave: a rap crew in a basement, ayyala and yowla on a Gulf night, a disco, a pop group.
`nights.py r0 t1 ...` draws one row of eight pictures each; `nights.py -q r0` a rough one to look at. Where hands are goes
into <row>.json, in metres from between the feet."""
import crowd, gig
from crowd import *
from gig import ease,low,dn,box,disc,FULL
TAU=2*math.pi; QUICK=False
def H_(k,x,y,z,ex=1.1,ey=-.2,ez=1.35): return (V([k*x,y,z]),V([k*ex,ey,ez]))
def between(keys,p):
    """Through these in turn, quick in between and still on them."""
    n=len(keys); q=(p%1)*n; i=int(q)%n; k=ease(min((q-int(q))/.55,1)); a,b=keys[i],keys[(i+1)%n]
    return a+(b-a)*k
def pose(w,p):
    a=w['arms']; D=low(p); s=math.sin(TAU*p); c=math.cos(TAU*p)
    o=dict(hop=0,crouch=0,x=0,lean=0,roll=0,twist=0,nod=0,tuck=0,hroll=0,H=(dn(-1),dn(1)),F=[V([-.05,0,0]),V([.05,0,0])],aim=V([0,0,1.]))
    if a in('mill','flick'): 
        o=gig.pose(dict(w,arms='mill'),p); o['aim']=V([0,0,1.]); o['crouch']*=.5; o['lean']*=.55
        o['H']=(H_(-1,.30,.12,1.02,1.1,-.4,1.1),H_(1,.10,.20,1.28,1.0,-.3,.9))
        if a=='flick': o.update(lean=9,roll=10*s,nod=12+6*c,hroll=44*s,twist=18*s,H=(H_(-1,.12,.20,1.26,1.,-.3,.9),H_(1,.34,.06,1.05,1.1,-.4,1.1)))
        return o
    # rap: down on the beat, loose in the knees
    if a in('wave1','wave2','gunf','cupup','hood','rain','sway2','arms2'):
        o.update(crouch=.015+.060*D,x=.030*s,lean=6+9*D,roll=5*s,twist=7*s,nod=-4+20*D)
        wv=lambda k,x:(V([k*(x-.04*D),.10+.26*D,2.02-.27*D]),V([k*1.2,-.1,1.35]))
        o['H']={'wave1':(H_(-1,.24,.18,1.05),wv(1,.24)),'wave2':(wv(-1,.28),wv(1,.28)),'gunf':(H_(-1,.22,.16,1.02),(V([.23,.12+.10*D,2.05-.07*D]),V([1.2,-.05,1.4]))),'cupup':(H_(-1,.25,.12,1.02),(V([.26+.04*s,.14,1.93+.03*c]),V([1.15,-.1,1.35]))),
           'hood':(H_(-1,.11,.20,1.04,1.1,-.5,1.0),H_(1,.11,.20,1.04,1.1,-.5,1.0)),'rain':(H_(-1,.16,.30,1.74,1.1,-.2,1.2),(V([.05+.22*D,.30+.10*D,1.84-.02*D]),V([1.2,-.1,1.3]))),'sway2':(H_(-1,.30,.10,1.86+.05*s,1.15,-.05,1.4),H_(1,.30,.10,1.90-.05*s,1.15,-.05,1.4)),'arms2':(H_(-1,.09,.25,1.22,1.,-.1,.8),H_(1,.10,.23,1.25,1.,-.1,.8))}[a]
        if a=='sway2': o.update(roll=11*s,x=.05*s,twist=12*s)
    elif a=='rap1':      # the hand says it as well
        q=low(p*2); o.update(crouch=.05+.05*q,x=.05*s,lean=13+8*q,roll=5*s,twist=-14+8*s,nod=2+12*q,mic=1,F=[V([-.12,.30,0]),V([.12,-.12,0])],H=((V([-.36+.06*s,.38-.05*q,1.55-.30*q]),V([-1.2,-.3,1.0])),None))
    elif a=='rap2':
        q=low(p*2); o.update(crouch=.03+.04*q,x=.04*s,lean=8+6*q,roll=-6+4*s,twist=16+6*s,nod=-6+10*q,mic=1,F=[V([-.16,.10,0]),V([.14,.08,0])],H=((V([-.50-.05*q,.30,1.44+.16*s]),V([-1.1,-.5,.9])),None))
    elif a=='hype':
        o.update(crouch=.02+.12*D,hop=.05*max(0,-c),x=.05*s,lean=12+14*D,roll=6*s,twist=10*s,nod=-10+20*D,F=[V([-.12,.05,0]),V([.12,-.05,0])],H=((V([-.38,.22+.14*D,1.94-.34*D]),V([-1.3,-.2,1.1])),(V([.38,.22+.14*D,1.94-.34*D]),V([1.3,-.2,1.1]))))
    elif a=='money':
        o.update(crouch=.04+.03*D,x=.04*s,lean=2,roll=4*s,twist=16*s,nod=-10+6*D,F=[V([-.14,.12,0]),V([.12,-.10,0])],H=((V([-.02+.10*s,.38,1.30+.04*c]),V([-1.1,-.5,.9])),(V([.12+.12*s,.40,1.36+.05*c]),V([1.1,-.5,.9]))),aim=V([.35*s,1.,.75]))
    elif a=='sip': o.update(crouch=.02+.03*D,x=.02*s,lean=3+3*D,roll=3*s,twist=5*s,nod=-4+10*D,H=(H_(-1,.20,.18,1.06),(V([.15,.27,1.50+.03*c]),V([1.05,-.2,1.05]))))
    elif a=='puff': k=.5-.5*c; o.update(crouch=.02+.02*D,x=.02*s,lean=2,roll=2*s,twist=4*s,nod=-6+8*D,H=(H_(-1,.09,.24,1.18,1.,-.1,.8),(V([.10+.10*(1-k),.21+.06*(1-k),1.585-.22*(1-k)]),V([1.0,-.1,1.05]))))
    elif a=='groove': o.update(crouch=.05+.05*D,x=.07*s,lean=8,roll=12*s,twist=18*s,nod=4*c,F=[V([-.10,.04,.05*max(s,0)]),V([.10,.02,.05*max(-s,0)])],H=(H_(-1,.30,.18+.08*s,1.30+.12*s),H_(1,.30,.18-.08*s,1.30-.12*s)))
    elif a=='drib': k=.5+.5*c; o.update(crouch=.10+.02*c,x=.02*s,lean=16,roll=-3,twist=-8,nod=-10,F=[V([-.14,.18,0]),V([.14,-.10,0])],H=(H_(-1,.34,.18,1.18),(V([.30,.30,.86+.20*k]),V([1.1,-.5,1.0]))))
    # the Gulf: upright, a dip of the knees, the head goes with the drum
    elif a in('clap2','cane','hand2','clap3','up2'):
        P=bell(p,.03,.16); o.update(crouch=.010+.035*D,x=.025*s,lean=3+3*D,roll=3*s,twist=4*s,nod=-4+8*D)
        cl=.045+.17*(1-P); o['H']={'clap2':(H_(-1,cl,.18,1.96),H_(1,cl,.18,1.96)),'clap3':(H_(-1,cl+.05,.20,1.86,1.1,-.1,1.2),H_(1,cl+.05,.20,1.86,1.1,-.1,1.2)),'cane':(H_(-1,.22,.10,1.00),(V([.22+.02*s,.20+.08*D,1.86-.12*D]),V([1.1,-.1,1.25]))),'hand2':(H_(-1,.22,.12,1.02),(V([.20+.10*s,.12,2.0]),V([1.1,-.1,1.4]))),'up2':(H_(-1,.28+.03*s,.10,1.94-.08*D),H_(1,.28-.03*s,.10,1.94-.08*D))}[a]
        o['aim']=V([.25*s,.30+.75*D,1.])
    elif a in('calm2','lit2'): o.update(crouch=.010+.008*math.cos(2*TAU*p),x=.035*s,lean=2,roll=3.5*s,twist=4*s,nod=3*math.cos(2*TAU*p)-4); o['H']=(H_(-1,.16,.16,1.0,1.,-.4,1.),H_(1,.16,.17,1.02,1.,-.4,1.)) if a=='calm2' else (dn(-1),(V([.16+.15*s,.15,2.02]),V([.85,-.2,1.45])))
    elif a=='ayyala':    # in line, the stick out in front of him: down with the drum, and up again
        o.update(crouch=.012+.045*D,lean=5+15*D,x=0,nod=-2+20*D,F=[V([0,.10,0]),V([0,-.08,0])],H=((V([-.06,.34-.05*D,1.13]),V([-.9,-.6,1.0])),(V([.12,.42,1.30-.20*D]),V([1.0,-.6,1.0]))),aim=V([0,.55+.65*D,.95-.95*D]))
    elif a=='ayyala2':
        o.update(crouch=.012+.045*D,lean=4+13*D,nod=-2+22*D,F=[V([0,.08,0]),V([0,-.08,0])],H=((V([-.10,-.02,1.05]),V([-.9,-.7,1.0])),(V([.14,.36,1.46-.24*D]),V([1.0,-.6,1.1]))),aim=V([0,-.15+.75*D,1.1-.6*D]))
    elif a=='tar':       # a frame drum, up beside the head
        q=low(p*2); o.update(crouch=.02+.03*D,x=.03*s,lean=4,roll=4*s,twist=6*s,nod=-4+9*q,H=((V([-.20,.30,1.52+.03*s]),V([-1.0,-.4,.95])),(V([-.03+.13*(1-q),.36+.05*(1-q),1.50]),V([1.05,-.3,1.05]))))
    elif a=='ras':       # the big one, hung from the shoulder, hit at both ends
        o.update(crouch=.03+.03*D,x=.03*s,lean=2,roll=3*s,twist=9*s,nod=2+10*D,F=[V([-.08,.06,0]),V([.08,0,0])],H=((V([-.40-.10*(1-low(p+.5)),.26,1.10+.10*(1-low(p+.5))]),V([-1.2,-.5,1.0])),(V([.40+.13*(1-D),.26,1.12+.20*(1-D)]),V([1.2,-.5,1.1]))),aim=V([-.8,.2,.35]))
    elif a=='yowla':     # the rifle goes round in front of him
        o.update(crouch=.05+.03*c,x=.04*s,lean=5,roll=4*s,twist=10*s,nod=-2,F=[V([-.14,.14,0]),V([.12,-.10,0])],H=((V([-.26+.05*c,.22,1.10]),V([-1.1,-.4,1.0])),(V([.13+.05*c,.42,1.40+.06*s]),V([1.05,-.4,1.05]))),aim=V([math.cos(TAU*p),0,math.sin(TAU*p)]))
    elif a=='throw':     # not round and round but once through: spin, spin, down, up it goes, watch it, wait, reach, got it
        i=min(int(p*8+.01),7); K=[dict(crouch=.05,lean=5,nod=-2,L=(-.26,.22,1.10),R=(.16,.40,1.38)),dict(crouch=.06,lean=6,nod=0,L=(-.28,.20,1.12),R=(.10,.42,1.44),twist=8),dict(crouch=.24,lean=24,nod=-6,L=(-.10,.34,.86),R=(.12,.36,.84)),
            dict(crouch=-.02,hop=.03,lean=-6,nod=-26,L=(-.20,.22,1.92),R=(.16,.24,2.04)),dict(crouch=.0,lean=-9,nod=-36,L=(-.38,.14,1.74),R=(.30,.18,1.96)),dict(crouch=.06,lean=-7,nod=-38,L=(-.52,.10,1.36),R=(.50,.12,1.42)),dict(crouch=.04,lean=-6,nod=-34,L=(-.40,.12,1.30),R=(.16,.26,2.02)),dict(crouch=.17,lean=14,nod=4,L=(-.34,.14,1.14),R=(.14,.40,1.42),twist=-8)][i]
        o.update(crouch=K['crouch'],hop=K.get('hop',0),lean=K['lean'],nod=K['nod'],twist=K.get('twist',0),F=[V([-.14,.12,0]),V([.13,-.10,0])],H=((V(K['L']),V([-1.15,-.3,1.1])),(V(K['R']),V([1.15,-.3,1.15]))))
    # disco: two beats to a move
    elif a=='point':
        k=between(V([[.34,.12,2.02],[-.12,.24,.98]]),p); o.update(crouch=.03+.04*low(p*2),x=.06*c,lean=4,roll=-9*c,twist=16*c,nod=-4,F=[V([-.12,.02,0]),V([.12,.02,0])],H=(H_(-1,.27,.04,1.04,1.2,-.4,1.1),(k,V([1.2,-.2,1.2]))))
    elif a=='roll':
        R=lambda q:V([.05*math.cos(TAU*q*2),.30+.09*math.cos(TAU*q*2),1.32+.11*math.sin(TAU*q*2)]); o.update(crouch=.05+.05*low(p*2),x=.06*s,lean=8,roll=8*s,twist=8*s,nod=6*c,H=((R(p)*V([-1,1,1]),V([-1.2,-.1,1.2])),(R(p+.25),V([1.2,-.1,1.2]))))
    elif a=='hust': o.update(crouch=.03+.05*low(p*2),x=.08*s,lean=5,roll=12*s,twist=20*s,nod=4*c,F=[V([-.08,.02,.06*max(s,0)]),V([.08,.02,.06*max(-s,0)])],H=(H_(-1,.34,.10,1.72+.22*s,1.15,-.1,1.3),H_(1,.34,.10,1.72-.22*s,1.15,-.1,1.3)))
    elif a=='clapd': P=max(bell(p,.02,.09),bell(p,.52,.09)); cl=.04+.16*(1-P); o.update(crouch=.02+.05*low(p*2),x=.05*s,lean=5,roll=7*s,twist=8*s,nod=-6,H=(H_(-1,cl,.14,1.98),H_(1,cl,.14,1.98)))
    elif a=='shim': o.update(crouch=.06+.03*c,x=.05*s,lean=10,roll=9*s,twist=26*math.sin(2*TAU*p),nod=-8,H=(H_(-1,.42,.16,1.34,1.2,-.4,1.1),H_(1,.42,.16,1.34,1.2,-.4,1.1)))
    elif a=='stomp':     # knees up, elbows back, finger out
        u=lambda q:max(0,math.sin(TAU*q)); o.update(hop=.05*abs(s),crouch=.09,x=.05*s,lean=14,roll=8*s,twist=22*s,nod=8*c,F=[V([-.10,.10+.14*u(p),.26*u(p)]),V([.10,.10+.14*u(p+.5),.26*u(p+.5)])],H=((V([-.24,.18+.24*u(p+.5),1.22+.22*u(p+.5)]),V([-1.2,-.6,1.0])),(V([.24,.18+.24*u(p),1.22+.22*u(p)]),V([1.2,-.6,1.0]))))
    elif a=='squat':     # heels down, forearms on the knees
        o.update(crouch=.56+.03*D,lean=34+4*D,roll=2*s,nod=-26+16*D,F=[V([-.12,.06,0]),V([.12,.06,0])],H=((V([-.10,.50,.80-.02*D]),V([-.9,-.1,.7])),(V([.14+.05*s,.50,.86+.10*D]),V([.9,-.1,.7]))))
    elif a=='pumps':     # both fists, up and down and across
        q=low(p*2); o.update(crouch=.05+.07*q,x=.07*s,lean=10,roll=9*s,twist=20*s,nod=-6+16*q,F=[V([-.16,.05,.05*max(s,0)]),V([.16,.05,.05*max(-s,0)])],H=((V([-.18+.14*s,.40,1.18+.42*(1-q)]),V([-1.2,-.4,1.0])),(V([.18+.14*s,.40,1.18+.42*(1-q)]),V([1.2,-.4,1.0]))))
    elif a=='kicks':     # down low, one leg out, then the other
        u=lambda q:ease(max(0,math.sin(TAU*q))); o.update(crouch=.44-.06*abs(s),hop=.04*abs(c),lean=6,roll=4*s,nod=-4,F=[V([-.10,.10+.52*u(p),.10*u(p)]),V([.10,.10+.52*u(p+.5),.10*u(p+.5)])],H=(H_(-1,.09,.30,1.22,1.4,.1,1.2),H_(1,.09,.33,1.26,1.4,.1,1.25)))
    elif a=='sides':     # hands chop left, chop right
        k=between(V([[.30,.36,1.34],[-.24,.36,1.50]]),p*2); j=between(V([[-.02,.36,1.52],[-.52,.30,1.30]]),p*2); o.update(crouch=.06+.05*low(p*2),x=.06*c,lean=9,roll=-6*c,twist=18*c,nod=2,F=[V([-.15,.05,.06*max(c,0)]),V([.15,.05,.06*max(-c,0)])],H=((j,V([-1.2,-.4,1.0])),(k,V([1.2,-.4,1.0]))))
    # the group: everyone the same, four counts
    elif a in('danceA','danceB'):
        if a=='danceA': L=V([[-.62,.14,1.72],[-.09,.24,1.32],[.10,.26,1.70],[-.30,.10,1.02]]); R=V([[-.18,.22,1.62],[.09,.24,1.28],[.62,.14,1.76],[.12,.22,2.05]]); X=V([-.10,0.,.10,0.]); TW=V([-26.,0.,26.,-8.]); RO=V([-8.,0.,8.,-5.]); CR=V([.07,.15,.07,.03])
        else: L=V([[-.16,.24,1.52],[-.55,.12,1.40],[-.22,.18,1.98],[-.27,.02,1.03]]); R=V([[.16,.24,1.46],[.55,.12,1.40],[.22,.18,1.98],[.45,.36,1.36]]); X=V([.08,0.,-.08,0.]); TW=V([14.,-6.,-14.,-22.]); RO=V([10.,0.,-10.,6.]); CR=V([.05,.13,.02,.09])
        t=lambda A:between(A,p); o.update(crouch=t(CR),x=t(X),twist=t(TW),roll=t(RO),lean=6,nod=-4,F=[V([-.13,.04,.07*bell(p,.40,.07)]),V([.13,.04,.07*bell(p,.90,.07)])],H=((t(L),V([-1.2,-.3,1.2])),(t(R),V([1.2,-.3,1.2]))))
    r=np.random.default_rng(w['seed']+50); j=r.uniform(-1,1,(2,3))*V([.03,.03,.03])
    if not w.get('stage') and a not in('throw','clap2','clap3','clapd','roll'): o['H']=tuple((h+j[i],e) for i,(h,e) in enumerate(o['H']))
    return o
# ------------------------------------------------------------------ what they wear
def tied(o,rig,parts):
    """Goes with these bones: name -> how much, by where each point is."""
    P=np.array([v.co for v in o.data.vertices]); W={n:np.clip(f(P),0,1) for n,f in parts.items()}; t=sum(W.values())
    for n,x in W.items():
        g=o.vertex_groups.new(name=n); q=np.round(x/np.maximum(t,1e-6),2)
        for v in np.unique(q):
            if v>0: g.add(np.nonzero(q==v)[0].tolist(),float(v),'REPLACE')
    m=o.modifiers.new('r','ARMATURE'); m.object=rig; o.parent=rig; return o
ONE=lambda P:np.ones(len(P)); UPZ=lambda a,b:(lambda P:np.clip((P[:,2]-a)/(b-a),0,1)); DNZ=lambda a,b:(lambda P:1-np.clip((P[:,2]-a)/(b-a),0,1))
def cloth_(o,mass=.22,bend=.25,stiff=14,near=.004,pin=None,damp=1.2):
    c=o.modifiers.new('cloth','CLOTH'); q=c.settings; q.quality=6; q.mass=mass; q.tension_stiffness=q.compression_stiffness=stiff; q.shear_stiffness=stiff*.45; q.bending_stiffness=bend; q.air_damping=damp; q.tension_damping=q.compression_damping=6; q.shear_damping=6
    if pin: q.vertex_group_mass=pin
    k=c.collision_settings; k.collision_quality=3; k.distance_min=near; k.use_self_collision=False
def robe(F,w):
    """One long piece from the shoulders to the ankles."""
    x=w.get('loose',.022); wide=w.get('wide',.225); hem=w.get('low',.09); L=np.linalg.norm(F.E(1)-F.S(1))+np.linalg.norm(F.W(1)-F.E(1)); reach=F.sh+L*w.get('sleeve',.95)
    def f(P): t=smin(F.torso(P,x*.75),cone(P,[0,-.004,1.10],[0,0,hem-.06],.115,wide),.07); t=smin(t,cone(P,[0,-.008,1.46],[0,-.004,1.535],.074,.068),.02); return smin(t,F.arms(P,x*w.get('cuff',.8),False),.05)
    o=mesh('robe',f,(-.95,-.36,hem-.04),(.95,.36,1.62),.0185); cut(o,lambda c: c.z>hem and abs(c.x)<reach and not (math.hypot(c.x*.95,c.y+.006)<.066 and c.z>1.492)); smooth(o,3); o.data.materials.append(mat('robe',w['cloth'],w.get('rough',.85),.3)); cloth_(o,.24,w.get('bend',.5)); return o
def robe2(F,rig,w):
    """The same without real cloth, for somebody who throws his arms about: it goes with him."""
    x=.024; hem=w.get('low',.09); L=np.linalg.norm(F.W(1)-F.S(1))
    def f(P):
        a=np.arctan2(P[:,0],P[:,1]); z=P[:,2]; t=smin(F.torso(P,x*.8),cone(P,[0,-.004,1.10],[0,0,hem-.06],.115,.235),.07); t=smin(t,cone(P,[0,-.008,1.46],[0,-.004,1.535],.074,.068),.02)
        t=t+.007*np.sin(a*13+np.sin(z*5)*1.2)*np.clip((1.05-z)/.6,0,1); t=smin(t,F.arms(P,x*.85,False),.05); t=t+.0045*np.sin(z*38+P[:,0]*22+np.sin(P[:,0]*31)*1.4)*np.sin(P[:,0]*27+P[:,1]*20)
        return np.maximum(np.maximum(t,hem-z),np.maximum(abs(P[:,0])-F.sh-L*.96,-cone(P,[0,-.004,1.52],[0,0,1.75],.060,.085)))
    cut(bpy.data.objects['body'],lambda c: not (.20<c.z<1.36 and abs(c.x)<.21)) # nothing of him pokes through
    o=mesh('robe',f,(-.95,-.36,hem-.02),(.95,.36,1.62),.0115); o.data.materials.append(mat('robe',w['cloth'],w.get('rough',.85),.3)); skin(o,rig,F,26); return o
def ghutra(F,rig,w):
    """A square of cotton, folded, over the head and held by two black rings: long behind and beside the face, open in front."""
    A,S=96,40; Q=[]; pin=[]
    for i in range(A):
        a=TAU*i/A; ox,oy=math.sin(a),-math.cos(a)        # 0: behind
        op=ease((abs((a+math.pi)%TAU-math.pi)-math.radians(118))/math.radians(26)); L=(.70+.06*math.cos(2*a))*(1-op)+.128*op
        for j in range(S):
            d=.012+(L-.012)*j/(S-1); t=min(d/.150,1.)*1.45; P=V([ox*.094*math.sin(t),.002+oy*.114*math.sin(t),1.672+.118*math.cos(t)])
            if d>.150: e=d-.150; q=min(e/.12,1); P=P+V([ox*(.03*q+e*.50),oy*(.03*q+e*.30),-e*.86])
            Q.append(P); 
            if d<.115 or op>.6: pin.append(len(Q)-1)
    fc=[(i*S+j,((i+1)%A)*S+j,((i+1)%A)*S+j+1,i*S+j+1) for i in range(A) for j in range(S-1)]+[tuple(i*S for i in range(A))]
    me=bpy.data.meshes.new('gh'); me.from_pydata([q.tolist() for q in Q],[],fc); me.update(); o=bpy.data.objects.new('gh',me); bpy.context.collection.objects.link(o)
    for p in me.polygons: p.use_smooth=True
    o.data.materials.append(mat('gh',w.get('gh',G(.80)),.9,.3)); g=o.vertex_groups.new(name='head'); g.add(range(len(Q)),1.,'REPLACE'); g=o.vertex_groups.new(name='pin'); g.add(pin,1.,'REPLACE'); m=o.modifiers.new('r','ARMATURE'); m.object=rig; cloth_(o,.24,.08,10,.016,'pin',1.4)
    s=o.modifiers.new('th','SOLIDIFY'); s.thickness=.003
    def rings(P):
        d=np.full(len(P),9.)
        for z,x in((1.722,0.),(1.744,.004)): q=np.hypot(P[:,0]/(.092-x),(P[:,1]+.004)/(.112-x)); d=np.minimum(d,np.hypot((q-1)*.10,P[:,2]-z-.10*(P[:,1]+.004))-.0125)
        return d
    r=mesh('agal',rings,(-.14,-.16,1.66),(.14,.16,1.80),.005); smooth(r,1); r.data.materials.append(mat('agal',G(.015),.7)); tied(r,rig,{'head':ONE}); return o
def solid(n,f,lo,hi,h,col,ro,rig,parts,sm=2):
    o=mesh(n,f,lo,hi,h*(1.4 if QUICK else 1)); smooth(o,sm); o.data.materials.append(mat(n,G(col) if np.isscalar(col) else col,ro,.3 if ro>.7 else 0)); return tied(o,rig,parts)
def wrap(P):         # the same cloth, wound round the head
    d=ell(P,[0,-.004,1.690],[.104,.122,.098]); t=np.arctan2(P[:,0],P[:,1]); d=d-.006*np.sin(P[:,2]*150+t*2.2+np.sin(t*3)*1.2); d=smin(d,ell(P,[.02,-.105,1.60],[.045,.030,.060]),.03); return np.maximum(d,-ell(P,[0,.115,1.615],[.080,.085,.075]))
def scarf(P):        # over the head, round the neck, down on the shoulders
    d=ell(P,[0,-.010,1.668],[.096,.118,.118]); d=smin(d,cone(P,[0,-.018,1.44],[0,-.012,1.60],.108,.088),.05); d=smin(d,ell(P,[0,-.015,1.415],[.185,.120,.055]),.05); d=smin(d,ell(P,[0,-.085,1.30],[.150,.050,.20]),.05)
    d=d-.003*np.sin(P[:,0]*70+P[:,2]*24+np.sin(P[:,2]*17)*1.3); return np.maximum(d,-ell(P,[0,.115,1.632],[.056,.075,.085]))
def hood(P):
    d=ell(P,[0,-.018,1.672],[.112,.136,.128]); d=smin(d,ell(P,[0,-.115,1.60],[.075,.060,.095]),.05); d=smin(d,cone(P,[0,-.020,1.45],[0,-.012,1.56],.110,.098),.04); d=smin(d,ell(P,[0,-.125,1.70],[.040,.050,.085]),.05); d=d-.004*np.sin(P[:,2]*62+np.abs(P[:,0])*55+np.sin(P[:,2]*23)*1.5)*(P[:,1]<.03); return np.maximum(d,-ell(P,[0,.125,1.650],[.078,.110,.108]))
def hoodown(P): d=ell(P,[0,-.115,1.475],[.120,.062,.070]); return smin(d,np.maximum(abs(np.hypot(P[:,0]/.098,(P[:,1]+.02)/.100)-1)*.098-.016,abs(P[:,2]-1.475)-.026),.03)
def beanie(P): d=np.maximum(ell(P,[0,-.004,1.690],[.091,.112,.118]),1.668-P[:,2]); return np.minimum(d,np.maximum(ell(P,[0,-.002,1.684],[.098,.119,.110]),abs(P[:,2]-1.690)-.024))-.0015*np.sin(np.arctan2(P[:,0],P[:,1])*44)
def durag(P): d=np.maximum(ell(P,[0,.002,1.672],[.082,.102,.108]),1.655-P[:,2]-.55*(P[:,1]<0)*(-P[:,1])*.9); return np.minimum(d,chain(P,[[0,-.098,1.625],[.012,-.125,1.54],[.030,-.135,1.40]],.022,.012))
def links(P): return np.minimum(chain(P,[[0,-.080,1.500],[-.090,-.02,1.475],[-.088,.075,1.40],[-.040,.128,1.29],[0,.138,1.255],[.040,.128,1.29],[.088,.075,1.40],[.090,-.02,1.475],[0,-.080,1.500]],.0085,.0085),disc(P,[0,.145,1.222],[0,1,.1],.032,.007))
def flare(F):        # trousers that open at the knee
    return lambda P:np.minimum(cone(P,F.K(-1)+V([0,0,.06]),F.A(-1)+V([0,0,.0]),.062,.118),cone(P,F.K(1)+V([0,0,.06]),F.A(1)+V([0,0,.0]),.062,.118))
def track(F,rig,w):
    """A tracksuit: shiny, zipped up, two stripes down each arm and leg."""
    L=np.linalg.norm(F.W(1)-F.S(1)); col,st=w['track'],w.get('stripe',.8); wr=lambda P:.0045*np.sin(P[:,0]*46+np.sin(P[:,2]*38)*1.6)*np.sin(P[:,2]*41+P[:,1]*30)
    def top(P,x=.030): t=smin(smin(F.torso(P,x*.8),cone(P,[0,-.008,1.46],[0,-.006,1.555],.080,.072),.02),F.arms(P,x*.85,False),.05)+wr(P); return np.maximum(np.maximum(t,np.maximum(abs(P[:,0])-F.sh-L*.97,.965-P[:,2]-.006*np.sin(P[:,0]*60))),-ell(P,[0,0,1.62],[.062,.066,.09]))
    def low_(P,x=.030):     # two legs from the crotch down, or a sheet of cloth hangs between them once they part
        d=np.maximum(np.maximum(smin(F.legs(P,x),F.torso(P,.014),.03)+wr(P[:,[2,1,0]]),P[:,2]-1.0),.075-P[:,2]); return np.maximum(d,-np.maximum(abs(P[:,0])-.013,P[:,2]-.835))
    def bands(P): return np.minimum(abs(P[:,1]-.014),abs(P[:,1]+.014))-.0062
    up=math.radians(12); arm=lambda P:-(P[:,2]-1.43-np.maximum(abs(P[:,0])-F.sh,0)*math.sin(up)/math.cos(up))
    a=mesh('top',top,(-.95,-.26,.78),(.95,.28,1.66),.0105); b=mesh('low',low_,(-.32,-.26,.04),(.32,.26,1.03),.0105)
    s1=mesh('s1',lambda P:np.maximum(np.maximum(top(P,.033),bands(P)),np.maximum(arm(P),F.sh*.8-abs(P[:,0]))),(-.95,-.05,1.36),(.95,.05,1.66),.0060); s2=mesh('s2',lambda P:np.maximum(np.maximum(low_(P,.033),bands(P)),.125-abs(P[:,0])),(-.32,-.05,.05),(.32,.05,.96),.0060)
    for o,c in((a,col),(b,col),(s1,st),(s2,st)): o.data.materials.append(mat('tr',G(c),.42)); skin(o,rig,F,10)
def mask(P): return np.maximum(np.maximum(smin(ell(P,[0,.004,1.655],[.080,.101,.100]),ell(P,[0,.040,1.598],[.062,.070,.066]),.035),P[:,2]-1.628),1.545-P[:,2])
def bala(P): return np.maximum(smin(smin(ell(P,[0,.002,1.667],[.081,.101,.106]),ell(P,[0,.036,1.60],[.062,.069,.068]),.035),cone(P,[0,-.010,1.46],[0,0,1.58],.068,.060),.03),-ell(P,[0,.112,1.660],[.052,.052,.016]))
def kepka(P): return np.minimum(np.maximum(ell(P,[0,.012,1.708],[.108,.128,.058]),1.690-P[:,2]),np.maximum(ell(P,[0,.105,1.694],[.072,.062,.012]),-P[:,1]))
def ushanka(P):
    d=np.maximum(ell(P,[0,0,1.712],[.112,.132,.092]),1.690-P[:,2]); d=np.minimum(d,ell(P,[0,.098,1.735],[.082,.030,.045]))
    for k in(-1,1): d=smin(d,ell(P,[k*.100,-.01,1.640],[.026,.055,.080]),.02)
    return d-.004*np.sin(P[:,0]*190)*np.sin(P[:,2]*170)*np.sin(P[:,1]*180)
def skirt(P): return np.maximum(cone(P,[0,-.01,1.06],[0,0,.74],.115,.215),.72-P[:,2])
def dress(w,F,rig,legs):
    hd={'chest':DNZ(1.47,1.58),'head':UPZ(1.47,1.58)}; k=w.get('hat'); cl=w.get('cloth',G(.1))
    if w.get('robe'): bpy.data.objects.remove(legs); robe2(F,rig,w) if w.get('stiff') else robe(F,w)
    if k=='ghutra': ghutra(F,rig,w)
    if k=='wrap': solid('wrap',wrap,(-.16,-.22,1.34),(.16,.18,1.84),.006,.72,.9,rig,{'head':UPZ(1.36,1.62),'chest':DNZ(1.36,1.62)})
    if k=='scarf': solid('scarf',scarf,(-.24,-.22,1.06),(.24,.17,1.82),.008,w.get('gh',.035),.8,rig,{'chest':DNZ(1.42,1.60),'head':UPZ(1.42,1.60)},3)
    if k=='hood': solid('hood',hood,(-.17,-.22,1.36),(.17,.18,1.84),.007,cl,.9,rig,hd,3)
    if k=='beanie': solid('beanie',beanie,(-.13,-.15,1.62),(.13,.15,1.84),.006,w.get('gh',.12),.95,rig,{'head':ONE},1)
    if k=='durag': solid('durag',durag,(-.12,-.18,1.36),(.12,.13,1.80),.006,.30,.35,rig,{'head':ONE},2)
    if w.get('track') is not None: bpy.data.objects.remove(legs); track(F,rig,w)
    if w.get('mask'): solid('mask',mask,(-.1,-.02,1.52),(.1,.13,1.65),.0055,w['mask'],.8,rig,{'head':ONE},2)
    for n,f,c in(('bala',bala,.05),('kepka',kepka,.10),('ushanka',ushanka,.16)):
        if k==n: solid(n,f,(-.16,-.17,1.40),(.16,.19,1.84),.006,c,.9,rig,{'head':UPZ(1.45,1.56),'chest':DNZ(1.45,1.56)},2)
    if w.get('down'): solid('hoodd',hoodown,(-.2,-.22,1.36),(.2,.14,1.60),.008,cl,.9,rig,{'chest':ONE},3)
    if w.get('chain'): solid('chain',links,(-.12,-.12,1.16),(.12,.18,1.54),.0045,.85,.18,rig,{'chest':ONE},0)
    if w.get('flare'): o=solid('flare',flare(F),(-.3,-.2,.03),(.3,.2,.60),.010,w['flare'],.8,rig,{'shL':lambda P:P[:,0]<0,'shR':lambda P:P[:,0]>=0},2)
    if w.get('skirt'): solid('skirt',skirt,(-.28,-.26,.70),(.28,.26,1.12),.010,w['skirt'],.5,rig,{'hips':UPZ(.60,1.0),'thL':lambda P:(P[:,0]<0)*np.clip((1.0-P[:,2])/.4,0,1)*.5,'thR':lambda P:(P[:,0]>=0)*np.clip((1.0-P[:,2])/.4,0,1)*.5},2)
def plain(n,f,lo,hi,h,col,ro=.5):
    o=mesh(n,f,lo,hi,h*(1.5 if QUICK else 1)); smooth(o,1); o.data.materials.append(mat(n,G(col),ro)); return o
def cups(P): z=P[:,2]; r=.031+.075*(z+.055); d=np.maximum(np.hypot(P[:,0],P[:,1])-r,abs(z)-.058); d=np.maximum(d,-np.maximum(np.hypot(P[:,0],P[:,1])-r+.004,.045-z)); return np.minimum(d,np.maximum(np.hypot(P[:,0],P[:,1])-r-.0025,abs(z+.022)-.036))
def rifle(P):        # a wooden one, for dancing: it only looks like one from far away
    d=smin(cone(P,[0,-.02,-.50],[0,.005,-.24],.036,.022),cone(P,[0,.0,-.26],[0,0,.20],.021,.017),.02); d=np.minimum(d,cone(P,[0,.012,.05],[0,.012,.66],.0105,.009))
    for z in(.02,.18,.34): d=np.minimum(d,np.maximum(np.hypot(P[:,0],P[:,1]-.006)-.026,abs(P[:,2]-z)-.012))
    return d
def held(w):
    a=w['arms']; k=w.get('hold'); T=[]
    if k=='mic': T.append(('mic',plain('mic',lambda P:np.minimum(ell(P,[0,0,0],[.027,.027,.031]),cone(P,[0,0,-.02],[0,0,-.17],.017,.012)),(-.04,-.04,-.2),(.04,.04,.04),.004,.10,.4)))
    if k=='cup': T.append(('up',plain('cup',cups,(-.06,-.06,-.07),(.06,.06,.07),.0035,.80,.45)))
    if k=='cane': T.append(('aim',plain('cane',lambda P:cone(P,[0,0,-.12],[0,0,.80],.0085,.0070),(-.02,-.02,-.15),(.02,.02,.83),.0045,.45,.5)))
    if k=='beater': T.append(('aim',plain('beater',lambda P:np.minimum(cone(P,[0,0,-.06],[0,0,.30],.010,.008),ell(P,[0,0,.31],[.022,.022,.026])),(-.03,-.03,-.09),(.03,.03,.35),.005,.55,.6)))
    if k=='rifle': T.append(('aim',plain('rifle',rifle,(-.05,-.07,-.55),(.05,.05,.68),.0055,.42,.35)))
    if k=='gun': T.append(('aim',plain('gun',lambda P:np.minimum(np.minimum(box(P,[0,0,.10],[.040,.060,.120],.01),box(P,[0,-.095,.02],[.018,.055,.026],.008)),box(P,[0,.02,.225],[.046,.030,.010],.004)),(-.07,-.17,-.06),(.07,.09,.26),.005,.60,.3)))
    if k=='smoke': T.append(('smoke',plain('cig',lambda P:cone(P,[0,0,0],[0,0,.085],.0048,.0045),(-.01,-.01,-.01),(.01,.01,.095),.0018,.85,.8)))
    return T
def make(w,out):
    a=w['arms']; stage=w.get('stage'); full=w.get('full',0); crowd.FALL=V([0,0,-15.]); gig.QUICK=QUICK
    if w.get('robe') or w.get('track') is not None: w=dict(w,top='none')
    sc,F,body,rig,T,cl,legs,rng=person(w); dress(w,F,rig,legs); hair=None if w['hair']=='none' else Hair(F,w,rng)
    if w['hair'] in('cap','bucket'): hat(w['hair'],F,rig)
    toys=held(w); worn=[]
    if a=='tar': worn.append(('foL',plain('tar',lambda P:np.minimum(np.maximum(abs(np.hypot(P[:,0],P[:,2])-.205)-.006,abs(P[:,1])-.030),np.maximum(np.hypot(P[:,0],P[:,2])-.205,abs(P[:,1]-.026)-.002)),(-.23,-.05,-.23),(.23,.05,.23),.006,.62,.7)))
    if a=='ras':
        solid('ras',lambda P:np.minimum(disc(P,[0,.27,1.02],[1,0,0],.185,.27),np.minimum(disc(P,[-.275,.27,1.02],[1,0,0],.196,.012),disc(P,[.275,.27,1.02],[1,0,0],.196,.012))),(-.32,.05,.80),(.32,.50,1.24),.009,.30,.6,rig,{'spine':ONE},1); solid('strap',lambda P:chain(P,[[-.20,.27,1.16],[-.05,.17,1.34],[.09,.02,1.50],[.06,-.13,1.36],[-.08,-.13,1.16],[-.22,.05,1.08]],.014,.014),(-.3,-.2,1.0),(.2,.35,1.6),.008,.12,.8,rig,{'chest':ONE},1)
    sc.render.fps=34; pb=rig.pose.bones; mic=any(k=='mic' for k,_ in toys)
    for b in pb: b.rotation_mode='QUATERNION'
    for k,n in((-1,'foL'),(1,'foR')): pb[n].rotation_quaternion=Quaternion(rig.data.bones[n].matrix_local.to_3x3().inverted()@Vector((0,0,1)),math.radians(35*k)); pb[n].keyframe_insert('rotation_quaternion',frame=1)
    def turn(n,ax,deg): return Quaternion(rig.data.bones[n].matrix_local.to_3x3().inverted()@Vector(ax),math.radians(deg))
    def round_(n,*t):
        h=rig.data.bones[n].head_local; Q=Quaternion((1,0,0,0))
        for ax,deg in t: Q=Q@Quaternion(Vector(ax),math.radians(deg))
        return Matrix.Translation(h)@Q.to_matrix().to_4x4()@Matrix.Translation(-h)
    def where(o,mix):
        l,ro,tw,nd,hr=(o[k]*mix for k in('lean','roll','twist','nod','hroll')); M=Matrix.Translation(rig.location)@round_('hips',((1,0,0),-l*.4),((0,1,0),ro*.5)); S=M@round_('spine',((1,0,0),-l*.35),((0,0,1),tw*.5)); C=S@round_('chest',((1,0,0),-l*.25),((0,0,1),tw*.5),((0,1,0),-ro*.3))
        return np.array(C@round_('neck',((1,0,0),-nd*.4),((0,1,0),hr*.4))@round_('head',((1,0,0),-nd*.6),((0,1,0),hr*.6),((0,0,1),(w.get('look',0)-o['twist']*.6)*mix)))
    def apply(o,mix):
        z=(o['hop']-o['crouch'])*mix; rig.location=(o['x']*mix,-.03*o['crouch']/.1*mix,z)
        pb['hips'].rotation_quaternion=turn('hips',(1,0,0),-o['lean']*.4*mix)@turn('hips',(0,1,0),o['roll']*.5*mix); pb['spine'].rotation_quaternion=turn('spine',(1,0,0),-o['lean']*.35*mix)@turn('spine',(0,0,1),o['twist']*.5*mix); pb['chest'].rotation_quaternion=turn('chest',(1,0,0),-o['lean']*.25*mix)@turn('chest',(0,0,1),o['twist']*.5*mix)@turn('chest',(0,1,0),-o['roll']*.3*mix)
        pb['neck'].rotation_quaternion=turn('neck',(1,0,0),-o['nod']*.4*mix)@turn('neck',(0,1,0),o['hroll']*.4*mix); pb['head'].rotation_quaternion=turn('head',(1,0,0),-o['nod']*.6*mix)@turn('head',(0,1,0),o['hroll']*.6*mix)@turn('head',(0,0,1),(w.get('look',0)-o['twist']*.6)*mix)
        H=list(o['H'])
        if mic: M=where(o,mix); m=(M@V([0,.150,1.585,1]))[:3]; H[1]=(m+V([.055,.045,-.115])-V([o['x'],0,z]),V([.55,.0,.6]))
        for i,(k,n) in enumerate(((-1,'L'),(1,'R'))):
            h,e=H[i]; h=h+V([o['x'],0,z]); e=e+V([0,0,z]); r=F.W(k); mid=V([k*.45*4*mix*(1-mix),.10*4*mix*(1-mix),0]); T['h'+n].location=r*(1-mix)+h*mix+mid; T['e'+n].location=(F.E(k)+V([0,-.4,0]))*(1-mix)+e*mix
            raise_=min(max((h[2]-z-1.35)/.6,0),1)*mix; pb['clav'+n].rotation_quaternion=turn('clav'+n,(0,-k,0),30*raise_)
            T['f'+n].location=F.A(k)+(V([0,0,o['hop']])+o['F'][i])*mix; T['k'+n].location=F.K(k)+V([0,.6,o['hop']*mix])+o['F'][i]*.5*mix
    yaw=w.get('yaw',0.); cd=bpy.data.cameras.new('c'); cam=bpy.data.objects.new('c',cd); sc.collection.objects.link(cam); sc.camera=cam; cd.type='ORTHO'; k_=FULL if full or stage else 1.; tall=k_*WIDE*RES[1]/RES[0]; cd.ortho_scale=tall; cam.rotation_euler=(math.radians(90),0,math.radians(yaw))
    y_=math.radians(yaw); base=-.02 if full or stage else LOW; off=w.get('off',0.); cam.location=(4*math.sin(y_)+off*math.cos(y_),-4*math.cos(y_)+off*math.sin(y_),base+tall/2)
    def sun(col,az,el,e,ang):
        az=az-yaw; l=bpy.data.lights.new('s','SUN'); l.energy=e; l.color=col; l.angle=math.radians(ang); o=bpy.data.objects.new('s',l); sc.collection.objects.link(o); d=V([math.sin(math.radians(az))*math.cos(math.radians(el)),math.cos(math.radians(az))*math.cos(math.radians(el)),math.sin(math.radians(el))]); o.rotation_euler=Vector(d).to_track_quat('Z','Y').to_euler()
    if stage or a=='throw': sun((1,0,0),0,24,5.,9); sun((0,1,0),-118,34,3.2,10); sun((0,0,1),122,30,3.2,10)
    elif w.get('robe'): sun((1,0,0),0,9,5.,7); sun((0,1,0),-112,40,2.6,14); sun((0,0,1),112,40,2.6,14) # white shows from behind as well
    else: sun((1,0,0),0,9,5.,7); sun((0,1,0),-62,42,3.4,12); sun((0,0,1),62,42,3.4,12)
    sc.render.engine='CYCLES'; cy=sc.cycles; cy.samples=6 if QUICK else 28; cy.use_denoising=False; cy.max_bounces=4; sc.render.film_transparent=True; sc.view_settings.view_transform='Raw'; sc.render.image_settings.file_format='PNG'; sc.render.image_settings.color_mode='RGBA'; sc.render.image_settings.color_depth='16'; sc.render.resolution_x,sc.render.resolution_y=RES
    per=w.get('per',16); long_=hair is not None and hair.long; cycles=w.get('cycles',2) if not QUICK else 1; lead=(22 if w.get('robe') or long_ else 18) if not QUICK else 10; total=lead+per*cycles; sc.frame_end=total+4; hands={}
    for f in range(1,total+1):
        t=f-1; ph=((t-lead)/per)%1; mix=min(t/(lead-2),1); mix=mix*mix*(3-2*mix); o=pose(w,ph); apply(o,mix)
        rig.keyframe_insert('location',frame=f)
        for b in pb:
            if b.name in('hips','spine','chest','neck','head','clavL','clavR'): b.keyframe_insert('rotation_quaternion',frame=f)
        for e in T.values(): e.keyframe_insert('location',frame=f)
        sc.frame_set(f); R=rig.evaluated_get(bpy.context.evaluated_depsgraph_get()); X=lambda n:np.array(R.matrix_world@R.pose.bones[n].matrix@rig.data.bones[n].matrix_local.inverted()); k=t-(total-per); step=per//8
        if hair and (not QUICK or long_ or k>=0 and k%4==0): hair.step(X('head'),X('chest'))
        if k>=0 and k%step==0 and (not QUICK or k//step in QUICK):
            palm=lambda kk,n,far=.08:(X('ha'+n)@np.append(F.W(kk)+(F.W(kk)-F.E(kk))*far/.255+V([0,0,-.022]),1))[:3]
            r=palm(1,'R'); l=palm(-1,'L'); right=V([math.cos(y_),math.sin(y_)]); hands[k//step]=[round(float(v),3) for q in(l,r) for v in(q[:2]@right-off,q[2])]
            to=lambda e:Vector(V(e).tolist()).to_track_quat('Z','Y').to_matrix().to_4x4()
            for kd,q in toys:
                if kd=='mic': m=(X('head')@V([0,.150,1.585,1]))[:3]; q.matrix_world=Matrix.Translation(m)@to(m-r)
                elif kd=='up': q.matrix_world=Matrix.Translation(r+V([0,.0,.03]))@to([.05,.05,1])
                elif kd=='aim': q.matrix_world=Matrix.Translation(r)@to(o['aim'])
                elif kd=='aimL': q.matrix_world=Matrix.Translation(l)@to(o['aimL'])
                elif kd=='bow': m=(X(o['on'][0])@np.append(V(o['on'][1]),1))[:3]; q.matrix_world=Matrix.Translation(r)@to(m-r)
                elif kd=='smoke': q.matrix_world=Matrix.Translation(r+(X('haR')@V([1,0,0,0]))[:3]*.05)@to([-.25,1,.25])
            for n,q in worn: q.matrix_world=Matrix.Translation(l+V([.10,.03,.12]))@Matrix.Rotation(math.radians(14),4,'Y')@Matrix.Rotation(math.radians(-12),4,'Z')
            bpy.context.view_layer.update(); sc.render.filepath=f'{out}_{k//step:02d}.png'; bpy.ops.render.render(write_still=True)
    json.dump(hands,open(out+'.json','w'))
W2=lambda seed,hair,arms,**k:W(seed,hair,arms,**k)
HOOD=dict(sleeve=1.76,loose=.036,hem=.80); KAN=dict(robe=1,cloth=G(.78),bend=.6); ABA=dict(robe=1,f=1,cloth=G(.030),loose=.034,wide=.27,cuff=1.0,hat='scarf',rough=.7,bend=.3); ST=dict(stage=1,yaw=180,face=1)
ROWS=dict(
 r0=W2(71,'none','wave1',cloth=G(.10),hat='hood',**HOOD), r1=W2(72,'cap','wave2',cloth=G(.42),loose=.034,build=1.06), r2=W2(73,'none','gunf',cloth=G(.06),hat='beanie',fist='gun',**HOOD), r3=W2(74,'long','sway2',f=1,cloth=G(.16),sleeve=.22,hem=.90,loose=.012,haircol=.05,per=32,cycles=2),
 r4=W2(75,'none','cupup',cloth=G(.34),hat='durag',loose=.034,hold='cup',fist=1), r5=W2(76,'none','hood',cloth=G(.05),hat='hood',build=1.12,**HOOD), r6=W2(77,'fade','rain',cloth=G(.24),loose=.030,chain=1), r7=W2(78,'curly','arms2',cloth=G(.12),down=1,hairlen=1.2,**HOOD),
 t0=W2(81,'fade','rap1',cloth=G(.07),down=1,chain=1,hold='mic',shout=.9,**HOOD,**ST), t1=W2(82,'none','rap2',cloth=G(.62),sleeve=0.,hem=.86,loose=.020,hat='beanie',chain=1,hold='mic',shout=.8,build=1.05,**dict(ST,yaw=205)), t2=W2(83,'cap','hype',cloth=G(.30),loose=.036,shout=1.,build=1.08,**ST), t3=W2(84,'none','money',cloth=G(.05),hat='hood',hold='gun',fist=1,chain=1,**HOOD,**ST),
 t4=W2(85,'bucket','sip',cloth=G(.20),loose=.034,chain=1,hold='cup',fist=1,per=32,cycles=1,build=1.14,**ST), t5=W2(86,'none','puff',cloth=G(.12),hat='durag',hold='smoke',per=32,cycles=1,**HOOD,**dict(ST,yaw=165)), t6=W2(87,'long','groove',f=1,cloth=G(.40),sleeve=1.72,loose=.030,hem=1.0,haircol=.03,hairlen=1.35,cycles=3,**ST), t7=W2(88,'short','drib',cloth=G(.55),sleeve=0.,hem=.80,loose=.030,build=1.04,**ST),
 g0=W2(91,'none','clap2',hat='ghutra',**KAN), g1=W2(92,'none','cane',hat='ghutra',gh=G(.42),hold='cane',fist=1,**KAN), g2=W2(93,'none','clap3',**ABA), g3=W2(94,'none','hand2',hat='wrap',**dict(KAN,cloth=G(.60))), g4=W2(95,'fade','up2',**KAN), g5=W2(96,'none','lit2',hat='ghutra',per=32,cycles=1,fist=1,**KAN), g6=W2(97,'none','lit2',per=32,cycles=1,fist=1,**ABA), g7=W2(98,'none','calm2',hat='ghutra',per=32,cycles=1,**KAN),
 a0=W2(101,'none','ayyala',hat='ghutra',hold='cane',fist=1,stage=1,yaw=90,off=.12,**KAN), a1=W2(102,'none','ayyala2',hat='wrap',hold='cane',fist=1,stage=1,yaw=90,off=.12,**KAN), a2=W2(103,'none','tar',hat='wrap',**KAN,**ST), a3=W2(104,'none','ras',hat='ghutra',hold='beater',fist=1,**KAN,**ST),
 a4=W2(105,'long','mill',robe=1,f=1,cloth=G(.50),wide=.29,loose=.05,cuff=1.1,bend=.2,haircol=.03,hairlen=1.45,per=32,cycles=2,**ST), a5=W2(106,'long','flick',robe=1,f=1,cloth=G(.42),wide=.29,loose=.05,cuff=1.1,bend=.2,haircol=.03,hairlen=1.45,per=32,cycles=2,**ST), a6=W2(107,'none','yowla',hat='wrap',hold='rifle',fist=1,per=16,**KAN,**ST), a7=W2(108,'none','throw',hat='wrap',per=64,cycles=1,full=1,yaw=165,face=1,stiff=1,**KAN),
 d0=W2(111,'curly','point',cloth=G(.45),hairlen=1.5,sleeve=1.72,loose=.014,fist='point',per=32,cycles=1,flare=.3), d1=W2(112,'curly','roll',f=1,cloth=G(.30),hairlen=1.8,sleeve=0.,loose=.012,per=32,cycles=1), d2=W2(113,'long','clapd',f=1,cloth=G(.55),sleeve=.2,loose=.012,haircol=.12,per=32,cycles=1), d3=W2(114,'short','hust',cloth=G(.25),sleeve=1.72,loose=.016,per=32,cycles=1), d4=W2(115,'pony','hust',f=1,cloth=G(.60),sleeve=0.,loose=.012,haircol=.2,per=32,cycles=1),
 d5=W2(116,'curly','point',cloth=G(.80),hairlen=1.5,sleeve=1.76,loose=.014,fist='point',flare=.8,per=32,cycles=1,**ST), d6=W2(117,'curly','hust',f=1,cloth=G(.60),hairlen=1.9,sleeve=0.,loose=.010,skirt=.6,per=32,cycles=1,**ST), d7=W2(118,'long','shim',f=1,cloth=G(.75),haircol=.10,sleeve=1.76,loose=.016,flare=.7,per=32,cycles=1,**ST),
 h0=W2(131,'none','stomp',track=.05,hat='kepka',fist='point',**ST), h1=W2(132,'none','squat',track=.30,stripe=.03,hat='ushanka',**ST), h2=W2(133,'none','pumps',track=.55,stripe=.04,hat='bala',fist=1,**ST), h3=W2(134,'fade','kicks',track=.08,mask=.75,build=1.05,**ST), h4=W2(135,'pony','sides',f=1,track=.42,stripe=.85,mask=.08,**ST),
 k0=W2(121,'short','danceA',cloth=G(.55),sleeve=1.72,loose=.026,per=32,cycles=1,**ST), k1=W2(122,'long','danceA',f=1,cloth=G(.35),sleeve=1.72,loose=.018,hem=1.02,skirt=.3,haircol=.30,per=32,cycles=1,**ST), k2=W2(123,'messy','danceA',cloth=G(.12),sleeve=1.72,loose=.030,haircol=.45,per=32,cycles=1,**ST), k3=W2(124,'pony','danceA',f=1,cloth=G(.70),sleeve=0.,loose=.012,hem=1.02,haircol=.06,per=32,cycles=1,**ST),
 k4=W2(121,'short','danceB',cloth=G(.55),sleeve=1.72,loose=.026,per=32,cycles=1,**ST), k5=W2(122,'long','danceB',f=1,cloth=G(.35),sleeve=1.72,loose=.018,hem=1.02,skirt=.3,haircol=.30,per=32,cycles=1,**ST), k6=W2(123,'messy','danceB',cloth=G(.12),sleeve=1.72,loose=.030,haircol=.45,per=32,cycles=1,**ST), k7=W2(124,'pony','danceB',f=1,cloth=G(.70),sleeve=0.,loose=.012,hem=1.02,haircol=.06,per=32,cycles=1,**ST))
if __name__=='__main__':
    A=sys.argv[1:]; O='/tmp/hu/out/n_'
    if A[0]=='-q': QUICK=(0,4); O='/tmp/hu/q/n_'; A=A[1:]
    os.makedirs(os.path.dirname(O),exist_ok=True)
    for a in A: make(ROWS[a],O+a)
