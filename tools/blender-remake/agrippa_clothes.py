import bpy, bmesh, math, numpy as np
from mathutils import Vector, Matrix
from mathutils.bvhtree import BVHTree
ns=bpy.app.driver_namespace['sorc']
body=bpy.data.objects["Agrippa_body"]; rig=bpy.data.objects["Agrippa_rig"]
coll=bpy.data.collections["Agrippa remake"]
W=ns['bone_w'](body); bpy.app.driver_namespace['sorW']=W
co,no,faces=ns['rest_body'](body)
gi=body.vertex_groups['body'].index
inb=set(v.index for v in body.data.vertices if any(g.group==gi and g.weight>0.5 for g in v.groups))
BVH=BVHTree.FromPolygons(co,[f for f in faces if all(i in inb for i in f)])
B=lambda n:rig.data.bones[n]
def wsum(ids,names): return min(sum(W[i].get(n,0) for n in names) for i in ids)
def anyw(ids,names): return max(sum(W[i].get(n,0) for n in names) for i in ids)
def kill(n):
    o=bpy.data.objects.get(n)
    if o: bpy.data.objects.remove(o,do_unlink=True)
def mat(n,col,rough,metal=0.0,sheen=0.0):
    m=bpy.data.materials.get(n) or bpy.data.materials.new(n); m.use_nodes=True
    p=m.node_tree.nodes.get("Principled BSDF"); p.inputs["Base Color"].default_value=col; p.inputs["Roughness"].default_value=rough; p.inputs["Metallic"].default_value=metal
    try: p.inputs["Sheen Weight"].default_value=sheen
    except: pass
    return m
M={"leather":mat("ag_leather",(0.035,0.028,0.025,1),0.45),"wrap":mat("ag_wrap",(0.22,0.07,0.05,1),0.8,sheen=0.4),
   "gold":mat("ag_gold",(0.85,0.6,0.25,1),0.3,1.0),"plaid":mat("ag_plaid",(0.3,0.05,0.04,1),0.85,sheen=0.5),"cloth":mat("ag_cloth",(0.02,0.018,0.018,1),0.85,sheen=0.6)}
def finish(ob,matname,thick,subd=1):
    ob.data.materials.clear(); ob.data.materials.append(M[matname])
    for p in ob.data.polygons: p.use_smooth=True
    if not any(m.type=='ARMATURE' for m in ob.modifiers):
        a=ob.modifiers.new("Armature",'ARMATURE'); a.object=rig
    for m in [m for m in ob.modifiers if m.type in ('SOLIDIFY','SUBSURF')]: ob.modifiers.remove(m)
    if thick: s=ob.modifiers.new("Solidify",'SOLIDIFY'); s.thickness=thick; s.offset=1; s.thickness_clamp=1.0
    if subd: d=ob.modifiers.new("Subdivision",'SUBSURF'); d.levels=subd; d.render_levels=subd
def bone_cut(bn,t,keep_after=True):
    b=B(bn); h=b.head_local; d=(b.tail_local-h)
    return (h+d*t, -d if keep_after else d)
def weights_from_body(ob,restrict=None,override=None):
    from mathutils.kdtree import KDTree
    ids=sorted(inb); kd=KDTree(len(ids))
    for k,i in enumerate(ids): kd.insert(co[i],k)
    kd.balance()
    for g in list(ob.vertex_groups): ob.vertex_groups.remove(g)
    groups={}
    for v in ob.data.vertices:
        if override: ws=override(v.co)
        else:
            _,k,_=kd.find(v.co); ws={n:w for n,w in W[ids[k]].items() if n in {b.name for b in rig.data.bones}}
            if restrict: ws={n:w for n,w in ws.items() if n in restrict}
        s=sum(ws.values()) or 1
        for n,w in ws.items():
            if w<=0: continue
            g=groups.get(n) or ob.vertex_groups.new(name=n); groups[n]=g
            g.add([v.index],w/s,'REPLACE')
def front_y(x,z,side=-1):
    o=Vector((x, side*60, z)); hit,n,fi,d=BVH.ray_cast(o,Vector((0,-side,0)),120)
    return hit.y if hit else None
def grid_panel(name,zs,xs_fn,yfn,coll,wfn):
    kill(name)
    verts=[];fc=[]
    R=len(zs); C=None
    for r,z in enumerate(zs):
        xs=xs_fn(z); C=len(xs)
        for x in xs: verts.append((x,yfn(x,z,r),z))
    for r in range(R-1):
        for c in range(C-1):
            a=r*C+c; fc.append([a,a+1,a+C+1,a+C])
    me=bpy.data.meshes.new(name); me.from_pydata(verts,[],fc); me.update()
    ob=bpy.data.objects.new(name,me); coll.objects.link(ob); ob.parent=rig
    weights_from_body(ob,override=wfn)
    return ob
built=[]
# ---------- vest
kill("Agrippa_vest")
torso=["pelvis","spine_01","spine_02","spine_03","clavicle_l","clavicle_r","neck_01"]
ua=B("upperarm_l").head_local
def vsel(c,f): return anyw(f,torso)>0.3 and all(98<v.z<ua.z+14 for v in c) and anyw(f,["upperarm_l","upperarm_r"])<0.6
neckc=Vector((0,B("neck_01").head_local.y+0.5,B("neck_01").head_local.z)); ax=Vector((0,-0.25,1)).normalized()
neckpl=[]
for k in range(20):
    a=2*math.pi*k/20; d=Vector((math.cos(a),math.sin(a)*0.9,0)); d=(d-ax*d.dot(ax)).normalized()
    r=8.5+(3.5*abs(math.sin(a)) if math.sin(a)<0 else 0); neckpl.append((neckc+d*r,d))
neck=(neckpl,lambda c:(c-neckc).length<22 and c.z>neckc.z-14)
cz=ua.z-12; dpl=[((0,0,cz+9),(0.83,0,0.56)),((0,0,cz+9),(-0.83,0,0.56)),((0,0,cz-12),(0.85,0,-0.53)),((0,0,cz-12),(-0.85,0,-0.53))]
dia=(dpl,lambda c:c.y<-3 and abs(c.x)<15 and cz-16<c.z<cz+12)
cuts=[((0,0,101),(0,0,-1)),((ua.x-3,0,ua.z),(1,0,0.55)),((-ua.x+3,0,ua.z),(-1,0,0.55))]
ob=ns['make_shell']("Agrippa_vest",body,rig,vsel,offset=0.6,thick=0,subd=0,coll=coll,cuts=cuts,holes=[neck,dia])
finish(ob,"leather",0.45); built.append(ob.name)
# ---------- sleeves + bracers + legwraps
for s in "lr":
    kill(f"Agrippa_sleeve_{s}")
    ob=ns['make_shell'](f"Agrippa_sleeve_{s}",body,rig,lambda c,f,s=s: anyw(f,[f"upperarm_{s}",f"lowerarm_{s}"])>0.4 and anyw(f,[f"hand_{s}"])<0.2,offset=0.5,thick=0,subd=0,coll=coll,
        cuts=[bone_cut(f"upperarm_{s}",0.08,True),bone_cut(f"lowerarm_{s}",0.93,False)])
    finish(ob,"wrap",0.3); built.append(ob.name)
    kill(f"Agrippa_bracer_{s}")
    ob=ns['make_shell'](f"Agrippa_bracer_{s}",body,rig,lambda c,f,s=s: anyw(f,[f"lowerarm_{s}"])>0.3 and anyw(f,[f"hand_{s}"])<0.3,offset=1.1,thick=0,subd=0,coll=coll,
        cuts=[bone_cut(f"lowerarm_{s}",0.70,True),bone_cut(f"lowerarm_{s}",0.92,False)])
    finish(ob,"gold",0.5); built.append(ob.name)
    kill(f"Agrippa_legwrap_{s}")
    ob=ns['make_shell'](f"Agrippa_legwrap_{s}",body,rig,lambda c,f,s=s: anyw(f,[f"calf_{s}"])>0.3,offset=0.6,thick=0,subd=0,coll=coll,
        cuts=[bone_cut(f"calf_{s}",0.06,True),bone_cut(f"calf_{s}",0.88,False)])
    finish(ob,"wrap",0.4); built.append(ob.name)
# ---------- belt
kill("Agrippa_belt")
ob=ns['make_shell']("Agrippa_belt",body,rig,lambda c,f: anyw(f,torso)>0.3 and anyw(f,["upperarm_l","upperarm_r"])<0.3,offset=1.7,thick=0,subd=0,coll=coll,
    cuts=[((0,0,100.5),(0,0,-1)),((0,0,110),(0,0,1))])
finish(ob,"leather",0.7); built.append(ob.name)
# ---------- aprons (front/back)
def surf_y(x,z,side):
    # side -1 front, +1 back: extreme body y at (x,z) along y
    o=Vector((x,side*80,z)); hit,n,fi,d=BVH.ray_cast(o,Vector((0,-side,0)),160)
    return hit.y if hit else None
def apron(name,side,top,bot,w0,w1):
    zs=list(np.linspace(top,bot,16)); cols=13
    ycache={}
    def xs(z):
        t=(top-z)/(top-bot); w=w0+(w1-w0)*t; return list(np.linspace(-w/2,w/2,cols))
    prev=[None]*cols
    def yf(x,z,r):
        c=int(round((x/( (w0+(w1-w0)*((top-z)/(top-bot)))/2)+1)*(cols-1)/2))
        y=surf_y(x,z,side)
        need=(y+side*2.0) if y is not None else None
        p=prev[c]
        if p is None: v=need if need is not None else side*12
        else:
            v=p if need is None else (min(p,need) if side<0 else max(p,need))
        prev[c]=v; return v
    def wf(p):
        if p.z>96: return {"pelvis":1.0}
        k=min(1,(96-p.z)/25)
        return {"pelvis":1-0.6*k,"thigh_l":0.3*k*(1.6 if p.x>0 else 0.4),"thigh_r":0.3*k*(1.6 if p.x<0 else 0.4)}
    ob=grid_panel(name,zs,xs,yf,coll,wf); return ob
ob=apron("Agrippa_apron_front",-1,104,66,26,30); finish(ob,"leather",0.5); built.append(ob.name)
ob=apron("Agrippa_apron_back",1,104,70,28,32); finish(ob,"plaid",0.4); built.append(ob.name)
# ---------- kilt strips at the sides
kill("Agrippa_kilt")
verts=[];fc=[]
zs=np.linspace(104,72,12)
for side in (1,-1):
    for k in range(5):
        a0=math.radians(52+k*16); a1=a0+math.radians(14)
        base=len(verts); cols=4
        prevr=[0]*cols
        for r,z in enumerate(zs):
            for c,a in enumerate(np.linspace(a0,a1,cols)):
                d=Vector((side*math.sin(a),-math.cos(a),0))
                o=Vector((0,0,z))+d*60; hit,n,fi,dd=BVH.ray_cast(o,-d,60)
                rad=(hit-Vector((0,0,z))).length+2.3 if hit else prevr[c]
                rad=max(rad,prevr[c]); prevr[c]=rad
                flare=1+0.10*(104-z)/32
                p=Vector((0,0,z))+d*rad*flare; verts.append(p[:])
        for r in range(len(zs)-1):
            for c in range(cols-1):
                a=base+r*cols+c; fc.append([a,a+1,a+cols+1,a+cols])
me=bpy.data.meshes.new("Agrippa_kilt"); me.from_pydata(verts,[],fc); me.update()
ob=bpy.data.objects.new("Agrippa_kilt",me); coll.objects.link(ob); ob.parent=rig
def kw(p):
    if p.z>96: return {"pelvis":1.0}
    k=min(1,(96-p.z)/24); s="l" if p.x>0 else "r"
    return {"pelvis":1-0.7*k, f"thigh_{s}":0.7*k}
weights_from_body(ob,override=kw); finish(ob,"plaid",0.25); built.append(ob.name)
# ---------- medallion disc
kill("Agrippa_medallion")
yb=surf_y(0,105.5,-1)
bm=bmesh.new(); bmesh.ops.create_circle(bm,cap_ends=True,segments=48,radius=6.2,matrix=Matrix.Translation((0,yb-2.6,105.5))@Matrix.Rotation(math.radians(90),4,'X'))
me=bpy.data.meshes.new("Agrippa_medallion"); bm.to_mesh(me); bm.free()
ob=bpy.data.objects.new("Agrippa_medallion",me); coll.objects.link(ob); ob.parent=rig
weights_from_body(ob,override=lambda p:{"pelvis":1.0}); finish(ob,"gold",0.8,2); built.append(ob.name)
bpy.app.driver_namespace['ag_built']=built
