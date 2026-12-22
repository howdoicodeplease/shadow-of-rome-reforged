"""Works out real lights for a level from the light stored in it.

    python3 fit.py --dumps DIR --out DIR AREA...

DIR/AREA is what `SOR_RT_DUMP=DIR/AREA` wrote (rt/level_dump.rs): the level's
triangles with their stored light, its textures and the game's own light list.
The result, one AREA.json each, is turned into rt/relight_areas.txt by list.py.

Outdoors the sun and sky are matched to how much of the level is how bright;
indoors flames and lamps are picked one at a time, each time the one that
explains most of the stored light that is still missing.
Needs numpy, scipy and embreex.
"""
import sys,time,json,os
from level import *
from embreex import rtcore_scene as rs
from embreex.mesh_construction import TriangleMesh
from scipy.optimize import nnls
rng=np.random.default_rng(1)
LUM=np.array([.2126,.7152,.0722],np.float32)
def unit(v): return v/np.maximum(np.linalg.norm(v,axis=-1,keepdims=True),1e-9)
def cosdir(n,m):
    d=rng.normal(size=(len(n),m,3)).astype(np.float32);d=unit(d)+n[:,None]*1.0001
    return unit(d)
class Scene:
    def __init__(s,t):
        s.t=t;keep=t['K']>=.35   # mostly see-through (fences, leaves): let light by
        s.ids=np.nonzero(keep)[0]
        s.sc=rs.EmbreeScene();s.m=TriangleMesh(s.sc,t['P'][s.ids].astype(np.float32))
    def hit(s,o,d):
        o=np.ascontiguousarray(o.reshape(-1,3),np.float32);d=np.ascontiguousarray(d.reshape(-1,3),np.float32)
        r=s.sc.run(o,d,output=1)
        p=r['primID'];h=p>=0
        return np.where(h,s.ids[np.where(h,p,0)],-1),np.where(h,r['tfar'],1e9)
    def free(s,o,d,far):
        _,t=s.hit(o,d);return t>=np.broadcast_to(far,t.shape)-1
def missing(sc,p,m=32):
    d=unit(rng.normal(size=(len(p),m,3)).astype(np.float32));d[...,1]=np.abs(d[...,1])
    h,_=sc.hit(np.repeat(p.astype(np.float32),m,0),d);return (h.reshape(len(p),m)<0).mean(1)
def sides(sc,L,inside,gens=5,n=60000):
    """which side of each triangle the air is on, by walking through the level's air"""
    t=sc.t;N=len(t['S']);votes=np.zeros((N,2))
    air=np.concatenate([L['eye'][None]]+[p[0][None,:3]+[0,30,0] for p in L['pts']]).astype(np.float32)
    for g in range(gens):
        o=air[rng.integers(len(air),size=n)];d=unit(rng.normal(size=(n,3)).astype(np.float32))
        h,dist=sc.hit(o,d);ok=(h>=0)&(dist<9000)&(dist>1);h=h[ok];d=d[ok];p=o[ok]+d*dist[ok][:,None]
        front=(d*t['N'][h]).sum(1)<0
        w=1/(1+g)
        np.add.at(votes,(h,np.where(front,0,1)),w)
        n_=t['N'][h]*np.where(front,1,-1)[:,None]
        air=p+n_*rng.uniform(20,200,size=(len(p),1))
        # keep the new air points on this side of anything
        q,dd=sc.hit(p+n_*2,n_);air=np.where((dd<250)[:,None],p+n_*np.minimum(dd,1e4)[:,None]*.5,air).astype(np.float32)
        if inside:
            # a room: stay in it, the light outside is none of its
            k=missing(sc,air,12)<.45
            if k.sum()>200: air=air[k]
    seen=votes.sum(1)>0
    return np.where(votes[:,0]>=votes[:,1],1.,-1.),seen,votes.sum(1),air
def fall(x): return np.clip(1-x*x,0,1)**2/(1+25*x*x)
def solve(name,verbose=True,NS=9000,MAXL=60):
    global rng;rng=np.random.default_rng(1);t0=time.time()
    G,T,L=load(os.path.join(DUMPS,name));t=tris(G,T,L['eye']);sc=Scene(t)
    # under a roof, or under the sky? (what the camera and the lamps see above)
    around=(L['eye'][None]+unit(rng.normal(size=(60,3)))*rng.uniform(0,250,(60,1))*[1,.3,1]).astype(np.float32)
    inside=bool(np.median(missing(sc,around))<.12)
    sg,seen,votes,air=sides(sc,L,inside)
    N=t['N']*sg[:,None]
    # samples: near corners, where the stored light is defined
    w=np.sqrt(np.minimum(t['S'],4e5))*seen*(t['K']>.35)*np.minimum(votes,6)
    idx=rng.choice(len(w),NS,p=w/w.sum())
    b=rng.dirichlet([.7]*3,NS)*.85+.05
    P=(t['P'][idx]*b[:,:,None]).sum(1);C=(t['C'][idx]*b[:,:,None]).sum(1);n=N[idx]
    o=(P+n*4).astype(np.float32)
    # light bounced here from everything the ray sees, as stored; sky share
    M=64;d=cosdir(n,M);h,dist=sc.hit(np.repeat(o,M,0),d)
    h=h.reshape(NS,M);miss=h<0
    rho=np.minimum(t['A']*1.0,.8);mean=t['C'].mean(1)*rho
    # back sides (seen from outside) are black
    G_=np.where(miss[...,None],0,mean[h]).mean(1)
    up=d[...,1];S=(miss*np.clip((up+.1)/.2,0,1)*.7+miss*.3).mean(1)
    D=C-np.minimum(G_,C*.9)          # what direct light must give
    y=D@LUM; lum=C@LUM
    W=1/(lum+.02)**(.75 if inside else .6)
    # firelight painted on a wall is a small patch, but it is what one sees
    W=W*(1+2.5*np.clip((C[:,0]/np.maximum(C[:,1]+C[:,2],.02)-.9)/.6,0,1)*(lum>.08))
    base_err=((lum**.4545)*1).std()
    cand=[];cols=[]
    def add(kind,data,col,cost=1.0):
        cand.append((kind,data,cost));cols.append(col.astype(np.float32))
    add('sky',None,S)
    # the sun: the light file's, else the direction whose shadows match best
    dirs=[l[:3] for l in L['inf']]
    air=air[air[:,1]<L['eye'][1]+(900 if inside else 1500)]
    up_=S>.02
    if S.mean()>.01 and not inside:
        k=300;i=np.arange(k)+.5;ph=np.arccos(1-i/k);th=np.pi*(1+5**.5)*i
        grid=np.stack([np.cos(th)*np.sin(ph),np.cos(ph),np.sin(th)*np.sin(ph)],1)
        grid=grid[grid[:,1]>.12]
        dirs+=list(grid)
    for j,dd in enumerate(dirs):
        dd=np.asarray(dd,np.float32);nd=np.clip(n@dd,0,None)
        v=np.zeros(NS,bool);a=nd>0
        v[a]=sc.free(o[a],np.tile(dd,(a.sum(),1)),1e8)
        add('sun',dd,nd*v,1.0 if j<len(L['inf']) else .9)
    nl=len(cand)
    def lamp(p,Rs,kind,cost,data=None):
        v=p-P;dist=np.linalg.norm(v,axis=1);l=v/np.maximum(dist,1)[:,None];nd=np.clip((l*n).sum(1),0,None)
        a=(dist<max(Rs))&(nd>0)
        if a.sum()<8: return
        vis=np.zeros(NS,np.float32);vis[a]=sc.free(o[a],(p-o[a])/np.linalg.norm(p-o[a],axis=1)[:,None],np.linalg.norm(p-o[a],axis=1)-12)
        for R in Rs:
            c=nd*vis*fall(dist/R)
            if (c>.02).sum()>=6: add(kind,(p,R,data),c,cost)
    for q,k in L['pts']:
        p=q[:3]+np.array([0,40 if k=='Fire' else 0,0]);e=q[4]
        lamp(p.astype(np.float32),[e*1.3,e*2,e*3.2,e*5],'fire' if k=='Fire' else 'point',1.0 if k=='Fire' else .8,q)
    # places in the air for lamps the room implies
    bright=np.clip(D@LUM,0,None)*W
    apick=air[rng.choice(len(air),min(len(air),3000),replace=False)]
    cell=np.unique(np.round(apick/220).astype(int),axis=0,return_index=True)[1]
    apick=apick[cell]
    if len(apick)>700: apick=apick[rng.choice(len(apick),700,replace=False)]
    # not so near a floor or wall that it burns a spot into it
    near=[]
    for d in np.concatenate([np.eye(3),-np.eye(3)]).astype(np.float32): near.append(sc.hit(apick.astype(np.float32),np.tile(d,(len(apick),1)))[1])
    near=np.array(near);apick=apick[(near.min(0)>45)&(near[4]>110)]
    for p in apick: lamp(p,[400,800,1600,3200],'lamp',.55)
    A=np.stack(cols,1);cost=np.array([c[2] for c in cand],np.float32)
    # greedy choice, all strengths solved again after each
    Aw=A*W[:,None];yw=y*W;nrm=np.linalg.norm(Aw,axis=0)+1e-6
    day=False;act=[];x=np.zeros(0);res=yw.copy();e0=(yw**2).sum();hist=[]
    suns=[i for i in range(len(cand)) if cand[i][0]=='sun'];sun_note=''
    if suns:
        def rn(ix): q,r=nnls(Aw[:,ix],yw);return r*r/e0,q
        r0,_=rn([0]);sc_=[(rn([0,i]),i) for i in suns];best=min(sc_,key=lambda a:a[0][0])
        file=[a for a in sc_ if a[1]-1<len(L['inf']) and a[0][1][1]>0]
        pick=best
        if file:
            f=min(file,key=lambda a:a[0][0])
            if (r0-f[0][0])>=.5*(r0-best[0][0]): pick=f
        sun_note=f"sky only {1-r0:.2f} best sun {1-best[0][0]:.2f} {np.round(cand[best[1]][1],2)} file {[(round(float(1-a[0][0]),2),np.round(cand[a[1]][1],2).tolist()) for a in file]}"
        onfile=pick[1]-1<len(L['inf'])
        if r0-pick[0][0]>(.01 if onfile else .05): act=[0,pick[1]]
        x,_=nnls(Aw[:,act],yw);res=yw-Aw[:,act]@x
        # Painted shadows never line up with real ones, so least squares would
        # wash the sun out: match how much of the level is how bright instead.
        if len(act)==2 and not inside:
            sv=A[:,act[1]];qs=np.linspace(.03,.97,60);w_=1.0
            tq=np.quantile(lum**.4545,qs);best_=None;bn=np.minimum(G_,C*.9)@LUM
            for a_ in np.geomspace(.01,1.2,28):
                for b_ in [0]+list(np.geomspace(.03,5,34)):
                    e=np.abs(np.quantile((bn+a_*S+b_*sv)**.4545,qs)-tq).mean()
                    if best_ is None or e<best_[0]: best_=(e,a_,b_)
            quant=best_;day=best_[2]>.12
            if day:
                x=np.array(best_[1:]);res=yw-Aw[:,act]@x
                sun_note+=f' quantile fit {np.round(best_,3)}'
    if 1: cost[[i for i in range(len(cand)) if cand[i][0]=='lamp']]=(0 if x[1]>.35 else .4) if day else (.55 if inside else .3)
    MAXL=24 if inside else 32
    while len(act)<MAXL:
        g=(Aw.T@res)/nrm
        gain=np.where(g>0,g*g,0)*cost
        gain[act]=0;gain[suns]=0
        # one range per place
        for a in act:
            if cand[a][0] in('lamp','fire','point'):
                pa=cand[a][1][0]
                for i in range(nl,len(cand)):
                    if np.linalg.norm(cand[i][1][0]-pa)<150: gain[i]=0
        j=int(gain.argmax())
        if gain[j]<e0*(.0015 if cand[j][0]!='lamp' else .001): break
        act.append(j)
        if day:
            x2,_=nnls(Aw[:,act[2:]],yw-Aw[:,act[:2]]@x[:2]);x=np.concatenate([x[:2],x2])
        else: x,_=nnls(Aw[:,act],yw)
        res=yw-Aw[:,act]@x
        hist.append((cand[j][0],1-(res**2).sum()/e0))
    keep=[i for i in range(len(act)) if x[i]>1e-4];act=[act[i] for i in keep]
    X=np.stack([nnls(Aw[:,act],D[:,c]*W)[0] for c in range(3)],1) if act else np.zeros((0,3))
    if day and len(act)>1:
        # colours: of the shade and of what the sun adds to it
        sun_=A[:,act[1]]>.45;sh=A[:,act[1]]<.02
        cs=np.median(C[sh]/np.maximum(lum[sh],1e-3)[:,None],0) if sh.sum()>50 else np.ones(3)
        cl=np.median(C[sun_]/np.maximum(lum[sun_],1e-3)[:,None],0) if sun_.sum()>50 else np.ones(3)
        a_,b_=x[:2];cl=np.maximum((cl*(a_*.8+b_)-cs*a_*.8)/b_,.3)
        X[0]=cs/(cs@LUM)*a_;X[1]=cl/(cl@LUM)*b_
        if len(act)>2: X[2:]=np.stack([nnls(Aw[:,act[2:]],D[:,c]*W-Aw[:,act[:2]]@X[:2,c])[0] for c in range(3)],1)
    pred=A[:,act]@X+np.minimum(G_,C*.9) if act else G_
    if inside:
        # Rooms the least squares left dark: the lamp that brings the picture
        # closest, as the eye sees it, for as long as one does.
        eye_=lambda v: np.clip(v,0,None)**.4545
        cell=np.unique(np.round(P/600).astype(int),axis=0,return_inverse=True)[1].reshape(-1);nc=cell.max()+1
        lampi=np.array([i for i in range(nl,len(cand)) if cand[i][0]!='fire']);bad=set()
        for _ in range(60):
            pl=pred@LUM;now=np.abs(eye_(lum)-eye_(pl))
            short=np.bincount(cell,(eye_(lum)-eye_(pl)).clip(0),nc);cnt=np.bincount(cell,minlength=nc)
            order=[c for c in np.argsort(-short) if cnt[c]>=12 and c not in bad]
            order=[c for c in order if np.median(pl[cell==c])<.5*np.median(lum[cell==c])]
            if not order or len(act)>=60: break
            m=cell==order[0];best=None
            reach=lampi[(A[np.ix_(m,lampi)]>.04).mean(0)>.3] if len(lampi) else []
            for i in reach:
                c=A[:,i];k=m&(c>.04);st=np.median((lum[k]-pl[k]).clip(0)/c[k])
                for s_ in (st,st*.5):
                    g=(now-np.abs(eye_(lum)-eye_(pl+s_*c))).sum()
                    if best is None or g>best[0]: best=(g,i,s_)
            if best is None or best[0]<=.3: bad.add(order[0]);continue
            hue=np.median(C[m]/np.maximum(lum[m],1e-3)[:,None],0);hue=hue/max(hue@LUM,1e-3)
            act=act+[best[1]];X=np.concatenate([X,(hue*best[2])[None]]);pred=pred+A[:,[best[1]]]*(hue*best[2])
    # Outdoors the shade sees some of the day; every flame of the game lights.
    if day and len(act)>1: X[0]=np.maximum(X[0],.12*X[1])
    a=lum**.4545;p_=np.clip(pred@LUM,0,None)**.4545
    gain=float(np.clip((a.mean()/max(p_.mean(),1e-3))**1.1*1.05,.85,1.4 if inside else 1.25))
    out=dict(area=name,gain=gain,box=[t['P'].reshape(-1,3).min(0).tolist(),t['P'].reshape(-1,3).max(0).tolist()],
      lights=[dict(kind=cand[i][0],at=(np.asarray(cand[i][1][0] if isinstance(cand[i][1],tuple) else (cand[i][1] if cand[i][1] is not None else [0,0,0]))).tolist(),range=float(cand[i][1][1]) if isinstance(cand[i][1],tuple) else 0,color=X[k].tolist()) for k,i in enumerate(act)],
      ambient=G_.mean(0).tolist(),sky_share=float(S.mean()),level=float(np.median(a)),
      corr=float(np.corrcoef(a,p_)[0,1]),err=float(np.abs(a-p_).mean()),err0=float(np.abs(a-np.median(a)).mean()))
    fl=[l for l in out['lights'] if l['kind']=='fire'];lm=lambda c:float(np.dot(c,LUM))
    med=np.median([lm(l['color']) for l in fl]) if fl else 1.2
    floor_=float(np.clip(.6*med,1,3))
    for q,k in L['pts']:
        if k!='Fire': continue
        p=q[:3]+[0,40,0];have=[l for l in fl if np.linalg.norm(np.array(l['at'])-p)<200]
        hue=np.clip(q[5:8],.02,None);g_=lm(hue);hue=hue/g_
        floor_=float(np.clip(g_*(1.3 if q[7]<.2*q[5] else .55),.8,2.4))
        if have:
            l=have[0]
            if lm(l['color'])<floor_: l['color']=(hue*floor_).tolist();l['range']=max(l['range'],q[4]*2)
        else:
            l=dict(kind='fire',at=p.tolist(),range=float(q[4]*2),color=(hue*floor_).tolist());out['lights'].append(l);fl.append(l)
    # Flames are redder than the pale colour the game gives them; where the
    # stored light round one is redder still, that stays.
    for l in fl:
        q=min(L['pts'],key=lambda a:np.linalg.norm(a[0][:3]+[0,40,0]-l['at']))[0]
        h=np.clip(q[5:8]/max(q[5:8].max(),1e-3),.04,1)**(1.5 if q[7]<.3*q[5] else 1.0)
        c=np.array(l['color']);v=lm(c);r=lambda a:a[0]/max(a[2]+a[1],1e-3)
        if r(h)>r(c): l['color']=(h/lm(h)*v).tolist()
    # No light may outshine the brightest the level was drawn round it.
    tot=np.minimum(G_,C*.9)@LUM
    cs=[]
    for l in out['lights']:
        if l['kind'] not in('lamp','fire','point'): 
            cs.append(None);continue
        p=np.array(l['at'],np.float32);v=p-P;di=np.linalg.norm(v,axis=1);nd=np.clip((v*n).sum(1)/np.maximum(di,1),0,None)
        a_=(di<l['range'])&(nd>0);vis=np.zeros(NS,np.float32)
        if a_.any(): vis[a_]=sc.free(o[a_],(p-o[a_])/np.linalg.norm(p-o[a_],axis=1)[:,None],np.linalg.norm(p-o[a_],axis=1)-12)
        cs.append(nd*vis*fall(di/l['range']))
    for _ in range(3):
        full=tot+sum(c*lm(l['color']) for c,l in zip(cs,out['lights']) if c is not None)
        for k,l in enumerate(out['lights']):
            if act and k<len(act) and cs[k] is None: full=full+A[:,act[k]]*lm(l['color'])
        for c,l in zip(cs,out['lights']):
            if c is None: continue
            m=c*lm(l['color'])>.5*full
            if m.sum()<5: continue
            w=np.quantile(lum[m],.85)*1.15/max(np.quantile(full[m],.85)*gain,1e-3)
            if w<1: l['color']=(np.array(l['color'])*max(w,.6)).tolist()
    LO=.45 if inside else .7
    for l in fl:
        if lm(l['color'])<LO: l['color']=(np.array(l['color'])*LO/max(lm(l['color']),1e-3)).tolist()
    # a lamp the solver put where a flame is known is that flame's light
    # window panes: bright pictures with far more stored light than any lamp
    # here gives them
    glow=[]
    if inside or S.mean()<.12:
        tx=np.array([g['tex'] for g in G],dtype=np.uint64)[t['X'][idx]]
        br=t['A'][idx]@LUM
        for q in np.unique(tx):
            m=tx==q
            if m.sum()<4 or q==0: continue
            have=np.median(lum[m]);give=np.median(np.clip(pred@LUM,0,None)[m])
            if have>.55 and br[m].mean()*have>.12 and have>3*give: glow.append(('%x'%q,round(float(have),2),round(float(give),2),round(float(br[m].mean()),2)))
    # panes in a texture with other things: small, evenly bright, and far
    # brighter than what is round them
    panes=[]
    if inside:
        c=t['C'];f=np.nonzero((np.ptp(c,axis=1).max(1)<1e-6)&(c[:,0,1]>=(100/128)**2.2)&(t['S']<4e4))[0]
        by={}
        for i in f:
            q=G[t['X'][i]]['tex'];im=T.get(q)
            if im is None or q in [int(g[0],16) for g in glow]: continue
            uv=rng.dirichlet([1,1,1],24)@t['U'][i];h_,w_=im.shape[:2]
            a_=((im[(uv[:,1]*h_).astype(int)%h_,(uv[:,0]*w_).astype(int)%w_,:3]/255.)**2.2@LUM).mean()
            near=lum[np.linalg.norm(P-t['P'][i].mean(0),axis=1)<500]
            if len(near)>=8: by.setdefault(q,[]).append((a_,a_*(c[i,0]@LUM)/max(np.median(near)*.1,1e-4)))
        for q,v in by.items():
            v=np.array(v);v=v[v[:,0]>.4]
            if len(v)>3 and np.median(v[:,1])>50: panes.append(('%x'%q,len(v),round(float(np.median(v[:,0])),2),round(float(np.median(v[:,1])),1)))
    out['panes']=[g[0] for g in panes]
    out['glow']=[g[0] for g in glow];out['inside']=inside
    if verbose:
        print(f"{name} {'in' if inside else 'out'} S {S.mean():.2f} level {out['level']:.2f} err {out['err']:.3f} (flat {out['err0']:.3f}) corr {out['corr']:.2f} gain {gain:.2f} cand {len(cand)} seen {seen.mean():.2f} {time.time()-t0:.0f}s")
        print('  ',sun_note);print('   glow',glow,'panes',panes)
        for l in out['lights']: print('  ',l['kind'],np.round(l['at'],2),round(l['range']),np.round(l['color'],3))
    return out
if __name__=='__main__':
    import argparse
    ap=argparse.ArgumentParser();ap.add_argument('--dumps',required=True);ap.add_argument('--out',required=True);ap.add_argument('areas',nargs='+')
    a=ap.parse_args();DUMPS=a.dumps;os.makedirs(a.out,exist_ok=True)
    for n in a.areas: json.dump(solve(n),open(os.path.join(a.out,n+'.json'),'w'))
