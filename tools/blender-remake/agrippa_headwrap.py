# Head wrap rebuilt from the original's own pieces (part00): each vertex keeps its offset from the original head surface,
# measured along the ray from the head centre, and is re-placed at that offset over the new head.
import bpy, bmesh, numpy as np
from mathutils import Vector, Matrix
from mathutils.bvhtree import BVHTree
P_=globals().get('PARAMS',{})
MINOFF=P_.get('minoff',0.7)
rig=bpy.data.objects["Agrippa_rig"]; body=bpy.data.objects["Agrippa_body"]; ar=bpy.data.objects['Agrippa_original_rig']
coll=bpy.data.collections["Agrippa remake"]
for n in ("Agrippa_hood","Agrippa_headband","Agrippa_headwrap"):
    o=bpy.data.objects.get(n)
    if o: bpy.data.objects.remove(o,do_unlink=True)
dg=bpy.context.evaluated_depsgraph_get()
def wbm(ob,mods_off=()):
    ms=[m for m in ob.modifiers if m.type in mods_off]; sv=[m.show_viewport for m in ms]
    for m in ms: m.show_viewport=False
    dg.update(); e=ob.evaluated_get(dg); me=e.to_mesh()
    b=bmesh.new(); b.from_mesh(me); b.transform(ob.matrix_world); e.to_mesh_clear()
    for m,s in zip(ms,sv): m.show_viewport=s
    return b
# remake head surface (body only, helpers removed)
bb=wbm(body,('MASK','PARTICLE_SYSTEM'))
gi=body.vertex_groups['body'].index
inb=set(v.index for v in body.data.vertices if any(x.group==gi and x.weight>0.5 for x in v.groups))
bb.verts.ensure_lookup_table()
def cen(g):
    k=body.vertex_groups[g].index
    ids=[v.index for v in body.data.vertices if any(x.group==k and x.weight>0.5 for x in v.groups)]
    return sum((bb.verts[i].co for i in ids),Vector())/len(ids)
ec=(cen('helper-l-eye')+cen('helper-r-eye'))/2
bmesh.ops.delete(bb,geom=[v for v in bb.verts if v.index not in inb],context='VERTS')
rbvh=BVHTree.FromBMesh(bb); bb.free()
oc=(ar.matrix_world@ar.pose.bones['joint21'].head+ar.matrix_world@ar.pose.bones['joint22'].head)/2
T=ec-oc
ob_=wbm(bpy.data.objects['part01'],()); ob_.transform(Matrix.Translation(T)); obvh=BVHTree.FromBMesh(ob_); ob_.free()
src=wbm(bpy.data.objects['part00'],()); src.transform(Matrix.Translation(T))
bmesh.ops.remove_doubles(src,verts=src.verts[:],dist=0.25)
bmesh.ops.subdivide_edges(src,edges=src.edges[:],cuts=3,use_grid_fill=True)
c=ec+Vector((0,9.0,3.0))
def remap(p):
    d=(p-c); L=d.length
    if L<1e-4: return p
    d/=L
    ho=obvh.ray_cast(c+d*40,-d,40); hr=rbvh.ray_cast(c+d*40,-d,40)
    if ho[0] is None or hr[0] is None: return p
    off=L-(ho[0]-c).length
    if p.z>ec.z-2: off=max(off,MINOFF)
    return c+d*((hr[0]-c).length+off)
for v in src.verts: v.co=remap(v.co)
for _ in range(2):
    bmesh.ops.smooth_vert(src,verts=src.verts[:],factor=0.35,use_axis_x=True,use_axis_y=True,use_axis_z=True)
bmesh.ops.recalc_face_normals(src,faces=src.faces)
RWi=rig.matrix_world.inverted()
src.transform(RWi)
me=bpy.data.meshes.new("Agrippa_headwrap"); src.to_mesh(me); src.free()
for p in me.polygons: p.use_smooth=True
ob=bpy.data.objects.new("Agrippa_headwrap",me); coll.objects.link(ob); ob.parent=rig
ob.vertex_groups.new(name="head").add(list(range(len(me.vertices))),1.0,'REPLACE')
a=ob.modifiers.new("Armature",'ARMATURE'); a.object=rig
s=ob.modifiers.new("Solidify",'SOLIDIFY'); s.thickness=0.3; s.offset=1; s.thickness_clamp=1.0
d=ob.modifiers.new("Subdivision",'SUBSURF'); d.levels=1; d.render_levels=2
# keep the original UVs + texture (it carries the cloth/leather painting), material = original's, brightened like the others
me.materials.append(bpy.data.objects['part00'].data.materials[0])
bpy.app.driver_namespace['wrap_info']={'verts':len(me.vertices),'T':tuple(round(x,2) for x in T)}
