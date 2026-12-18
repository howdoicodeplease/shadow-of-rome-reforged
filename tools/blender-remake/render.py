import bpy, sys, os, mathutils
import numpy as np
args=sys.argv[sys.argv.index('--')+1:]
src, texdir, out = args[0], args[1], args[2]
mode = args[3] if len(args)>3 else 'body'
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
for o in list(bpy.context.scene.objects):
    if o.type=='MESH' and not o.name.startswith('part'): bpy.data.objects.remove(o)
for m in bpy.data.materials:
    p=os.path.join(texdir, m.name.split('.')[0]+'.png')
    if not os.path.exists(p): continue
    m.use_nodes=True; nt=m.node_tree
    for n in list(nt.nodes): nt.nodes.remove(n)
    o=nt.nodes.new('ShaderNodeOutputMaterial'); b=nt.nodes.new('ShaderNodeBsdfPrincipled'); t=nt.nodes.new('ShaderNodeTexImage')
    t.image=bpy.data.images.load(p); b.inputs['Roughness'].default_value=0.9; b.inputs['Specular IOR Level'].default_value=0.15
    # PS2 colours are half brightness
    mul=nt.nodes.new('ShaderNodeMixRGB'); mul.blend_type='MULTIPLY'; mul.inputs[0].default_value=1; mul.inputs[2].default_value=(2.4,2.4,2.4,1)
    nt.links.new(t.outputs[0],mul.inputs[1]); nt.links.new(mul.outputs[0],b.inputs['Base Color'])
    nt.links.new(b.outputs[0],o.inputs[0])
if os.environ.get('IDS'):
    import colorsys
    for i,o in enumerate(sorted([o for o in bpy.context.scene.objects if o.type=='MESH'], key=lambda o:o.name)):
        m=bpy.data.materials.new('id%d'%i); m.use_nodes=True
        r,g,b=colorsys.hsv_to_rgb((i*0.37)%1,0.8,0.9)
        m.node_tree.nodes['Principled BSDF'].inputs['Base Color'].default_value=(r,g,b,1)
        o.data.materials.clear(); o.data.materials.append(m)
        print('IDCOLOR', o.name, int(r*255),int(g*255),int(b*255))
pts=[]
for o in bpy.context.scene.objects:
    if o.type=='MESH':
        for v in o.data.vertices: pts.append(tuple(o.matrix_world@v.co))
pts=np.array(pts); lo,hi=pts.min(0),pts.max(0)
sc=bpy.context.scene
sc.render.engine='CYCLES'; sc.cycles.samples=24; sc.cycles.device='CPU'
w=bpy.data.worlds.new('w'); sc.world=w; w.use_nodes=True
bg=w.node_tree.nodes['Background']; bg.inputs[0].default_value=(0.5,0.52,0.58,1); bg.inputs[1].default_value=float(os.environ.get('WORLD','0.8'))
L=bpy.data.lights.new('k','SUN'); L.energy=5; lo_=bpy.data.objects.new('k',L); sc.collection.objects.link(lo_); lo_.rotation_euler=(0.9,0.3,-0.5)
cam=bpy.data.cameras.new('c'); cam.type='ORTHO'
co=bpy.data.objects.new('c',cam); sc.collection.objects.link(co); sc.camera=co
if mode=='head':
    c=np.array([0,0,57.0]); size=34; sc.render.resolution_x=900; sc.render.resolution_y=900
    views=[('front',(0,-1,0.0)),('three',(0.7,-0.7,0.1)),('side',(1,0,0))]
else:
    c=(lo+hi)/2; size=(hi[2]-lo[2])*1.08; sc.render.resolution_x=700; sc.render.resolution_y=1000
    views=[('front',(0,-1,0)),('three',(0.7,-0.7,0.15)),('side',(1,0,0)),('back',(0,1,0))]
cam.ortho_scale=size
for name,d in views:
    d=mathutils.Vector(d).normalized()
    co.location=mathutils.Vector(c)+d*300
    co.rotation_euler=(-d).to_track_quat('-Z','Y').to_euler()
    sc.render.filepath=f'{out}_{mode}_{name}.png'
    bpy.ops.render.render(write_still=True)
