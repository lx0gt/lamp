"""And more nights: a dark room with the crowd behind the DJ, an orchestra, a lounge, a wedding. Used like nights.py:
`more.py u0 c1 ...` draws rows of eight pictures, `more.py -q u0` rough ones."""
import nights
from nights import *
from nights import tied,solid,plain
_pose,_dress,_held=nights.pose,nights.dress,nights.held
SIT=.44; FEET=[V([-.07,.40,0]),V([.07,.36,0])]
BR=V([-.17,.27,1.515]); FROG=V([.80,.40,-.44]); FROG/=np.linalg.norm(FROG)
def pose(w,p):
    a=w['arms']; D=low(p); s=math.sin(TAU*p); c=math.cos(TAU*p)
    o=dict(hop=0,crouch=0,x=0,lean=0,roll=0,twist=0,nod=0,tuck=0,hroll=0,H=(dn(-1),dn(1)),F=[V([-.05,0,0]),V([.05,0,0])],aim=V([0,0,1.]),aimL=V([0,0,1.]),on=('chest',BR))
    sit=lambda **k: o.update(crouch=SIT,F=FEET,**k)
    if a=='violin':
        u=.33+.20*c; sit(lean=5,roll=3*s,twist=-10+5*s,nod=6,hroll=-13,H=((V([-.37,.40,1.50+.006*math.sin(4*TAU*p)]),V([-.30,.30,.55])),(BR+FROG*u+V([.02,-.04,.02]),V([1.15,-.25,1.25-.25*c]))))
    elif a=='cello':
        u=.5+.5*c; sit(lean=6,roll=3*s,twist=7*s,nod=6+3*s,hroll=5,on=('hips',V([.0,.46,1.03])),H=((V([-.10,.25,1.36-.10*max(0,math.sin(TAU*p*.5))]),V([-1.0,-.1,1.1])),(V([.20+.34*u,.40,1.05]),V([1.1,-.5,1.15]))))
    elif a=='trumpet': sit(lean=1-3*D,roll=2*s,nod=-8+3*D,H=((V([-.035,.25,1.545]),V([-1.0,-.1,1.05])),(V([.030,.30,1.560]),V([1.0,-.1,1.05]))))
    elif a=='timpani':
        q=low(p+.5); o.update(crouch=.02,x=.03*s,lean=10,roll=4*s,twist=10*s,nod=8,F=[V([-.12,0,0]),V([.12,0,0])],H=((V([-.24,.34,1.02+.34*(1-q)]),V([-1.2,-.4,1.1])),(V([.26,.34,1.02+.34*(1-D)]),V([1.2,-.4,1.1]))),aim=V([.05,1.,-.55+1.2*(1-D)]),aimL=V([-.05,1.,-.55+1.2*(1-q)]))
    elif a=='choir': o.update(crouch=.005,x=.012*s,lean=1,roll=2*s,nod=-8+4*c,H=(H_(-1,.11,.31,1.20,1.1,-.3,.9),H_(1,.11,.31,1.20,1.1,-.3,.9)))
    elif a=='conduct':
        R=V([[.20,.30,1.12],[-.02,.28,1.40],[.52,.20,1.46],[.30,.24,1.90]]); k=between(R,p); j=between(R*V([1,1,.96]),p+.02); o.update(crouch=.01+.02*D,x=.03*s,lean=7+5*D,roll=3*s,twist=6*s,nod=2+8*D,H=((j*V([-1,1,1]),V([-1.2,-.2,1.2])),(k,V([1.2,-.2,1.2]))),aim=V([-.25,.75,.65]))
    # the lounge
    elif a=='sax': o.update(crouch=.03+.03*D,x=.04*s,lean=-5+9*D,roll=5*s,twist=10*s,nod=4,F=[V([-.12,.10,0]),V([.12,-.04,0])],H=((V([-.02,.27,1.27]),V([-1.0,-.3,1.0])),(V([.05,.29,1.05]),V([1.05,-.5,.95]))))
    elif a=='bass2': q=low(p*2); o.update(crouch=.03+.02*q,x=.02*s,lean=5,roll=4*s,twist=-6+4*s,nod=4+6*q,hroll=8,F=[V([-.12,-.06,0]),V([.10,.08,0])],H=((V([-.05,.25,1.50-.12*max(0,math.sin(TAU*p*.5))]),V([-1.1,-.2,1.2])),(V([.22+.05*q,.40,1.03-.03*q]),V([1.15,-.5,1.0]))))
    elif a=='croon': o.update(crouch=.01+.015*D,x=.025*s,lean=3,roll=5*s,twist=7*s,nod=-6+3*c,hroll=5*s,F=[V([-.05,.04,0]),V([.07,-.02,0])],H=((V([-.30-.12*(.5-.5*c),.24,1.16+.28*(.5-.5*c)]),V([-1.1,-.4,1.0])),(V([.035,.27,1.44]),V([1.0,-.4,1.0]))))
    elif a=='keys': q=low(p*2); sit(lean=10+4*s,roll=2*s,nod=8+6*q,H=((V([-.17+.05*s,.42,1.20+.035*(1-low(p))]),V([-1.0,-.5,1.0])),(V([.17+.07*c,.42,1.20+.035*(1-low(p+.5))]),V([1.0,-.5,1.0]))))
    elif a=='sitcup': k=.5-.5*c; sit(lean=6,roll=2*s,twist=8,nod=2-10*k,H=((V([-.18,.32,1.18]),V([-1.0,-.4,1.0])),(V([.18-.06*k,.34-.08*k,1.26+.24*k]),V([1.0,-.4,1.0]))))
    elif a=='sit2': sit(lean=8,roll=4*s,twist=-10+4*s,nod=-2,hroll=6*s,H=((V([-.17,.34,1.18]),V([-1.0,-.4,1.0])),(V([.12,.32,1.20]),V([1.0,-.4,1.0]))))
    # behind the DJ
    elif a=='dj':
        q=low(p*2); far=ease(max(0,math.sin(TAU*p-.6))); o.update(crouch=.02+.035*q,x=.04*s,lean=14+4*q,roll=4*s,twist=8*s,nod=10+12*q,F=[V([-.13,.05,0]),V([.13,-.03,0])],H=((V([-.24,.44,1.10+.02*q]),V([-1.2,-.4,1.1])),(V([.22+.10*s,.46,1.11+.03*far]),V([1.2,-.4,1.1]))))
    elif a=='dj2':
        q=low(p*2); o.update(crouch=.02+.035*q,x=.03*s,lean=9+4*q,roll=-5+3*s,twist=8*s,nod=8+12*q,hroll=12,F=[V([-.13,.05,0]),V([.13,-.03,0])],H=((V([-.115,.03,1.66]),V([-1.2,.1,1.2])),(V([.22+.08*s,.46,1.11]),V([1.2,-.4,1.1]))))
    elif a=='pockets': o.update(crouch=.02+.05*D,x=.03*s,lean=5+6*D,roll=5*s,twist=6*s,nod=-6+22*D,H=((V([-.225,.09,.97]),V([-1.3,-.5,1.1])),(V([.225,.09,.97]),V([1.3,-.5,1.1]))))
    elif a=='film': o.update(crouch=.015+.02*D,x=.02*s,lean=2,roll=2*s,nod=-6,H=((V([-.055,.36,1.64+.02*s]),V([-1.0,-.3,1.1])),(V([.055,.36,1.64+.02*s]),V([1.0,-.3,1.1]))))
    elif a=='jack': q=low(p*2); o.update(crouch=.04+.05*q,x=.05*s,lean=12*math.sin(2*TAU*p),roll=6*s,twist=14*s,nod=10*math.sin(2*TAU*p+1),F=[V([-.12,.02,.05*max(s,0)]),V([.12,.02,.05*max(-s,0)])],H=((V([-.26,.26+.08*c,1.30+.08*s]),V([-1.2,-.5,1.0])),(V([.26,.26-.08*c,1.30-.08*s]),V([1.2,-.5,1.0]))))
    # a wedding: arm in arm, and the heel comes down
    elif a in('dabke','dabkel'):
        k=lambda q:ease(max(0,math.sin(TAU*q))); o.update(crouch=.02+.06*low(p*2),hop=.035*abs(s),x=.03*c,lean=3,roll=3*s,nod=-6+6*low(p*2),F=[V([-.09,.03+.22*k(p),.24*k(p)]),V([.09,.03+.20*k(p+.5),.20*k(p+.5)])],H=(H_(-1,.36,.02,1.06,1.2,-.6,1.2),H_(1,.36,.02,1.06,1.2,-.6,1.2)))
        if a=='dabkel': o['H']=(o['H'][0],(V([.30+.05*c,.12,1.98+.05*s]),V([1.2,-.1,1.4]))); o['aim']=V([math.cos(2*TAU*p),.2,math.sin(2*TAU*p)])
    else: return _pose(w,p)
    return o
nights.pose=pose
WOOD=.16
def fiddle(P,c,ax,face,k,neck):
    """An instrument with a waist: `c` its middle, `ax` toward the neck, `face` where its strings are, `k` how big."""
    a=V(ax); a/=np.linalg.norm(a); f=V(face); f=f-a*(f@a); f/=np.linalg.norm(f); l=np.cross(a,f); q=(P-V(c))/k; u,v,t=q@l,q@a,q@f; Z=np.zeros_like(u); E=lambda x,z,rx,rz:np.hypot((u-x)/rx,(v-z)/rz)*min(rx,rz)-min(rx,rz)
    o=smin(smin(E(0,-.30,.36,.30),E(0,.32,.275,.26),.10),E(0,.02,.250,.26),.05); o=-smin(-o,E(.455,.02,.225,.115),.03); o=-smin(-o,E(-.455,.02,.225,.115),.03); d=np.maximum(o,np.abs(t)-.10); d=smin(d,np.maximum(np.maximum(np.abs(u)-.045,np.abs(t-.13)-.035),np.abs(v-.56-neck/2)-neck/2-.05),.02)
    d=np.minimum(d,np.hypot(np.hypot(v-.62-neck,t-.09),u*.8)-.075); d=np.minimum(d,np.maximum(np.maximum(np.abs(u)-.13,np.abs(v+.03)-.010),np.abs(t-.125)-.025)); return d*k
def strings(P,c,ax,face,k,neck):
    """The dark parts on the front of it: the board under the strings, the tailpiece, the two holes."""
    a=V(ax); a/=np.linalg.norm(a); f=V(face); f=f-a*(f@a); f/=np.linalg.norm(f); l=np.cross(a,f); q=(P-V(c))/k; u,v,t=q@l,q@a,q@f
    d=np.maximum(np.maximum(np.abs(u)-.036,np.abs(v-(.22+.60+neck)/2)-(.38+neck)/2),np.abs(t-.150)-.022); d=np.minimum(d,np.maximum(np.maximum(np.abs(u)-.030-.10*np.clip(-v-.20,0,.3),np.abs(v+.36)-.16),np.abs(t-.115)-.022))
    s=np.abs(u); return np.minimum(d,np.maximum(np.maximum(np.abs(s-.165-.028*np.sin(v*22))-.016,np.abs(v+.02)-.115),np.abs(t-.100)-.010))*k
def gold(n,f,lo,hi,h,rig,parts,col=.62): o=solid(n,f,lo,hi,h,col,.22,rig,parts,1); m=o.data.materials[0].node_tree.nodes['Principled BSDF']; m.inputs['Metallic'].default_value=.9; return o
def chair(): plain('chair',lambda P:np.minimum(np.minimum(box(P,[0,-.05,.44],[.21,.20,.018],.01),box(P,[0,-.27,.74],[.19,.012,.13],.01)),np.minimum(np.minimum(np.hypot(np.abs(P[:,0])-.18,P[:,1]+.25)-.011,np.hypot(np.abs(P[:,0])-.18,P[:,1]-.12)-.011+9*(P[:,2]>.44)),99)+9*((P[:,2]<0)|(P[:,2]>.86))),(-.24,-.30,-.01),(.24,.20,.90),.009,.02,.4)
def extra(w,F,rig):
    a=w['arms']
    if w.get('bib'):   # a white shirt under the jacket
        solid('bib',lambda P:np.maximum(np.abs(F.torso(P,.034))-.004,np.maximum(np.abs(P[:,0])-.062*np.clip((P[:,2]-1.10)/.34,0,1),np.maximum(1.10-P[:,2],np.maximum(P[:,2]-1.475,.02-P[:,1])))),(-.1,0,1.08),(.1,.22,1.49),.005,.80,.8,rig,{'chest':ONE},1)
        solid('tie',lambda P:np.minimum(ell(P,[-.022,.103,1.475],[.024,.010,.015]),ell(P,[.022,.103,1.475],[.024,.010,.015])),(-.06,.08,1.45),(.06,.13,1.50),.004,.02,.5,rig,{'chest':ONE},1)
    if w.get('gown'): solid('gown',lambda P:np.maximum(np.minimum(np.abs(cone(P,[0,-.01,1.10],[0,.0,.05],.120,w.get('wide',.27))+.012*np.sin(np.arctan2(P[:,0],P[:,1])*9)*np.clip((1.0-P[:,2])/.6,0,1))-.006,9),np.maximum(P[:,2]-1.10,.03-P[:,2])),(-.36,-.36,.02),(.36,.36,1.13),.011,w['gown'],.55,rig,{'hips':ONE},2)
    if w.get('seat',SIT if a in('violin','cello','trumpet','keys','sitcup','sit2') else 0): chair()
    if w.get('cans'):
        solid('cans',lambda P:np.minimum(np.maximum(np.abs(np.hypot(P[:,0]/.093,(P[:,2]-1.665)/.112)-1)*.093-.007,np.maximum(np.abs(P[:,1])-.014,1.66-P[:,2])),np.minimum(disc(P,[-.092,0,1.640],[1,0,0],.040,.018),disc(P,[.092,0,1.640],[1,0,0],.040,.018))),(-.13,-.06,1.58),(.13,.06,1.80),.005,.03,.3,rig,{'head':ONE},1)
    if w.get('shades'): solid('shades',lambda P:np.minimum(np.minimum(ell(P,[-.034,.100,1.658],[.031,.012,.020]),ell(P,[.034,.100,1.658],[.031,.012,.020])),np.maximum(np.abs(np.abs(P[:,0])-.072)-.004,np.maximum(np.abs(P[:,2]-1.664)-.005,np.abs(P[:,1]-.045)-.055))),(-.09,-.02,1.62),(.09,.13,1.70),.004,.004,.08,rig,{'head':ONE},0)
    if a=='violin': solid('violin',lambda P:fiddle(P,[-.155,.215,1.485],[-.62,.72,.10],[.10,-.05,1],.36,.55),(-.62,.0,1.36),(.08,.62,1.62),.0065,WOOD,.28,rig,{'chest':ONE},1)
    if a=='cello': solid('cello',lambda P:fiddle(P,[0,.44,1.00],[-.05,-.24,1.],[0,1,.24],.68,.75),(-.36,.08,.44),(.36,.68,2.02),.010,WOOD,.28,rig,{'hips':ONE},1); solid('board',lambda P:strings(P,[0,.44,1.00],[-.05,-.24,1.],[0,1,.24],.68,.75),(-.30,.08,.60),(.30,.70,1.92),.0085,.012,.35,rig,{'hips':ONE},0); solid('pin',lambda P:cone(P,[0,.50,.68],[.02,.62,.44],.006,.005),(-.05,.45,.42),(.08,.68,.72),.006,.5,.3,rig,{'hips':ONE},0)
    if a=='bass2': solid('bass',lambda P:fiddle(P,[.13,.42,.86],[-.10,-.13,1.],[0,1,.13],1.00,.62),(-.42,.05,.15),(.62,.72,2.16),.013,WOOD*.8,.30,rig,{'hips':ONE},1); solid('board',lambda P:strings(P,[.13,.42,.86],[-.10,-.13,1.],[0,1,.13],1.00,.62),(-.30,.05,.25),(.56,.72,2.12),.011,.012,.35,rig,{'hips':ONE},0)
    if a=='trumpet': gold('trumpet',lambda P:smin(np.minimum(chain(P,[[0,.125,1.590],[0,.55,1.605]],.0075,.0085),np.minimum(np.abs(np.maximum(np.hypot((P[:,1]-.36)/2.2,P[:,2]-1.565)-.040,np.abs(P[:,0])-.012))-.004,np.maximum(np.maximum(np.abs(np.abs(P[:,1]-.36)-.024)-.010,np.abs(P[:,0])-.010),np.abs(P[:,2]-1.570)-.055))),np.maximum(np.abs(np.hypot(P[:,0],P[:,2]-1.605)-(.010+.055*np.clip((P[:,1]-.50)/.15,0,1)**2.2))-.004,np.abs(P[:,1]-.575)-.075),.01),(-.09,.10,1.48),(.09,.68,1.70),.0055,rig,{'head':ONE})
    if a=='sax': gold('sax',lambda P:np.minimum(smin(chain(P,[[0,.115,1.588],[0,.20,1.600],[0,.255,1.55]],.010,.012),smin(cone(P,[0,.255,1.55],[.03,.27,.98],.016,.036),smin(ell(P,[.035,.315,.93],[.042,.075,.046]),np.maximum(cone(P,[.04,.375,.96],[.045,.44,1.20],.036,.074),-cone(P,[.04,.385,1.02],[.045,.45,1.24],.030,.068)),.03),.02),.02),np.maximum(np.abs(np.hypot(P[:,0]-.045,P[:,1]-.285)-.018)-.004,np.abs((P[:,2]-1.0)%.07-.035)-.010)+9*((P[:,2]<1.0)|(P[:,2]>1.45))),(-.08,.09,.86),(.14,.56,1.63),.0065,rig,{'chest':ONE},.66)
    if a=='choir': solid('folder',lambda P:box(np.stack([P[:,0],P[:,1]*.55+(P[:,2])*.835,P[:,1]*.835-P[:,2]*.55],1),[0,.35*.55+1.27*.835,.35*.835-1.27*.55],[.17,.115,.006],.003),(-.2,.2,1.12),(.2,.52,1.44),.007,.02,.5,rig,{'chest':ONE},0)
    if a=='timpani':
        def bowl(P):
            d=np.full(len(P),9.)
            for x,y,r in((-.27,.66,.27),(.29,.64,.25)): q=P-V([x,y,.72]); n=np.linalg.norm(q,axis=1); d=np.minimum(d,np.maximum(np.abs(n-r)-.008,q[:,2])); d=np.minimum(d,np.maximum(np.abs(np.hypot(q[:,0],q[:,1])-r)-.012,np.abs(q[:,2])-.018)); d=np.minimum(d,np.maximum(np.hypot(q[:,0],q[:,1])-.10,np.abs(P[:,2]-.24)-.22))
            return d
        o=plain('bowls',bowl,(-.58,.35,0),(.58,.95,.76),.011,.34,.25); o.data.materials[0].node_tree.nodes['Principled BSDF'].inputs['Metallic'].default_value=.9
        plain('skins',lambda P:np.minimum(disc(P,[-.27,.66,.735],[0,0,1],.262,.004),disc(P,[.29,.64,.735],[0,0,1],.242,.004)),(-.56,.36,.72),(.56,.95,.75),.009,.72,.6)
    if a=='croon': plain('stand',lambda P:np.minimum(np.minimum(cone(P,[0,.33,.02],[0,.33,1.47],.008,.007),disc(P,[0,.33,.015],[0,0,1],.13,.012)),np.minimum(cone(P,[0,.33,1.47],[0,.235,1.555],.007,.007),ell(P,[0,.215,1.565],[.031,.030,.045]))),(-.15,.17,-.01),(.15,.48,1.63),.0055,.62,.25)
def dress(w,F,rig,legs): _dress(w,F,rig,legs); extra(w,F,rig)
nights.dress=dress
def held(w):
    k=w.get('hold'); bt=lambda P:np.minimum(cone(P,[0,0,-.06],[0,0,.30],.009,.007),ell(P,[0,0,.31],[.024,.024,.028]))
    if k=='bow': n=.66 if w['arms']=='violin' else .62; return [('bow',plain('bow',lambda P:np.minimum(cone(P,[0,.012,-.05],[0,.012,n],.0055,.0040),np.minimum(cone(P,[0,-.006,-.02],[0,-.004,n-.01],.0032,.0032),box(P,[0,.002,.0],[.007,.012,.022],.003))),(-.02,-.025,-.07),(.02,.03,n+.02),.0038,.34,.5))]
    if k=='baton': return [('aim',plain('baton',lambda P:np.minimum(cone(P,[0,0,0],[0,0,.38],.0042,.0026),ell(P,[0,0,-.01],[.011,.011,.022])),(-.02,-.02,-.04),(.02,.02,.40),.0035,.85,.5))]
    if k=='beaters': return [('aim',plain('beatR',bt,(-.03,-.03,-.09),(.03,.03,.35),.005,.62,.6)),('aimL',plain('beatL',bt,(-.03,-.03,-.09),(.03,.03,.35),.005,.62,.6))]
    if k=='beads': return [('aim',plain('beads',lambda P:np.minimum.reduce([ell(P,[.02*math.sin(i*.8),0,.05+.03*i],[.011,.011,.011]) for i in range(8)]),(-.04,-.02,.02),(.04,.02,.30),.004,.8,.4))]
    if k=='phone': return [('up',plain('phone',lambda P:box(P,[-.055,.02,.03],[.078,.006,.038],.004),(-.15,0,-.03),(.05,.04,.09),.004,.02,.2))]
    return _held(w)
nights.held=held
JACK=dict(cloth=G(.030),sleeve=1.74,hem=.80,loose=.020,bend=.6,bib=1); SEAT=dict(per=32,cycles=1); T2=dict(cloth=G(.035),sleeve=.62,loose=.024)
ROWS=dict(
 u0=W2(201,'cap','dj',cans=1,cloth=G(.05),loose=.030,sleeve=.7,per=32,cycles=1,**ST), u1=W2(202,'none','pockets',hat='beanie',cloth=G(.16),**HOOD,**ST), u2=W2(203,'long','sway2',f=1,cloth=G(.05),sleeve=0.,loose=.010,hem=1.02,haircol=.05,per=32,cycles=2,**ST), u3=W2(204,'bucket','cupup',cloth=G(.45),loose=.036,hold='cup',fist=1,**ST),
 u4=W2(205,'pony','jack',f=1,cloth=G(.03),sleeve=1.72,loose=.012,hem=1.04,shades=1,haircol=.18,per=32,cycles=2,**ST), u5=W2(206,'fade','jack',cloth=G(.25),loose=.034,shades=1,build=1.06,per=32,cycles=1,**ST), u6=W2(207,'curly','hust',f=1,cloth=G(.35),hairlen=1.6,sleeve=0.,loose=.012,hem=.98,per=32,cycles=1,**ST), u7=W2(208,'messy','film',cloth=G(.08),loose=.032,hold='phone',per=32,cycles=1,**ST),
 c0=W2(211,'messy','conduct',hold='baton',haircol=.35,fist=1,full=1,per=32,cycles=2,**dict(JACK,bib=0,hem=.72)), c1=W2(212,'short','violin',hold='bow',fist=1,**JACK,**SEAT,**dict(ST,yaw=205)), c2=W2(213,'pony','violin',f=1,hold='bow',fist=1,haircol=.12,cloth=G(.03),sleeve=1.0,loose=.012,**SEAT,**dict(ST,yaw=160)), c3=W2(214,'long','cello',f=1,hold='bow',fist=1,haircol=.06,cloth=G(.04),sleeve=0.,loose=.012,**SEAT,**dict(ST,yaw=168)),
 c4=W2(215,'short','trumpet',fist=1,**JACK,**SEAT,**dict(ST,yaw=200)), c5=W2(216,'short','choir',robe=1,cloth=G(.07),bend=.5,shout=1.,per=32,cycles=1,**ST), c6=W2(217,'long','choir',robe=1,f=1,cloth=G(.07),bend=.5,shout=1.,haircol=.15,per=32,cycles=1,**ST), c7=W2(218,'fade','timpani',hold='beaters',fist=1,**JACK,**ST),
 l0=W2(221,'none','sax',hat='kepka',fist=1,per=32,cycles=1,shades=1,**dict(ST,yaw=205),**dict(JACK,cloth=G(.07))), l1=W2(222,'fade','bass2',per=32,cycles=1,off=-.06,**JACK,**dict(ST,yaw=170)), l2=W2(223,'long','croon',f=1,cloth=G(.40),sleeve=0.,loose=.008,hem=1.0,gown=.40,haircol=.04,hairlen=1.2,per=32,cycles=1,**ST), l3=W2(224,'bucket','keys',per=32,cycles=1,stage=1,yaw=90,off=.18,**JACK),
 l4=W2(225,'fade','sitcup',hold='cup',fist=1,full=1,per=32,cycles=1,**dict(JACK,bib=0)), l5=W2(226,'long','sit2',f=1,full=1,cloth=G(.30),sleeve=0.,loose=.010,haircol=.10,per=32,cycles=1),
 w0=W2(231,'fade','dabkel',hold='beads',fist=1,per=32,cycles=1,**JACK,**ST), w1=W2(232,'short','dabke',fist=1,per=32,cycles=1,**dict(JACK,cloth=G(.10)),**ST), w2=W2(233,'long','dabke',f=1,fist=1,gown=.55,cloth=G(.55),sleeve=0.,loose=.008,hem=1.0,haircol=.05,per=32,cycles=1,**ST), w3=W2(234,'none','clapd',hat='scarf',gh=G(.40),f=1,gown=.35,cloth=G(.35),sleeve=1.72,loose=.012,hem=1.0,per=32,cycles=1,**ST))
if __name__=='__main__':
    A=sys.argv[1:]; O='/tmp/hu/out/n_'
    if A[0]=='-q': nights.QUICK=QUICK=(0,4); O='/tmp/hu/q/n_'; A=A[1:]
    os.makedirs(os.path.dirname(O),exist_ok=True)
    for a in A: nights.make(ROWS[a],O+a)
