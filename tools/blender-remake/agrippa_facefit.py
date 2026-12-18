# Direct face fit: smooth displacement field from the MPFB face to the original head (eye-aligned), as shape key orig_face_fit
import bpy, numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
import bmesh
dg=bpy.context.evaluated_depsgraph_get()
body=bpy.data.objects['Agrippa_body']; ar=bpy.data.objects['Agrippa_original_rig']
P_=globals().get('PARAMS',{})
STR=P_.get('strength',1.0); ITER=P_.get('iters',30); MAXD=P_.get('maxd',3.0)
# original head surface, world
bm=bmesh.new()
for n in ('part00','part01','part02','part24'):
    o=bpy.data.objects[n]; e=o.evaluated_get(dg); me=e.to_mesh()
    t=bmesh.new(); t.from_mesh(me); t.transform(o.matrix_world); e.to_mesh_clear()
    tm=bpy.data.meshes.new('t'); t.to_mesh(tm); t.free(); bm.from_mesh(tm); bpy.data.meshes.remove(tm)
oe=[np.array(ar.matrix_world@ar.pose.bones[j].head) for j in ('joint21','joint22')]
# remove existing fit key influence before measuring
kb=body.data.shape_keys.key_blocks
if 'orig_face_fit' in kb: kb['orig_face_fit'].value=0.0
mask=[m for m in body.modifiers if m.type in ('MASK','ARMATURE')]
st=[m.show_viewport for m in mask]
for m in mask: m.show_viewport=False
dg.update()
e=body.evaluated_get(dg); me=e.to_mesh(); me.calc_loop_triangles() if hasattr(me,'calc_loop_triangles') else None
MW=body.matrix_world
B=np.array([tuple(MW@v.co) for v in me.vertices]); N=np.array([tuple((MW.to_3x3()@v.normal).normalized()) for v in me.vertices])
e.to_mesh_clear()
for m,s in zip(mask,st): m.show_viewport=s
def grp_ids(g,th=0.5):
    gi=body.vertex_groups[g].index
    return [v.index for v in body.data.vertices if any(x.group==gi and x.weight>th for x in v.groups)]
re=(B[grp_ids('helper-l-eye')].mean(0)+B[grp_ids('helper-r-eye')].mean(0))/2
oc=(oe[0]+oe[1])/2
T=re-oc
bm.transform(__import__('mathutils').Matrix.Translation(Vector(T)))
obvh=BVHTree.FromBMesh(bm); bm.free()
inb=np.zeros(len(B),bool); inb[grp_ids('body')]=True
ec=re
reg=inb&(B[:,1]<ec[1]+4.5)&(B[:,2]<ec[2]+5.5)&(B[:,2]>ec[2]-24)&(np.abs(B[:,0]-ec[0])<9.5)
D=np.zeros_like(B); W=np.zeros(len(B))
for i in np.nonzero(reg)[0]:
    p=Vector(B[i]); n=Vector(N[i])
    best=None
    for s in (1,-1):
        h=obvh.ray_cast(p-n*s*0.01,n*s,MAXD)
        if h[0] is not None and (best is None or h[3]<best[1]): best=(h[0],h[3])
    if best is None:
        h=obvh.find_nearest(p,MAXD)
        if h[0] is None: continue
        best=(h[0],h[3])
    D[i]=np.array(best[0])-B[i]; W[i]=1.0
# eye sockets and lips: keep the MPFB detail (lower weight)
for g,r,wv in (('helper-l-eye',2.4,0.25),('helper-r-eye',2.4,0.25)):
    c=B[grp_ids(g)].mean(0); d=np.linalg.norm(B-c,axis=1); W[(d<r)&(W>0)]=wv
# adjacency
ed=np.array([tuple(e.vertices) for e in body.data.edges])
def smooth(F,k):
    for _ in range(k):
        acc=np.zeros_like(F); cnt=np.zeros(len(F))
        np.add.at(acc,ed[:,0],F[ed[:,1]]); np.add.at(acc,ed[:,1],F[ed[:,0]])
        np.add.at(cnt,ed[:,0],1); np.add.at(cnt,ed[:,1],1)
        F=0.5*F+0.5*acc/np.maximum(cnt,1)[:,None]
    return F
# weighted smoothing: smooth (D*W) and W, divide
DW=smooth(D*W[:,None],ITER); WW=smooth(W[:,None],ITER)
Ds=DW/np.maximum(WW,1e-3)
# falloff: region mask smoothed
M=smooth(reg.astype(float)[:,None],12)[:,0]
M=np.clip((M-0.15)/0.7,0,1); M=M*M*(3-2*M)
Ds=Ds*M[:,None]*STR
from mathutils.kdtree import KDTree
bi=np.nonzero(inb)[0]; kd=KDTree(len(bi))
for k_,i in enumerate(bi): kd.insert(B[i],k_)
kd.balance()
for i in np.nonzero(~inb)[0]:
    if B[i,2]<ec[2]-30: continue
    near=kd.find_n(Vector(B[i]),8)
    Ds[i]=np.mean([Ds[bi[x[1]]] for x in near],0)
# whole eye helpers move rigidly with their socket
for g in ('helper-l-eye','helper-r-eye'):
    ids=grp_ids(g); c=B[ids].mean(0)
    ring=np.nonzero(inb&(np.linalg.norm(B-c,axis=1)<2.6))[0]
    if len(ring): Ds[ids]=Ds[ring].mean(0)
# write shape key (local space)
R=np.array(MW.inverted().to_3x3())
if 'orig_face_fit' not in kb: body.shape_key_add(name='orig_face_fit',from_mix=False)
k=kb['orig_face_fit']; basis=kb[0]
co=np.zeros(len(B)*3); basis.data.foreach_get('co',co); co=co.reshape(-1,3)
co=co+(Ds@R.T)
k.data.foreach_set('co',co.ravel()); k.value=1.0
bpy.app.driver_namespace['facefit_info']=dict(T=[round(float(x),2) for x in T],nreg=int(reg.sum()),nhit=int((W>0).sum()),
   maxD=round(float(np.linalg.norm(Ds,axis=1).max()),2),meanD=round(float(np.linalg.norm(Ds[reg],axis=1).mean()),2))
