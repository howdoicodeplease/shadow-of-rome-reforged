import bpy, bmesh, numpy as np, math
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree
ns=bpy.app.driver_namespace['sorc']; W=bpy.app.driver_namespace['sorW']
body=bpy.data.objects["Agrippa_body"]; rig=bpy.data.objects["Agrippa_rig"]
coll=bpy.data.collections["Agrippa remake"]
for n in ["Agrippa_hood","Agrippa_headband"]:
    o=bpy.data.objects.get(n)
    if o: bpy.data.objects.remove(o,do_unlink=True)
co,no,faces=ns['rest_body'](body)
gi=body.vertex_groups['body'].index
inb=[v.index for v in body.data.vertices if any(g.group==gi and g.weight>0.5 for g in v.groups)]
sinb=set(inb)
bvh=BVHTree.FromPolygons(co,[f for f in faces if all(i in sinb for i in f)])
# eye height from helpers
def cen(g):
    gi_=body.vertex_groups[g].index
    ids=[v.index for v in body.data.vertices if any(x.group==gi_ and x.weight>0.5 for x in v.groups)]
    return sum((co[i] for i in ids),Vector())/len(ids)
eye=(cen("helper-l-eye")+cen("helper-r-eye"))/2; eye_z=eye.z
ax=Vector((0,eye.y+11.5,0))
NT=96; zs=np.arange(eye_z-25,eye_z+30,0.8)
R=np.full((len(zs),NT),np.nan)
for zi,z in enumerate(zs):
    for t in range(NT):
        th=2*math.pi*t/NT; d=Vector((math.sin(th),-math.cos(th),0))
        o=Vector((ax.x,ax.y,z))+d*40
        hit,n,fi,dist=bvh.ray_cast(o,-d,40)
        if hit: R[zi,t]=(Vector((hit.x,hit.y,0))-Vector((ax.x,ax.y,0))).length
top=np.max(np.nonzero(~np.isnan(R).all(1))[0]); R=R[:top+1]; zs=zs[:top+1]
R=np.where(np.isnan(R),0.5,R)
Rh=R+1.1
# crown: superellipse from the band up to a flat-ish top at zcap, never inside head+1.1
head_top=max(co[i].z for i in inb)
zcap=head_top+0.9; zb=eye_z+5.4; P=2.6
kb=int(np.searchsorted(zs,zb)); Rb=Rh[kb].copy()
Rraw=np.where(R<=0.5,0,R)
nz=[];nr=[]
for zi in range(kb): nz.append(zs[zi]); nr.append(Rh[zi])
NR=16
for j in range(NR+1):
    u=j/NR; z=zb+(zcap-zb)*(1-(1-u)**1.4) if j<NR else zcap
    q=(z-zb)/(zcap-zb); prof=Rb*max(0.0,1-q**P)**(1/P)
    hr=np.array([np.interp(z,zs,Rraw[:,t],right=0) for t in range(NT)])
    nz.append(z); nr.append(np.maximum(prof,np.where(hr>0,hr+1.1,0)))
zs=np.array(nz); Rh=np.vstack(nr)
Rh[-1]=np.maximum(Rh[-1],0.4)
band0=eye_z+2.3; band1=eye_z+3.9
# flat-ish top: above band, radius never shrinks faster than a flattened dome

# side/back panels hang straight below ear level
for zi in range(len(zs)-2,-1,-1):
    if zs[zi]<eye_z+1: Rh[zi]=np.maximum(Rh[zi],Rh[zi+1]*0.985)
for _ in range(3): Rh=(np.roll(Rh,1,1)+2*Rh+np.roll(Rh,-1,1))/4
def opening(z,th):
    a=abs(((th+math.pi)%(2*math.pi))-math.pi)
    if z>band0: return False
    if z>eye_z-12: return a<math.radians(64)
    return a<math.radians(100)
verts=[];idx={}
for zi,z in enumerate(zs):
    for t in range(NT):
        th=2*math.pi*t/NT; r=Rh[zi,t]
        zz=z
        idx[(zi,t)]=len(verts); verts.append((ax.x+math.sin(th)*r, ax.y-math.cos(th)*r, zz))
ctr=len(verts); verts.append((ax.x,ax.y,zcap))
fcs=[]
for zi in range(len(zs)-1):
    for t in range(NT):
        t2=(t+1)%NT; zc=(zs[zi]+zs[zi+1])/2; thc=2*math.pi*(t+0.5)/NT
        if opening(zc,thc): continue
        fcs.append([idx[(zi,t)],idx[(zi,t2)],idx[(zi+1,t2)],idx[(zi+1,t)]])
for t in range(NT): fcs.append([idx[(len(zs)-1,t)],idx[(len(zs)-1,(t+1)%NT)],ctr])
me=bpy.data.meshes.new("Agrippa_hood"); me.from_pydata(verts,[],fcs)
bm=bmesh.new(); bm.from_mesh(me)
bmesh.ops.delete(bm,geom=[v for v in bm.verts if not v.link_faces],context='VERTS')
bmesh.ops.recalc_face_normals(bm,faces=bm.faces)
bmesh.ops.bisect_plane(bm,geom=bm.verts[:]+bm.edges[:]+bm.faces[:],plane_co=Vector((0,0,eye_z-24)),plane_no=Vector((0,-0.35,-1)).normalized(),clear_outer=True)
bm.to_mesh(me); bm.free()
for p in me.polygons: p.use_smooth=True
ob=bpy.data.objects.new("Agrippa_hood",me); coll.objects.link(ob); ob.parent=rig
kd=KDTree(len(inb))
for k,i in enumerate(inb): kd.insert(co[i],k)
kd.balance()
keep=["head","neck_01","spine_03"]
for g in keep: ob.vertex_groups.new(name=g)
for v in me.vertices:
    _,k,_=kd.find(v.co); bi=inb[k]
    ws={g:W[bi].get(g,0) for g in keep}
    if v.co.z>eye_z-9: ws={"head":1.0}
    s=sum(ws.values())
    if s==0: ws={"head":1.0}; s=1
    for g,w in ws.items():
        if w>0: ob.vertex_groups[g].add([v.index],w/s,'REPLACE')
a=ob.modifiers.new("Armature",'ARMATURE'); a.object=rig
s=ob.modifiers.new("Solidify",'SOLIDIFY'); s.thickness=0.25; s.offset=1; s.thickness_clamp=1.0
d=ob.modifiers.new("Subdivision",'SUBSURF'); d.levels=1; d.render_levels=2
me.materials.append(bpy.data.materials["ag_cloth"])
# band ring flush on the hood
bverts=[];bf=[]
for k,zb_ in enumerate([band0,band1]):
    for t in range(NT):
        th=2*math.pi*t/NT
        r=float(np.interp(zb_,zs,Rh[:,t]))+0.3
        bverts.append((ax.x+math.sin(th)*r, ax.y-math.cos(th)*r, zb_))
for t in range(NT):
    t2=(t+1)%NT; bf.append([t,t2,NT+t2,NT+t])
bme=bpy.data.meshes.new("Agrippa_headband"); bme.from_pydata(bverts,[],bf)
for p in bme.polygons: p.use_smooth=True
band=bpy.data.objects.new("Agrippa_headband",bme); coll.objects.link(band); band.parent=rig
band.vertex_groups.new(name="head").add(list(range(len(bverts))),1.0,'REPLACE')
a=band.modifiers.new("Armature",'ARMATURE'); a.object=rig
s=band.modifiers.new("Solidify",'SOLIDIFY'); s.thickness=0.22; s.offset=1
d=band.modifiers.new("Subdivision",'SUBSURF'); d.levels=1; d.render_levels=2
bme.materials.append(bpy.data.materials["ag_leather"])
# cloth folds (displace before solidify) so it reads as cloth, not a helmet
tx=bpy.data.textures.get('hood_folds') or bpy.data.textures.new('hood_folds','CLOUDS')
tx.noise_scale=2.2; tx.noise_depth=2
dm=ob.modifiers.new('Folds','DISPLACE'); dm.texture=tx; dm.strength=0.45; dm.texture_coords='LOCAL'
mods=list(ob.modifiers)
bpy.context.view_layer.objects.active=ob
while ob.modifiers.find('Folds')>1:
    with bpy.context.temp_override(object=ob): bpy.ops.object.modifier_move_up(modifier='Folds')
for m in ob.modifiers:
    if m.type=='SUBSURF': m.levels=2; m.render_levels=2
