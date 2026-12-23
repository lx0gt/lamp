"""What the big screen at the show plays: strange empty places. Each comes out as a picture and how far everything in it is."""
import bpy, math, random, sys, numpy as np
from mathutils import Vector
W,H=1024,480
def fresh(world=(.5,.5,.5),power=1.,mist=40.):
    bpy.ops.wm.read_factory_settings(use_empty=True); s=bpy.context.scene
    s.render.engine='CYCLES'; s.cycles.samples=56; s.cycles.use_denoising=True; s.cycles.max_bounces=6
    s.render.resolution_x,s.render.resolution_y=W,H; s.view_settings.view_transform='AgX'
    w=bpy.data.worlds.new('w'); s.world=w; w.use_nodes=True; w.mist_settings.start=0; w.mist_settings.depth=mist; w.mist_settings.falloff='LINEAR'
    b=w.node_tree.nodes['Background']; b.inputs[0].default_value=(*world,1); b.inputs[1].default_value=power
    return s,w
def mat(name,col=(.8,.8,.8),rough=.6,metal=0,emit=None,power=1.):
    m=bpy.data.materials.new(name); m.use_nodes=True; p=m.node_tree.nodes['Principled BSDF']
    p.inputs['Base Color'].default_value=(*col,1); p.inputs['Roughness'].default_value=rough; p.inputs['Metallic'].default_value=metal
    if emit: p.inputs['Emission Color'].default_value=(*emit,1); p.inputs['Emission Strength'].default_value=power
    return m
def tiles(name,a,b,scale,grout=.03,rough=.12,brick=True):
    m=mat(name,a,rough); t=m.node_tree; p=t.nodes['Principled BSDF']; c=t.nodes.new('ShaderNodeTexCoord'); mp=t.nodes.new('ShaderNodeMapping')
    if brick:
        x=t.nodes.new('ShaderNodeTexBrick'); x.offset=0; x.inputs['Color1'].default_value=(*a,1); x.inputs['Color2'].default_value=(*[v*.93 for v in a],1); x.inputs['Mortar'].default_value=(*b,1)
        x.inputs['Mortar Size'].default_value=grout; x.inputs['Brick Width'].default_value=1; x.inputs['Row Height'].default_value=1; x.inputs['Scale'].default_value=scale
    else:
        x=t.nodes.new('ShaderNodeTexChecker'); x.inputs['Color1'].default_value=(*a,1); x.inputs['Color2'].default_value=(*b,1); x.inputs['Scale'].default_value=scale
    t.links.new(c.outputs['UV'],mp.inputs[0]); t.links.new(mp.outputs[0],x.inputs[0]); t.links.new(x.outputs[0],p.inputs['Base Color']); return m
def quad(p,m,uv=None):
    """four corners, texture in metres"""
    me=bpy.data.meshes.new('q'); me.from_pydata(p,[],[(0,1,2,3)]); u=me.uv_layers.new()
    a,b,d=Vector(p[0]),Vector(p[1]),Vector(p[3]); lx,ly=(b-a).length,(d-a).length
    for i,c in enumerate([(0,0),(lx,0),(lx,ly),(0,ly)]): u.data[i].uv=c
    o=bpy.data.objects.new('q',me); bpy.context.collection.objects.link(o); o.data.materials.append(m); return o
def box(c,s,m,rot=(0,0,0),bevel=0):
    bpy.ops.mesh.primitive_cube_add(size=1,location=c,rotation=rot); o=bpy.context.object; o.scale=s; bpy.ops.object.transform_apply(location=False,rotation=False,scale=True); o.data.materials.append(m)
    if bevel: b=o.modifiers.new('b','BEVEL'); b.width=bevel; b.segments=3
    return o
def light(c,s,col,power,rot=(0,0,0),kind='AREA'):
    l=bpy.data.lights.new('l',kind); l.color=col; l.energy=power
    if kind=='AREA': l.shape='RECTANGLE'; l.size,l.size_y=s
    else: l.angle=s if kind=='SUN' else 0
    o=bpy.data.objects.new('l',l); o.location=c; o.rotation_euler=rot; bpy.context.collection.objects.link(o); return o
def cam(at,to,lens=22):
    c=bpy.data.cameras.new('c'); c.lens=lens; o=bpy.data.objects.new('c',c); o.location=at; o.rotation_euler=(Vector(to)-Vector(at)).to_track_quat('-Z','Y').to_euler(); bpy.context.collection.objects.link(o); bpy.context.scene.camera=o
def eyeball(c,r,look,iris=(.10,.35,.55),glow=0.):
    """A wet eye that looks somewhere."""
    m=mat('eye',(.9,.88,.86),.04); t=m.node_tree; p=t.nodes['Principled BSDF']; p.inputs['Coat Weight'].default_value=1
    tc=t.nodes.new('ShaderNodeTexCoord'); sx=t.nodes.new('ShaderNodeSeparateXYZ'); t.links.new(tc.outputs['Object'],sx.inputs[0])
    n=t.nodes.new('ShaderNodeTexNoise'); n.inputs['Scale'].default_value=3; n.inputs['Detail'].default_value=8
    # fibres: noise drawn out along the radius
    mp=t.nodes.new('ShaderNodeMapping'); t.links.new(tc.outputs['Object'],mp.inputs[0]); mp.inputs['Scale'].default_value=(9/r,9/r,.4/r); t.links.new(mp.outputs[0],n.inputs[0])
    d=t.nodes.new('ShaderNodeMath'); d.operation='DIVIDE'; d.inputs[1].default_value=r; t.links.new(sx.outputs[2],d.inputs[0])
    ad=t.nodes.new('ShaderNodeMath'); ad.operation='MULTIPLY_ADD'; t.links.new(n.outputs[0],ad.inputs[0]); ad.inputs[1].default_value=.03; t.links.new(d.outputs[0],ad.inputs[2])
    q=t.nodes.new('ShaderNodeValToRGB'); e=q.color_ramp.elements; t.links.new(ad.outputs[0],q.inputs[0])
    e[0].position=0; e[0].color=(.62,.25,.22,1); e[1].position=1; e[1].color=(0,0,0,1)
    for pos,col in((.45,(.86,.78,.75)),(.845,(.9,.87,.85)),(.862,tuple(v*.12 for v in iris)),(.885,iris),(.945,tuple(min(1,v*2.3+.06) for v in iris)),(.968,tuple(v*.6 for v in iris)),(.975,(0,0,0))):
        x=e.new(pos); x.color=(*col,1)
    t.links.new(q.outputs[0],p.inputs['Base Color'])
    if glow: t.links.new(q.outputs[0],p.inputs['Emission Color']); p.inputs['Emission Strength'].default_value=glow
    bpy.ops.mesh.primitive_uv_sphere_add(radius=r,location=c,segments=96,ring_count=64); o=bpy.context.object; bpy.ops.object.shade_smooth(); o.data.materials.append(m)
    o.rotation_euler=(Vector(look)-Vector(c)).to_track_quat('Z','Y').to_euler(); return o
def door(c,rot,m,frame,knob,open_=0.):
    x,y,z=c; E=bpy.data.objects.new('door',None); bpy.context.collection.objects.link(E)
    parts=[box((-.52,0,1.05),(.10,.16,2.1),frame,bevel=.01),box((.52,0,1.05),(.10,.16,2.1),frame,bevel=.01),box((0,0,2.13),(1.14,.16,.10),frame,bevel=.01)]
    P=bpy.data.objects.new('leaf',None); bpy.context.collection.objects.link(P); P.location=(-.47,0,0)
    leaf=[box((.47,0,1.04),(.93,.05,2.06),m,bevel=.008)]+[box((.47+dx,-.028,zz),(.32,.02,h),m,bevel=.01) for dx in(-.21,.21) for zz,h in((.5,.62),(1.42,.98))]
    bpy.ops.mesh.primitive_uv_sphere_add(radius=.035,location=(.86,-.07,1.0)); k=bpy.context.object; k.data.materials.append(knob); leaf.append(k)
    for o in leaf: o.parent=P
    P.rotation_euler=(0,0,open_); P.parent=E
    for o in parts: o.parent=E
    E.location=c; E.rotation_euler=(0,0,rot); return E
def sky(w,low,high,cloud=.0,scale=2.,seed=0.,power=1.):
    t=w.node_tree; b=t.nodes['Background']; tc=t.nodes.new('ShaderNodeTexCoord'); s=t.nodes.new('ShaderNodeSeparateXYZ'); t.links.new(tc.outputs['Generated'],s.inputs[0])
    r=t.nodes.new('ShaderNodeValToRGB'); t.links.new(s.outputs[2],r.inputs[0]); r.color_ramp.elements[0].color=(*low,1); r.color_ramp.elements[1].color=(*high,1); r.color_ramp.elements[1].position=.55
    mp=t.nodes.new('ShaderNodeMapping'); mp.inputs['Scale'].default_value=(1,1,2.8); mp.inputs['Location'].default_value=(seed,seed*.7,0); t.links.new(tc.outputs['Generated'],mp.inputs[0])
    n=t.nodes.new('ShaderNodeTexNoise'); n.inputs['Scale'].default_value=scale; n.inputs['Detail'].default_value=9; n.inputs['Roughness'].default_value=.56; t.links.new(mp.outputs[0],n.inputs[0])
    c=t.nodes.new('ShaderNodeValToRGB'); c.color_ramp.elements[0].position=.48; c.color_ramp.elements[1].position=.66; t.links.new(n.outputs[0],c.inputs[0])
    m=t.nodes.new('ShaderNodeMix'); m.data_type='RGBA'; mul=t.nodes.new('ShaderNodeMath'); mul.operation='MULTIPLY'; mul.inputs[1].default_value=cloud; t.links.new(c.outputs[0],mul.inputs[0]); t.links.new(mul.outputs[0],m.inputs[0])
    t.links.new(r.outputs[0],m.inputs[6]); m.inputs[7].default_value=(1,.98,.96,1); t.links.new(m.outputs[2],b.inputs[0]); b.inputs[1].default_value=power

def pool():
    s,w=fresh((.9,.95,1),.25,34); a=tiles('t',(.86,.90,.88),(.42,.55,.56),3.4,.04); b=tiles('u',(.18,.62,.66),(.70,.85,.85),3.4,.05)
    quad([(-9,-2,-.9),(9,-2,-.9),(9,34,-.9),(-9,34,-.9)],b); quad([(-9,34,3.4),(9,34,3.4),(9,-2,3.4),(-9,-2,3.4)],a)
    quad([(-9,34,-1),(9,34,-1),(9,34,3.4),(-9,34,3.4)],a)
    for x in(-9,9): quad([(x,-2,-1),(x,34,-1),(x,34,3.4),(x,-2,3.4)],a)
    for i in range(6):
        y=4+i*5
        for x in(-6.6,-2.6,2.6,6.6): box((x,y,1.2),(.9,.9,4.4),a and tiles('c%d%d'%(i,x*10),(.86,.90,.88),(.42,.55,.56),3.4,.04),bevel=.06)
        box((0,y,3.07),(18,.72,.68),mat('b',(.84,.88,.86),.2),bevel=.05)
        light((0,y+2.5,3.36),(3.2,.7),(1,.93,.78),190)
    wt=mat('w',(.55,.93,.93),.015); p=wt.node_tree.nodes['Principled BSDF']; p.inputs['Transmission Weight'].default_value=1; p.inputs['IOR'].default_value=1.33
    n=wt.node_tree.nodes.new('ShaderNodeTexNoise'); n.inputs['Scale'].default_value=2.2; bu=wt.node_tree.nodes.new('ShaderNodeBump'); bu.inputs['Strength'].default_value=.10; wt.node_tree.links.new(n.outputs[0],bu.inputs['Height']); wt.node_tree.links.new(bu.outputs[0],p.inputs['Normal'])
    quad([(-9,-2,0),(9,-2,0),(9,34,0),(-9,34,0)],wt)
    eyeball((.6,15,.55),1.15,(0,0,1.4),(.52,.10,.06)); door((-4.4,24,0),.35,mat('d',(.55,.03,.03),.35),mat('f',(.9,.9,.88),.4),mat('k',(.8,.6,.2),.2,1),1.0)
    cam((.0,-.5,1.35),(.1,12,.95),21)
def field():
    s,w=fresh(mist=70); sky(w,(.93,.74,.80),(.30,.56,.86),.95,1.9,3.1,1.15); random.seed(4)
    g=mat('g',(.07,.30,.05),.8); bpy.ops.mesh.primitive_grid_add(x_subdivisions=220,y_subdivisions=220,size=150,location=(0,60,0)); o=bpy.context.object
    f=lambda x,y:.9*math.sin(x*.07+.6)*math.cos(y*.055)+.35*math.sin(x*.21+y*.11)+max(0,(y-30))*.035
    for v in o.data.vertices: v.co.z=f(v.co.x,v.co.y+60)
    bpy.ops.object.shade_smooth(); o.data.materials.append(g)
    ps=o.modifiers.new('p','PARTICLE_SYSTEM').particle_system.settings; ps.type='HAIR'; ps.count=90000; ps.hair_length=.34; ps.brownian_factor=.03; ps.child_type='INTERPOLATED'; ps.rendered_child_count=6; ps.root_radius=.9; ps.radius_scale=.012
    red=mat('d',(.62,.02,.03),.3); fr=mat('f',(.92,.92,.9),.4); k=mat('k',(.9,.65,.2),.2,1)
    door((0,8.5,f(0,8.5)-.03),.22,red,fr,k,-.75); quad([(-.47,8.62,f(0,8.6)),(.47,8.62,f(0,8.6)),(.47,8.62,f(0,8.6)+2.08),(-.47,8.62,f(0,8.6)+2.08)],mat('void',(0,0,0),1))
    eyeball((9,46,17),8.2,(1,4,1.2),(.12,.42,.62),.12)
    for x,y in((-11,24),(-16,40),(13,30),(-5,50)): door((x,y,f(x,y)-.05),random.uniform(-.5,.5),mat('d2',(random.random()*.6,.25,.5),.3),fr,k)
    light((0,0,30),.05,(1,.93,.80),3.4,(math.radians(48),0,math.radians(-38)),'SUN'); cam((-.6,1.2,f(0,1)+1.25),(1.6,14,3.4),20)
def hall():
    s,w=fresh((.9,.8,.4),.05,46); c=tiles('ck',(.85,.80,.70),(.05,.04,.05),1.6,brick=False,rough=.10); wa=tiles('wp',(.80,.62,.18),(.70,.50,.12),2.2,.10,.7); ce=tiles('ce',(.85,.82,.70),(.55,.52,.42),1.6,.03,.8)
    quad([(-1.7,-1,0),(1.7,-1,0),(1.7,46,0),(-1.7,46,0)],c); quad([(-1.7,46,2.7),(1.7,46,2.7),(1.7,-1,2.7),(-1.7,-1,2.7)],ce)
    for x in(-1.7,1.7): quad([(x,-1,0),(x,46,0),(x,46,2.7),(x,-1,2.7)],wa)
    fr=mat('f',(.93,.90,.82),.4); k=mat('k',(.9,.65,.2),.2,1); random.seed(3)
    for i in range(11):
        y=2.5+i*3.9
        for sgn in(-1,1):
            d=door((sgn*1.66,y+(.9 if sgn>0 else 0),0),-sgn*math.pi/2,mat('d',random.choice([(.45,.03,.03),(.86,.84,.78),(.05,.22,.36)]),.35),fr,k,0 if random.random()<.75 else .5)
        light((0,y+1.6,2.66),(1.1,.35),(1,.88,.58),46 if i not in(4,7) else 2)
        box((0,y+1.6,2.69),(1.1,.35,.03),mat('l',(1,1,1),.5,emit=(1,.88,.6),power=9 if i not in(4,7) else .3))
    eyeball((0,31,1.35),1.30,(0,0,1.45),(.62,.32,.02),.25); cam((0,-.3,1.35),(0,20,1.30),19)
def stairs():
    s,w=fresh(mist=60); sky(w,(.99,.62,.55),(.24,.20,.62),1.,2.3,7.7,1.0); random.seed(8)
    m=mat('s',(.93,.91,.90),.5); c=tiles('ck',(.92,.90,.90),(.60,.08,.16),1.5,brick=False,rough=.2)
    for i in range(34): box((math.sin(i*.17)*2.6,4+i*.95,-1.9+i*.40),(2.7,1.0,.16),m,(0,0,-i*.05),.02)
    for i in range(7):
        a,b,z=random.uniform(-15,15),random.uniform(12,34),random.uniform(-5,9)
        if abs(a)<4.5: a+=7*(1 if a>0 else -1)
        quad([(a-2,b-2,z),(a+2,b-2,z),(a+2,b+2,z),(a-2,b+2,z)],c)
        # an old television, watching
        r=random.uniform(-.7,.7); E=bpy.data.objects.new('tv',None); bpy.context.collection.objects.link(E)
        for o in(box((0,0,.72),(1.7,1.3,1.4),mat('tv',(.05,.045,.05),.35),bevel=.12),box((0,-.66,.78),(1.34,.06,1.02),mat('gl',(.2,.5,.6),.05,emit=(.35,.80,1.0),power=2.2),bevel=.16),eyeball((0,-.60,.78),.40,(0,-8,.6),(.02,.02,.03),.9)): o.parent=E
        E.location=(a,b,z); E.rotation_euler=(0,0,r+math.atan2(a,b)*-1)
    door((math.sin(34*.17)*2.6,4+34*.95,-1.9+34*.40+.1),-.6,mat('d',(.02,.02,.02),.3),mat('f',(1,1,1),.5,emit=(1,.9,.8),power=3),mat('k',(.9,.65,.2),.2,1))
    light((0,0,30),.03,(1,.80,.62),4.2,(math.radians(62),0,math.radians(48)),'SUN'); cam((-.2,.0,.9),(1.2,16,4.0),21)
def house():
    s,w=fresh(mist=60); sky(w,(.05,.10,.16),(.005,.006,.03),.10,2.6,1.7,.9); random.seed(5)
    g=mat('g',(.05,.17,.06),.9); bpy.ops.mesh.primitive_plane_add(size=240,location=(0,60,0)); o=bpy.context.object; o.data.materials.append(g)
    ps=o.modifiers.new('p','PARTICLE_SYSTEM').particle_system.settings; ps.type='HAIR'; ps.count=120000; ps.hair_length=.3; ps.child_type='INTERPOLATED'; ps.rendered_child_count=5; ps.radius_scale=.012
    wl=mat('wall',(.80,.62,.60),.7); rf=mat('rf',(.16,.03,.04),.6); wi=mat('wi',(1,.8,.4),.5,emit=(1,.62,.22),power=16)
    for i,x in enumerate((-15,-7.5,0,7.5,15)):
        y=20+abs(i-2)*2.2; box((x,y,1.7),(4.4,4.4,3.4),wl)
        me=bpy.data.meshes.new('r'); me.from_pydata([(-2.6,-2.6,0),(2.6,-2.6,0),(2.6,2.6,0),(-2.6,2.6,0),(0,-2.6,2.1),(0,2.6,2.1)],[],[(0,1,4),(3,5,2),(0,4,5,3),(1,2,5,4),(0,3,2,1)]); r=bpy.data.objects.new('r',me); r.location=(x,y,3.4); r.data.materials.append(rf); bpy.context.collection.objects.link(r)
        for a in(-1.15,1.15): box((x+a,y-2.2,2.2),(.95,.06,1.05),wi); box((x+a,y-2.24,2.2),(.05,.06,1.05),rf); box((x+a,y-2.24,2.2),(.95,.06,.05),rf)
        box((x,y-2.2,.35),(.05,.05,.02),wi)
        # the lit door makes it a face
        box((x,y-2.2,.75),(1.9,.06,.42),wi); light((x,y-3.2,1.2),(3,1),(1,.62,.25),60,(math.radians(-70),0,0))
    eyeball((3,95,40),17,(0,0,4),(.66,.62,.50),1.1)
    light((0,0,30),.02,(.45,.62,1),.5,(math.radians(50),0,math.radians(20)),'SUN'); cam((0,1.5,1.3),(.4,20,4.9),19)
S=dict(pool=pool,field=field,hall=hall,stairs=stairs,house=house)
for k in sys.argv[1:]:
    S[k](); s=bpy.context.scene; L=s.view_layers[0] if len(s.view_layers) else None; L.use_pass_mist=True
    s.use_nodes=False; s.render.image_settings.file_format='OPEN_EXR_MULTILAYER' if False else 'PNG'
    s.render.image_settings.color_depth='16'; s.render.filepath=f'/tmp/wc/{k}.png'; bpy.ops.render.render(write_still=True)
    # how far: the same place again, everything painted by its distance
    s.cycles.samples=4; s.cycles.use_denoising=False; s.view_settings.view_transform='Raw'; m=bpy.data.materials.new('z'); m.use_nodes=True; t=m.node_tree; t.nodes.clear()
    c=t.nodes.new('ShaderNodeCameraData'); d=t.nodes.new('ShaderNodeMath'); d.operation='DIVIDE'; d.inputs[0].default_value=1.; t.links.new(c.outputs['View Distance'],d.inputs[1]); e=t.nodes.new('ShaderNodeEmission'); t.links.new(d.outputs[0],e.inputs[0]); q=t.nodes.new('ShaderNodeOutputMaterial'); t.links.new(e.outputs[0],q.inputs[0])
    L.material_override=m; s.world.node_tree.nodes['Background'].inputs[1].default_value=0
    s.render.filepath=f'/tmp/wc/{k}-z.png'; bpy.ops.render.render(write_still=True)
