# Lion medallion as an embossed gold plate: conformed grid in front of the belt, texture projected from the original
import bpy, bmesh, numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
ns=bpy.app.driver_namespace; P=ns['ptex']
rig=bpy.data.objects["Agrippa_rig"]; coll=bpy.data.collections["Agrippa remake"]
old=bpy.data.objects.get("Agrippa_medallion")
wts={}
if old:
    v0=old.data.vertices[0]
    for g in v0.groups: wts[old.vertex_groups[g.group].name]=g.weight
    old.hide_render=True; old.hide_viewport=True; old.name="Agrippa_medallion_disc_old"
o=bpy.data.objects.get("Agrippa_medallion")
if o: bpy.data.objects.remove(o,do_unlink=True)
dg=bpy.context.evaluated_depsgraph_get()
bm=bmesh.new()
for n in ("Agrippa_vest","Agrippa_belt","Agrippa_apron_front"):
    ob=bpy.data.objects[n]; e=ob.evaluated_get(dg); me=e.to_mesh()
    t=bmesh.new(); t.from_mesh(me); t.transform(ob.matrix_world); e.to_mesh_clear()
    tm=bpy.data.meshes.new("tmp"); t.to_mesh(tm); t.free(); bm.from_mesh(tm); bpy.data.meshes.remove(tm)
surf=BVHTree.FromBMesh(bm); bm.free()
RW=rig.matrix_world; RWi=RW.inverted()
CX,CZ=-120.0, -1.5      # world centre of the original lion (front render)
HW,HH=14.0,10.5         # half width / half height (cm)
NX,NZ=36,28
verts=[];uvs=[]
for j in range(NZ+1):
    for i in range(NX+1):
        x=CX-HW+2*HW*i/NX; z=CZ-HH+2*HH*j/NZ
        hit=surf.ray_cast(Vector((x,-60,z)),Vector((0,1,0)),80)
        y=(hit[0].y if hit[0] is not None else -18.0)-0.7
        verts.append(Vector((x,y,z))); uvs.append((i/NX,j/NZ))
# smooth y a bit (belt/apron steps)
Y=np.array([v.y for v in verts]).reshape(NZ+1,NX+1)
for _ in range(6):
    Yp=np.pad(Y,1,mode='edge'); Ys=(Yp[:-2,1:-1]+Yp[2:,1:-1]+Yp[1:-1,:-2]+Yp[1:-1,2:]+4*Y)/8
    Y=np.minimum(Y,Ys)          # only move forward (more negative y)
for k,v in enumerate(verts): v.y=float(Y.flat[k])
faces=[]
for j in range(NZ):
    for i in range(NX):
        a=j*(NX+1)+i; faces.append((a,a+1,a+NX+2,a+NX+1))
me=bpy.data.meshes.new("Agrippa_medallion")
me.from_pydata([tuple(RWi@v) for v in verts],[],faces)
uvl=me.uv_layers.new(name="UVMap")
for p in me.polygons:
    for li in p.loop_indices: uvl.data[li].uv=uvs[me.loops[li].vertex_index]
for p in me.polygons: p.use_smooth=True
ob=bpy.data.objects.new("Agrippa_medallion",me); coll.objects.link(ob); ob.parent=rig
for g,w in (wts or {"pelvis":1.0}).items():
    vg=ob.vertex_groups.get(g) or ob.vertex_groups.new(name=g); vg.add(list(range(len(me.vertices))),w,'REPLACE')
a=ob.modifiers.new("Armature",'ARMATURE'); a.object=rig
# material: projected texture, gold where bright, embossed by luminance, clipped outside the lion
mt=bpy.data.materials.get("Agrippa_medallion_mat2") or bpy.data.materials.new("Agrippa_medallion_mat2")
mt.use_nodes=True; nt=mt.node_tree; nt.nodes.clear()
out=nt.nodes.new('ShaderNodeOutputMaterial'); bs=nt.nodes.new('ShaderNodeBsdfPrincipled')
tx=nt.nodes.new('ShaderNodeTexImage'); tx.name='tex'
rgbbw=nt.nodes.new('ShaderNodeRGBToBW')
mr=nt.nodes.new('ShaderNodeMapRange'); mr.inputs['From Min'].default_value=0.10; mr.inputs['From Max'].default_value=0.30
al=nt.nodes.new('ShaderNodeMapRange'); al.inputs['From Min'].default_value=0.05; al.inputs['From Max'].default_value=0.12
rough=nt.nodes.new('ShaderNodeMapRange'); rough.inputs['To Min'].default_value=0.55; rough.inputs['To Max'].default_value=0.28
bump=nt.nodes.new('ShaderNodeBump'); bump.inputs['Strength'].default_value=0.8; bump.inputs['Distance'].default_value=0.6
gold=nt.nodes.new('ShaderNodeMixRGB'); gold.inputs['Color2'].default_value=(0.75,0.52,0.18,1)
L=nt.links.new
L(tx.outputs['Color'],rgbbw.inputs['Color']); L(rgbbw.outputs['Val'],mr.inputs['Value']); L(rgbbw.outputs['Val'],al.inputs['Value'])
L(mr.outputs['Result'],rough.inputs['Value'])
L(tx.outputs['Color'],gold.inputs['Color1']); gold.inputs['Fac'].default_value=0.35
L(gold.outputs['Color'],bs.inputs['Base Color']); L(mr.outputs['Result'],bs.inputs['Metallic']); L(rough.outputs['Result'],bs.inputs['Roughness'])
L(rgbbw.outputs['Val'],bump.inputs['Height']); L(bump.outputs['Normal'],bs.inputs['Normal'])
L(al.outputs['Result'],bs.inputs['Alpha'])
L(bs.outputs['BSDF'],out.inputs['Surface'])
try: mt.surface_render_method='DITHERED'
except Exception: pass
me.materials.append(mt)
