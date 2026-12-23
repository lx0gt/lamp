"""Turns the cat once round in front of the camera: N pictures, cut out, soft light."""
import bpy,math,sys,mathutils
N,PX,OUT,ONLY=int(sys.argv[1]),int(sys.argv[2]),sys.argv[3],[int(a) for a in sys.argv[4:]]
bpy.ops.wm.read_factory_settings(use_empty=True); bpy.ops.import_scene.gltf(filepath='/tmp/cat/cat.glb')
M=[o for o in bpy.data.objects if o.type=='MESH']; pts=[o.matrix_world@v.co for o in M for v in o.data.vertices]
lo=mathutils.Vector([min(p[k] for p in pts) for k in range(3)]); hi=mathutils.Vector([max(p[k] for p in pts) for k in range(3)]); print('box',lo,hi,'tris',sum(len(o.data.polygons) for o in M))
e=bpy.data.objects.new('turn',None); bpy.context.collection.objects.link(e)
# round the middle of its body (tail left out)
low=[p for p in pts if p.z<lo.z+(hi.z-lo.z)*.5]; cx=(min(p.x for p in low)+max(p.x for p in low))/2; cy=(min(p.y for p in low)+max(p.y for p in low))/2
e.location=(cx,cy,lo.z)
for o in bpy.data.objects:
    if o.parent is None and o is not e: o.parent=e; o.matrix_parent_inverse=mathutils.Matrix.Translation(-e.location)
e.location=(0,0,0); H=hi.z-lo.z; R=max(math.hypot(p.x-cx,p.y-cy) for p in pts); print('height',H,'reach',R)
S=bpy.context.scene; S.render.engine='CYCLES'; S.cycles.samples=32; S.cycles.use_denoising=True; S.render.film_transparent=True; S.render.resolution_x=S.render.resolution_y=PX; S.view_settings.view_transform='Standard'
S.cycles.max_bounces=3; S.render.image_settings.file_format='PNG'; S.render.image_settings.color_mode='RGBA'
w=bpy.data.worlds.new('w'); S.world=w; w.use_nodes=True; w.node_tree.nodes['Background'].inputs[0].default_value=(1,1,1,1); w.node_tree.nodes['Background'].inputs[1].default_value=1.0
def area(at,power,size):
    l=bpy.data.lights.new('l','AREA'); l.energy=power; l.size=size; o=bpy.data.objects.new('l',l); bpy.context.collection.objects.link(o); o.location=at; o.rotation_euler=(mathutils.Vector((0,0,H*.5))-mathutils.Vector(at)).to_track_quat('-Z','Y').to_euler()
k=H; area((-2.2*k,-3*k,3.2*k),78*k*k,2*k); area((2.6*k,-1.5*k,1.5*k),26*k*k,2*k)
c=bpy.data.cameras.new('c'); co=bpy.data.objects.new('c',c); bpy.context.collection.objects.link(co); S.camera=co; c.lens=85; side=max(H*1.0,2*R)*1.10; D=side/2/math.tan(c.angle/2)
# a little from above; feet always in the same place
co.location=(0,-D*math.cos(.10),H*.5+D*math.sin(.10)); co.rotation_euler=(mathutils.Vector((0,0,H*.5))-co.location).to_track_quat('-Z','Y').to_euler(); print('side',side)
for i in (ONLY or range(N)):
    e.rotation_euler=(0,0,2*math.pi*i/N); S.render.filepath=f'{OUT}/{i:03}.png'; bpy.ops.render.render(write_still=True)
