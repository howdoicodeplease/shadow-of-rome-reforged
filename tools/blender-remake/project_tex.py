# Project the original character's textures onto remake pieces by nearest-surface lookup.
import bpy, numpy as np, os
from mathutils import Vector
from mathutils.bvhtree import BVHTree
TEXDIR=r"E:\shadow of rome recomp\mods\remastered-textures\textures"
OUT=r"E:\shadow of rome recomp\blender\tex\agrippa"
_texcache={}
def tex(tid):
    if tid not in _texcache:
        im=bpy.data.images.load(os.path.join(TEXDIR,tid+".png"),check_existing=True)
        a=np.array(im.pixels[:],dtype=np.float32).reshape(im.size[1],im.size[0],4)
        _texcache[tid]=a
    return _texcache[tid]
def build_source(parts):
    dg=bpy.context.evaluated_depsgraph_get()
    V=[];T=[];TUV=[];TID=[]
    for pn in parts:
        ob=bpy.data.objects[pn]; e=ob.evaluated_get(dg); me=e.to_mesh(); me.calc_loop_triangles()
        uv=me.uv_layers.active.data; base=len(V)
        V+=[(ob.matrix_world@v.co)[:] for v in me.vertices]
        for t in me.loop_triangles:
            T.append([base+i for i in t.vertices]); TUV.append([uv[l].uv[:] for l in t.loops])
            TID.append(ob.data.materials[t.material_index].name[:16])
        e.to_mesh_clear()
    V=np.array(V); bvh=BVHTree.FromPolygons([Vector(v) for v in V],T)
    return dict(V=V,T=np.array(T),TUV=np.array(TUV),TID=TID,bvh=bvh)
def piece_geom(ob):
    st=[(m,m.show_viewport) for m in ob.modifiers if m.type in ('SOLIDIFY','SUBSURF')]
    for m,_ in st: m.show_viewport=False
    dg=bpy.context.evaluated_depsgraph_get(); dg.update(); e=ob.evaluated_get(dg); me=e.to_mesh(); me.calc_loop_triangles()
    P=np.array([(ob.matrix_world@v.co)[:] for v in me.vertices])
    NRM=np.array([(ob.matrix_world.to_3x3()@v.normal).normalized()[:] for v in me.vertices])
    uv=me.uv_layers.active.data
    tris=[(list(t.vertices),[uv[l].uv[:] for l in t.loops]) for t in me.loop_triangles]
    e.to_mesh_clear()
    for m,s in st: m.show_viewport=s
    return P,tris,NRM
def body_bvh():
    h=bpy.data.objects["Agrippa_body"]
    mask=[m for m in h.modifiers if m.type=='MASK'][0]; mask.show_viewport=True
    dg=bpy.context.evaluated_depsgraph_get(); e=h.evaluated_get(dg); me=e.to_mesh()
    V=[(h.matrix_world@v.co) for v in me.vertices]; F=[list(p.vertices) for p in me.polygons]
    e.to_mesh_clear(); return BVHTree.FromPolygons(V,F)
def project(ob,src,res=1024,brightness=2.0,maxd=8.0,bbvh=None,ray=7.0,radial=None):
    P,tris,NRM=piece_geom(ob)
    if bbvh is None: bbvh=body_bvh()
    pts=[];pix=[];nrms=[]
    for vi,uvs in tris:
        uvs=np.array(uvs)*res; a,b,c=uvs
        x0=int(max(0,np.floor(min(a[0],b[0],c[0])))); x1=int(min(res-1,np.ceil(max(a[0],b[0],c[0]))))
        y0=int(max(0,np.floor(min(a[1],b[1],c[1])))); y1=int(min(res-1,np.ceil(max(a[1],b[1],c[1]))))
        if x1<x0 or y1<y0: continue
        xs,ys=np.meshgrid(np.arange(x0,x1+1)+0.5,np.arange(y0,y1+1)+0.5)
        v0=b-a; v1=c-a; d00=v0@v0; d01=v0@v1; d11=v1@v1; den=d00*d11-d01*d01
        if abs(den)<1e-12: continue
        px=xs-a[0]; py=ys-a[1]
        d20=px*v0[0]+py*v0[1]; d21=px*v1[0]+py*v1[1]
        l1=(d11*d20-d01*d21)/den; l2=(d00*d21-d01*d20)/den; l0=1-l1-l2
        m=(l0>=-0.02)&(l1>=-0.02)&(l2>=-0.02)
        if not m.any(): continue
        A,Bp,C=P[vi[0]],P[vi[1]],P[vi[2]]
        q=l0[m][:,None]*A+l1[m][:,None]*Bp+l2[m][:,None]*C
        nq=l0[m][:,None]*NRM[vi[0]]+l1[m][:,None]*NRM[vi[1]]+l2[m][:,None]*NRM[vi[2]]
        nrms.append(nq)
        pts.append(q); pix.append(np.stack([xs[m].astype(int),ys[m].astype(int)],1))
    pts=np.concatenate(pts); pix=np.concatenate(pix); nrms=np.concatenate(nrms)
    out=np.zeros((res,res,4),np.float32)
    bvh=src['bvh']; V=src['V']; T=src['T']; TUV=src['TUV']; TID=src['TID']
    for k in range(len(pts)):
        pk=Vector(pts[k]); nk=Vector(nrms[k])
        if nk.length<1e-6: nk=Vector((0,0,1))
        nk.normalize()
        bq=bbvh.find_nearest(pk) if radial is None else (None,)
        if radial is not None:
            best=None
            for (sa,sb) in radial:
                ab=sb-sa; t=max(0.0,min(1.0,(pk-sa).dot(ab)/ab.dot(ab))); cp=sa+ab*t
                dd=(pk-cp).length
                if best is None or dd<best[0]: best=(dd,cp)
            rv=pk-best[1]
            if rv.length>1e-4: nk=rv.normalized()
        if bq[0] is not None:
            dvec=pk-bq[0]
            if dvec.length>0.2 and dvec.dot(nk)<0: nk=-nk
            elif dvec.length<=0.2 and bq[1].dot(nk)<0: nk=-nk
        hit=bvh.ray_cast(pk+nk*ray,-nk,ray+maxd)
        if hit[0] is not None and (hit[0]-pk).length<maxd: loc,fi=hit[0],hit[2]
        else:
            loc,n,fi,d=bvh.find_nearest(pk,maxd)
            if loc is None: continue
        a,b,c=V[T[fi]]; p=np.array(loc[:])
        v0=b-a; v1=c-a; v2=p-a
        d00=v0@v0; d01=v0@v1; d11=v1@v1; d20=v2@v0; d21=v2@v1; den=d00*d11-d01*d01
        if den<=1e-12: continue
        l1=(d11*d20-d01*d21)/den; l2=(d00*d21-d01*d20)/den; l0=1-l1-l2
        uv=l0*TUV[fi][0]+l1*TUV[fi][1]+l2*TUV[fi][2]
        im=tex(TID[fi]); h,w=im.shape[:2]
        u=uv[0]%1.0; v=uv[1]%1.0
        x=u*w-0.5; y=v*h-0.5; xi=int(np.floor(x)); yi=int(np.floor(y)); fx=x-xi; fy=y-yi
        xi0=xi%w; xi1=(xi+1)%w; yi0=yi%h; yi1=(yi+1)%h
        col=(im[yi0,xi0]*(1-fx)*(1-fy)+im[yi0,xi1]*fx*(1-fy)+im[yi1,xi0]*(1-fx)*fy+im[yi1,xi1]*fx*fy)
        out[pix[k,1],pix[k,0],:3]=np.clip(col[:3]*brightness,0,1); out[pix[k,1],pix[k,0],3]=1
    # dilate 8 px
    for _ in range(8):
        m=out[...,3]==0
        if not m.any(): break
        acc=np.zeros_like(out); cnt=np.zeros(out.shape[:2])
        for dx,dy in ((1,0),(-1,0),(0,1),(0,-1)):
            s=np.roll(np.roll(out,dy,0),dx,1); has=s[...,3]>0
            acc[has]+=s[has]; cnt+=has
        fill=m&(cnt>0)
        out[fill]=acc[fill]/cnt[fill][:,None]; out[fill,3]=1
    name=ob.name+"_col"
    img=bpy.data.images.get(name)
    if img is None or img.size[0]!=res: 
        if img: bpy.data.images.remove(img)
        img=bpy.data.images.new(name,res,res,alpha=True)
    img.colorspace_settings.name='sRGB'
    img.pixels.foreach_set(out.ravel())
    img.filepath_raw=os.path.join(OUT,name+".png"); img.file_format='PNG'; img.save()
    return img,int((out[...,3]>0).sum())
