# Agrippa harness straps + buckles as real geometry, conformed from the original parts (part17 straps, part18/20 buckles)
import bpy, bmesh, numpy as np
from mathutils import Vector, Matrix
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree
rig=bpy.data.objects["Agrippa_rig"]; body=bpy.data.objects["Agrippa_body"]
coll=bpy.data.collections["Agrippa remake"]
dg=bpy.context.evaluated_depsgraph_get()
for n in ["Agrippa_harness","Agrippa_buckles"]:
    o=bpy.data.objects.get(n)
    if o: bpy.data.objects.remove(o,do_unlink=True)
def world_mesh(ob):
    e=ob.evaluated_get(dg); me=e.to_mesh()
    bm=bmesh.new(); bm.from_mesh(me); bm.transform(ob.matrix_world); e.to_mesh_clear(); return bm
def bvh_of(ob):
    bm=world_mesh(ob); t=BVHTree.FromBMesh(bm); bm.free(); return t
# outer surfaces: vest first, body (posed, mask off) fallback
mask=[m for m in body.modifiers if m.type=='MASK']
for m in mask: m.show_viewport=False
dg.update()
vest=bpy.data.objects["Agrippa_vest"]
vmods=[m for m in vest.modifiers if m.type in ('SOLIDIFY','SUBSURF')]
VT=[m.thickness for m in vest.modifiers if m.type=='SOLIDIFY'][0]
for m in vmods: m.show_viewport=False
dg.update()
vest_bvh=bvh_of(vest)
for m in vmods: m.show_viewport=True
bbm=world_mesh(body); body_bvh=BVHTree.FromBMesh(bbm)
bco=[v.co.copy() for v in bbm.verts]; bbm.free()
for m in mask: m.show_viewport=True
dg.update()
def conform(p, off):
    bh=body_bvh.find_nearest(p)
    vh=vest_bvh.find_nearest(p)
    if vh[0] is not None and vh[3] < bh[3]+1.5:
        loc,n=vh[0],vh[1].copy()
        grows_out = n.dot(bh[1]) > 0
        if not grows_out: n=-n
        return loc+n*(off+(VT if grows_out else 0.0))
    loc,n=bh[0],bh[1]
    return loc+n*off
def build(src_names, name, off, weld=0.02):
    bm=bmesh.new()
    for n in src_names:
        b=world_mesh(bpy.data.objects[n]); me=bpy.data.meshes.new("tmp"); b.to_mesh(me); b.free()
        bm.from_mesh(me); bpy.data.meshes.remove(me)
    bmesh.ops.remove_doubles(bm,verts=bm.verts[:],dist=weld)
    return bm
# --- straps ---
bm=build(["part17","part20"],"Agrippa_harness",0.3)
orig_pos={v.index:v.co.copy() for v in bm.verts}
bmesh.ops.subdivide_edges(bm,edges=bm.edges[:],cuts=2,use_grid_fill=True)
for _ in range(1):
    pass
for v in bm.verts: v.co=conform(v.co,0.35)
for _ in range(2):
    bmesh.ops.smooth_vert(bm,verts=bm.verts[:],factor=0.4,use_axis_x=True,use_axis_y=True,use_axis_z=True)
    for v in bm.verts: v.co=conform(v.co,0.35)
bmesh.ops.recalc_face_normals(bm,faces=bm.faces)
me=bpy.data.meshes.new("Agrippa_harness"); bm.to_mesh(me); bm.free()
for p in me.polygons: p.use_smooth=True
straps=bpy.data.objects.new("Agrippa_harness",me); coll.objects.link(straps)
me.materials.append(bpy.data.objects["part17"].data.materials[0])
# --- buckles: procedural square frames placed where the original buckles sit ---
gold=bpy.data.materials.get("ag_gold") or bpy.data.materials.new("ag_gold")
gold.use_nodes=True
gb=[n for n in gold.node_tree.nodes if n.type=='BSDF_PRINCIPLED'][0]
gb.inputs['Base Color'].default_value=(0.62,0.43,0.16,1); gb.inputs['Metallic'].default_value=1.0; gb.inputs['Roughness'].default_value=0.38
src=build(["part18"],"src",0.0,weld=0.005)
pieces=[];seen=set()
for v in src.verts:
    if v.index in seen: continue
    st=[v];comp=[];seen.add(v.index)
    while st:
        x=st.pop();comp.append(x.co.copy())
        for e in x.link_edges:
            y=e.other_vert(x)
            if y.index not in seen: seen.add(y.index);st.append(y)
    if len(comp)>=4: pieces.append(comp)
src.free()
bb=bmesh.new(); dbg=[]
for comp in pieces:
    P=np.array([tuple(c) for c in comp]); c=P.mean(0)
    u,sv,vt=np.linalg.svd(P-c); ax1=Vector(vt[0]); ax2=Vector(vt[1]); nrm=Vector(vt[2])
    e1=(P-c)@vt[0]; e2=(P-c)@vt[1]
    Q=np.stack([e1,e2],1)
    i1=int(np.argmax((Q**2).sum(1))); c1=Q[i1]
    i3=int(np.argmax(((Q-c1)**2).sum(1))); c3=Q[i3]
    d=c3-c1; nd=np.array([-d[1],d[0]])/np.linalg.norm(d)
    side=(Q-c1)@nd
    c2=Q[int(np.argmax(side))]; c4=Q[int(np.argmin(side))]
    corners=[c1,c2,c3,c4]
    dbg.append(([round(float(x),2) for x in np.linalg.norm(np.diff(np.array(corners+[c1]),axis=0),axis=1)],[round(float(x),1) for x in c]))
    C=Vector(c); C2=conform(C,0.75)
    bh=body_bvh.find_nearest(C2)
    if nrm.dot(bh[1])<0: nrm=-nrm
    def q(x,y,z): return C2+ax1*float(x)+ax2*float(y)+nrm*z
    side_len=float(np.mean(np.linalg.norm(np.diff(np.array(corners+[c1]),axis=0),axis=1)))
    w=0.16*side_len
    rings=[]
    cen2=np.mean(corners,0)
    for shrink in (0.0,w):
        for z in (-0.2,0.2):
            ring=[]
            for cc in corners:
                v2=cc-cen2; L=np.linalg.norm(v2); p2=cen2+v2*(L-shrink*1.414)/L
                ring.append(bb.verts.new(q(p2[0],p2[1],z)))
            rings.append(ring)
    o0,o1,i0,i1=rings
    for k in range(4):
        k2=(k+1)%4
        bb.faces.new((o1[k],o1[k2],i1[k2],i1[k]))
        bb.faces.new((o0[k2],o0[k],i0[k],i0[k2]))
        bb.faces.new((o0[k],o0[k2],o1[k2],o1[k]))
        bb.faces.new((i1[k],i1[k2],i0[k2],i0[k]))
bmesh.ops.recalc_face_normals(bb,faces=bb.faces)
bme=bpy.data.meshes.new("Agrippa_buckles"); bb.to_mesh(bme); bb.free()
buck=bpy.data.objects.new("Agrippa_buckles",bme); coll.objects.link(buck)
bme.materials.append(gold)
# --- un-pose to rest + weights from nearest body vertex ---
rest_co,_,_=bpy.app.driver_namespace['sorc']['rest_body'](body)
W=bpy.app.driver_namespace['sorW']
gi=body.vertex_groups['body'].index
inb=[v.index for v in body.data.vertices if any(g.group==gi and g.weight>0.5 for g in v.groups)]
kd=KDTree(len(inb))
for k,i in enumerate(inb): kd.insert(bco[i],k)
kd.balance()
RW=rig.matrix_world; RWi=RW.inverted()
def skin_mat(ws):
    M=Matrix(((0,0,0,0),(0,0,0,0),(0,0,0,0),(0,0,0,0)))
    for g,w in ws.items():
        pb=rig.pose.bones.get(g)
        if pb is None: continue
        Mi=RW@pb.matrix@pb.bone.matrix_local.inverted()@RWi
        M=M+Mi*w
    return M
for ob in (straps,buck):
    ob.parent=rig; ob.matrix_parent_inverse=RWi.copy() if False else Matrix.Identity(4)
    groups={}
    for v in ob.data.vertices:
        _,k,_=kd.find(v.co); bi=inb[k]
        ws={g:w for g,w in W[bi].items() if w>0.02 and rig.pose.bones.get(g)}
        s=sum(ws.values()) or 1; ws={g:w/s for g,w in ws.items()}
        M=skin_mat(ws)
        v.co=RWi@(M.inverted()@v.co)   # rest pose, rig-local
        for g,w in ws.items():
            if g not in ob.vertex_groups: ob.vertex_groups.new(name=g)
            ob.vertex_groups[g].add([v.index],w,'REPLACE')
    a=ob.modifiers.new("Armature",'ARMATURE'); a.object=rig
s=straps.modifiers.new("Solidify",'SOLIDIFY'); s.thickness=0.35; s.offset=1; s.thickness_clamp=1.0
s=straps.modifiers.new("Bevel",'BEVEL'); s.width=0.08; s.segments=2; s.limit_method='ANGLE'
d=straps.modifiers.new("Subdivision",'SUBSURF'); d.levels=1; d.render_levels=1
s=buck.modifiers.new("Bevel",'BEVEL'); s.width=0.07; s.segments=2; s.limit_method='ANGLE'
bpy.app.driver_namespace['harness_info']={'straps':len(straps.data.vertices),'buckle_pieces':[len(p) for p in pieces],'VT':VT,'dbg':dbg}
