"""Lights only where one can be seen: flames, candle holders, bright windows,
the open sky and the sun.

    python3 seen.py --dumps DIR --fits FITS --out DIR AREA[=TEXTURE,...] ...

TEXTURE: the picture of a holder whose candles burn (sor-native's candles.rs);
TEXTURE@U:V where in that picture the flame is; glass:TEXTURE more bright
windows, panes:TEXTURE where only its brightest faces are, sky:TEXTURE a
backdrop of the sky that stands close by; sun:file or
sun:X:Y:Z the way to a sun whose painted shadows fit nothing in the level (its
light is matched to how much of the level is how bright); points:no
leaves out the game's own steady lamps; fire:X:Y:Z:RANGE a flame that is not
in the game's light list; pane:X:Y:Z:FX:FZ:RADIUS an opening daylight comes in
at; look:X:Y:Z a place to
match closely (a cutscene's camera); lamp:X:Y:Z:RANGE a lamp nothing in the
level shows, for a place the rest leaves dark; fill:N at most so many lamps where nothing seen explains the stored light
(default 10, 0 for none).
Holders, flames, the game's own lamps and the panes of one window texture each
get one strength per kind from the light stored in the level, as in fit.py;
then every single one may be 0.05 to 2.5 times as strong where the stored light
says so. Rewrites AREA.json from FITS with a `seen` list, which
list.py writes as `new` lines, and prints how much of the stored light it
gives in each part of the level. Where that is under 70% a few of the
solver's lamps stay, soft and weak (`fill`): list.py marks them.
"""
import argparse,json,os
import numpy as np
from scipy.optimize import lsq_linear,nnls
import fit
from fit import Scene,cosdir,fall,load,sides,tris,LUM
eye=lambda v: np.clip(v,0,None)**.4545
# Windows a frame has room for beside the lamps (rt/dynlights.rs).
PANES=12
# As strong as a light of each kind may get: more washes out what it hangs on.
MOST=dict(sky=1.5,sun=6,candles=4,flames=12,points=8,glass=30)
def clusters(p,r=90):
    """groups of points nearer than `r` to each other's middle: index lists"""
    out=[];mid=[]
    for i,q in enumerate(p):
        k=next((k for k,m in enumerate(mid) if np.linalg.norm(m-q)<r),None)
        if k is None: out.append([i]);mid.append(q)
        else: out[k].append(i);mid[k]=p[out[k]].mean(0)
    return out
def windows(t,N,m,most):
    """the panes `m` as discs of light: middle, way into the room, radius"""
    ids=np.nonzero(m)[0];out=[]
    if not len(ids): return out
    p=t['P'][ids].mean(1);way=np.round(np.arctan2(N[ids,0],N[ids,2])/(np.pi/4)).astype(int)%8
    ids=ids[np.abs(N[ids,1])<.7];p=t['P'][ids].mean(1);way=np.round(np.arctan2(N[ids,0],N[ids,2])/(np.pi/4)).astype(int)%8
    for w in np.unique(way):
        k=np.nonzero(way==w)[0];r=150
        while True:
            c=clusters(p[k],r)
            if len(c)<=most: break
            r*=1.4
        for g in c:
            j=ids[k[g]];s=t['S'][j];f=(N[j]*s[:,None]).sum(0);f[1]=0;f/=max(np.linalg.norm(f),1e-6)
            out.append(((t['P'][j].mean(1)*s[:,None]).sum(0)/s.sum()+f*4,f,float(np.sqrt(s.sum()/np.pi))))
    return sorted(out,key=lambda a:-a[2])[:most]
def flames_at(G,tex,u,v):
    """where the point (u,v) of picture `tex` is in the level, with the way its face looks"""
    P=[];N=[]
    for g in G:
        n=len(g['v'])//3
        if g['tex']!=tex or not n: continue
        p=g['v']['p'][:n*3].reshape(n,3,3).astype(float);q=g['v']['uv'][:n*3].reshape(n,3,2).astype(float);q=q-np.floor(q.mean(1))[:,None]
        a,b=q[:,1]-q[:,0],q[:,2]-q[:,0];c=np.array([u,v])-q[:,0];det=a[:,0]*b[:,1]-a[:,1]*b[:,0];ok=np.abs(det)>1e-6;det=np.where(ok,det,1)
        s=(c[:,0]*b[:,1]-c[:,1]*b[:,0])/det;t=(a[:,0]*c[:,1]-a[:,1]*c[:,0])/det;ok&=(s>-.03)&(t>-.03)&(s+t<1.03)
        P+=list((p[:,0]+s[:,None]*(p[:,1]-p[:,0])+t[:,None]*(p[:,2]-p[:,0]))[ok]);N+=list(np.cross(p[:,1]-p[:,0],p[:,2]-p[:,0])[ok])
    return np.array(P).reshape(-1,3),np.array(N).reshape(-1,3)
def solve(name,j,args,NS=9000,M=48,say=print):
    textures=[];spots=[];more=dict(glass=[],panes=[],sky=[],fire=[],pane=[],fill=[],points=[],sun=[],look=[],lamp=[])
    for x in args:
        k,_,v=x.partition(':')
        if k in more: more[k].append(v)
        elif '@' in x: a,_,b=x.partition('@');spots.append((int(a,16),*map(float,b.split(':'))))
        else: textures.append(int(x,16))
    glow=j['glow']+[x for x in more['glass'] if x not in j['glow']];panes=j['panes']+[x for x in more['panes'] if x not in j['panes']];j['new_glow'],j['new_panes']=glow,panes;j['backdrop']=more['sky']
    fit.rng=rng=np.random.default_rng(1)
    G,T,L=load(os.path.join(DUMPS,name));all_=G;G=[g for g in G if '%016x'%g['tex'] not in more['sky']];t=tris(G,T,L['eye']);tex=np.array([g['tex'] for g in G],np.uint64)[t['X']]
    sg,seen,votes,_=sides(Scene(t),L,j['inside']);N=t['N']*sg[:,None]
    holder=np.isin(tex,np.array(textures,np.uint64))
    one=np.ptp(t['U'],axis=1).max(1)<.004
    even=((np.ptp(t['C'],axis=1).max(1)<1e-6)|one)&(t['C'][:,:,1].min(1)>=(100/128)**2.2)
    # Panes nobody listed: upright, one texel, very bright.
    k=even&one&(t['C'][:,:,1].min(1)>=(150/128)**2.2)&(t['S']<4e5)&(np.abs(N[:,1])<.7)
    for x in np.unique(tex[k]):
        x_='%016x'%x
        if t['S'][k&(tex==x)].sum()>3000 and x_ not in glow+panes+more['sky']: panes.append(x_)
    glass=[]
    lit=glow+panes;n_lit=sum((tex==np.uint64(int(q,16))).any() for q in lit)
    for q in lit:
        m=(tex==np.uint64(int(q,16)))&~holder&(seen|True)
        if q in panes: m&=even
        w=windows(t,N,m,max(2,PANES//max(n_lit,1)))
        if w: glass.append((q,m,w))
    # A holder stands out from its wall: its candle burns a little further out.
    wall=[];lone=[]
    if holder.any():
        for c in clusters(t['P'][holder].mean(1)):
            m=np.nonzero(holder)[0][c];q=t['P'][m].reshape(-1,3)
            out=(N[m]*t['S'][m,None]).sum(0);out[1]=0;k=int(np.abs(out).argmax());out=np.eye(3)[k]*np.sign(out[k])
            p=t['P'][m].mean(1).mean(0)+out*9;p[1]=q[:,1].max()-4;wall.append(p)
    for tx,u,v in spots:
        q,out=flames_at(all_,tx,u,v)
        for c in clusters(q,20):
            k=out[c].sum(0);k[1]=0;p=q[c].mean(0)
            if np.linalg.norm(k)>1:
                k/=np.linalg.norm(k);o=np.array([p+k*2,p-k*2],np.float32);_,far=Scene(t).hit(o,np.array([k,-k],np.float32));p=p+k*(9 if far[0]>=far[1] else -9)
            wall.append(p)
    flames=[(np.array(list(map(float,x.split(':')))[:3]),np.array([1,.55,.22]),float(x.split(':')[3])/2.6) for x in more['fire']]
    flames+=[(p[:3]+[0,40,0],np.maximum(p[5:8],max(.2*max(p[5:8]),.02)),p[4]) for p,k in L['pts'] if k=='Fire']
    for x in more['pane']:
        x=list(map(float,x.split(':')));glass.append(('opening',np.zeros(len(tex),bool),[(np.array(x[:3]),np.array([x[3],0,x[4]]),x[5])]))
    # The game's own steady lamps, where none of the above stands.
    if 'no' not in more['points']:
        have=[np.array(p) for p in wall]+[p for p,_,_ in flames]
        for p,k in L['pts']:
            if k!='Steady' or any(np.linalg.norm(p[:3]-q)<130 for q in have): continue
            if any(np.linalg.norm(p[:3]-w[0])<150+w[2] for g in glass for w in g[2]): continue
            lone.append((p[:3],np.clip(p[5:8],.02,None),p[4]))
    lone+=[(np.array(list(map(float,x.split(':')[:3]))),np.ones(3),float(x.split(':')[3])/3) for x in more['lamp']]
    solid=~holder
    for _,m,_ in glass: solid&=~m
    rest={k:v[solid] for k,v in t.items()};sc=Scene(rest)
    w=np.sqrt(np.minimum(t['S'],4e5))*seen*(t['K']>.35)*np.minimum(votes,6)*solid;w/=w.sum()
    # Places to look at closely (where the player starts, and `look`): what is in
    # sight from there gets samples of its own.
    looks=[np.array(L['eye'],float)[:3]]+[np.array(list(map(float,v.split(':')))) for v in more['look']];every=Scene(t);near=0
    for q in looks:
        mid=t['P'].mean(1);v=q-mid;d=np.linalg.norm(v,axis=1);k=(d<1100)&solid;f=np.zeros(len(d),bool)
        side=np.where((N*v).sum(1)<0,-1,1);n_=N*side[:,None];f[k]=every.free((mid+n_*4).astype(np.float32)[k],(v/np.maximum(d,1)[:,None]).astype(np.float32)[k],np.maximum(d-8,1).astype(np.float32)[k])
        N[f]=n_[f];z=np.sqrt(np.minimum(t['S'],4e5))*f/np.maximum(d,150);near=near+z/max(z.sum(),1e-9)
    if looks: w=w*(1-min(.12*len(looks),.4))+near/len(looks)*min(.12*len(looks),.4)
    idx=rng.choice(len(w),NS,p=w/w.sum());b=rng.dirichlet([.7]*3,NS)*.85+.05
    P=(t['P'][idx]*b[:,:,None]).sum(1);C=(t['C'][idx]*b[:,:,None]).sum(1);n=N[idx];o=(P+n*4).astype(np.float32)
    d=cosdir(n,M);h,_=sc.hit(np.repeat(o,M,0),d);h=h.reshape(NS,M);miss=h<0
    bounce=np.where(miss[...,None],0,(rest['C'].mean(1)*np.minimum(rest['A'],.8))[h]).mean(1)
    up=d[...,1];S=(miss*np.clip((up+.1)/.2,0,1)*.7+miss*.3).mean(1)
    lum=C@LUM;base=np.minimum(bounce,C*.9)@LUM
    def geo(p):
        v=(p-o).astype(np.float32);d=np.linalg.norm(v,axis=1);nd=np.clip((v*n).sum(1)/np.maximum(d,1),0,None);k=nd>0
        vis=np.zeros(NS);vis[k]=sc.free(o[k],v[k]/d[k,None],d[k]-12);return nd*vis,d,v/np.maximum(d,1)[:,None]
    kinds=[]
    # `cols`: what the kind gives in all; `each`: what every single source of it gives.
    def add(what,cols,each=None): kinds.append((what,cols,each or cols))
    # Under a roof the few rays that get out went through a crack.
    if S.mean()>(.03 if j['inside'] else .002): add('sky',[S])
    if more['sun']:
        d_=np.array(next(l[:3] for l in L['inf'] if l[1]>.2) if more['sun'][0]=='file' else list(map(float,more['sun'][0].split(':'))),np.float32);d_/=np.linalg.norm(d_)
        nd=np.clip(n@d_,0,None);v=np.zeros(NS,bool);k=nd>0;v[k]=sc.free(o[k],np.tile(d_,(k.sum(),1)),1e8);add('sun',[nd*v]);SUN=dict(at=d_.tolist())
    for l in j['lights'] if not more['sun'] else []:
        if l['kind']=='sun':
            nd=np.clip(n@np.array(l['at'],np.float32),0,None);v=np.zeros(NS,bool);k=nd>0;v[k]=sc.free(o[k],np.tile(np.array(l['at'],np.float32),(k.sum(),1)),1e8);add('sun',[nd*v]);SUN=l
    if S.mean()>.05 and not any(k[0]=='sun' for k in kinds):
        # The sun painted into the level: the light file's own, else the way
        # its shadows fall.
        i=np.arange(160)+.5;ph=np.arccos(1-i/160);th=np.pi*(1+5**.5)*i
        ways=[np.array(l[:3]) for l in L['inf']]+[d_ for d_ in np.stack([np.cos(th)*np.sin(ph),np.cos(ph),np.sin(th)*np.sin(ph)],1) if d_[1]>.2]
        W_=1/(lum+.02)**.6;y=(lum-base)*W_;best=None;none=nnls((S*W_)[:,None],y)[1]
        for q,d_ in enumerate(ways):
            d_=np.asarray(d_,np.float32)/np.linalg.norm(d_)
            if d_[1]<.15: continue
            nd=np.clip(n@d_,0,None);v=np.zeros(NS,bool);k=nd>0;v[k]=sc.free(o[k],np.tile(d_,(k.sum(),1)),1e8);c=nd*v
            x_,e_=nnls(np.stack([S,c],1)*W_[:,None],y);e_*=1 if q<len(L['inf']) else 1.02
            if x_[1]>.15 and (best is None or e_<best[0]): best=(e_,c,d_)
        if best and best[0]<none*.97: add('sun',[best[1]]);SUN=dict(at=[float(v) for v in best[2]])
        say(name,'sky seen %.3f'%S.mean(),'sun explains',None if best is None else round(1-best[0]/none,3))
    else: say(name,'sky seen %.3f'%S.mean())
    if wall: g=[geo(p) for p in wall];c=[a*fall(d/800) for a,d,_ in g];add('candles',[sum(c)],c)
    if flames:
        g=[geo(p) for p,_,_ in flames];lm=[float(c@LUM) for _,c,_ in flames];mean=np.median(lm)
        share=[float(np.clip(x/mean,.4,2.5)) for x in lm]
        reach=[(np.clip(e*2.6,500,2600)) for _,_,e in flames]
        c=[s*a*fall(d/R) for (a,d,_),s,R in zip(g,share,reach)];add('flames',[sum(c)],c)
    if lone:
        c=[a*fall(d/np.clip(e*3,500,2600))*(c_@LUM) for (a,d,_),(_,c_,e) in zip([geo(p) for p,_,_ in lone],lone)];add('points',[sum(c)],c)
    for q,m,ws in glass:
        c=[]
        for p,f,r in ws:
            a,d,l=geo(p);c.append(a*r*r*np.clip(-(l@f),0,None)/(d*d+r*r))
        add('glass '+q,[sum(c)],c)
    W=1/(lum+.02)**.75
    if kinds:
        A=np.stack([k[1][0] for k in kinds],1).astype(np.float64);most_=np.array([MOST[k[0].split()[0]] for k in kinds],float);x=lsq_linear(A*W[:,None],(lum-base)*W,(0,most_)).x
    else: A=np.zeros((NS,1));x=np.zeros(1)
    if more['sun']:
        # Shadows painted elsewhere: as many bright and dark places, wherever they are.
        q=np.linspace(.05,.95,19);goal=np.quantile(eye(lum),q);k=[k[0] for k in kinds].index('sun');z=[k[0] for k in kinds].index('sky');best=None
        for a_ in np.geomspace(.1,1.2,14):
            for b_ in np.linspace(.1,3,24):
                x_=x.copy();x_[k]=b_;x_[z]=a_;e_=np.abs(np.quantile(eye(base+A@x_),q)-goal).sum()
                if best is None or e_<best[0]: best=(e_,x_)
        x=best[1]
    # Least squares washes out what does not line up: the level's middle
    # brightness has to come out as well.
    for _ in range(12 if kinds else 0):
        r=np.clip(eye(lum).mean()/max(eye(base+A@x).mean(),1e-3),.8,1.25);x=np.minimum(x*r**1.5,most_)
    # One strength for all of a kind leaves some places far too bright and others
    # dark: every source may be weaker or stronger than its kind.
    own=[np.ones(len(k[2])) for k in kinds]
    if kinds and not more['sun'] and sum(map(len,own))>len(kinds):
        E=np.stack([c*v for k,v in zip(kinds,x) for c in k[2]],1);on=E.max(0)>1e-4
        if on.any():
            E_=E[:,on];hold=.12*np.sqrt(((E_*W[:,None])**2).sum(0).mean());q=np.ones(E.shape[1])
            q[on]=lsq_linear(np.r_[E_*W[:,None],np.eye(E_.shape[1])*hold],np.r_[(lum-base)*W,np.full(E_.shape[1],hold)],(.05,np.where(np.concatenate([[k[0] in('sky','sun')]*len(k[2]) for k in kinds])[on],1.0001,2.5))).x
            own=np.split(q,np.cumsum([len(o_) for o_ in own])[:-1]);A=np.stack([sum(c*f_ for c,f_ in zip(k[2],o_)) for k,o_ in zip(kinds,own)],1)
    # Least squares is shy of bright spots: as bright on the whole as the game,
    # but no more than 7% of the level a third too bright.
    def level(light,most):
        g=1.
        for _ in range(14):
            q_=eye(base+light*g);m_=eye(lum).mean()/max(q_.mean(),1e-3);k_=g*np.clip(m_,.85,1.18)**1.5
            if k_>g and over_(eye(base+light*k_))>.07: break
            g=k_
        return min(g,most)
    box=np.unique(np.round(P/[700,450,700]).astype(int),axis=0,return_inverse=True)[1].reshape(-1);many=np.bincount(box);el=np.bincount(box,eye(lum))
    def over_(p_): return many[(np.bincount(box,p_)>1.35*el)&(many>60)].sum()/max(many[many>60].sum(),1)
    if kinds and not more['sun']: x=np.minimum(x*level(A@x,2.5),most_)
    p=eye(base+A@x);cell=np.unique(np.round(P/[700,450,700]).astype(int),axis=0,return_inverse=True);inv=cell[1].reshape(-1)
    R=np.array([(eye(lum[inv==i]).mean(),p[inv==i].mean(),(inv==i).sum()) for i in range(len(cell[0]))]);R=R[R[:,2]>60]
    ratio=R[:,1]/R[:,0];dark=float((R[:,2]*(ratio<.6)).sum()/R[:,2].sum())
    fill=[];before=dark;most=int((more['fill'] or ['10'])[0])
    low=np.isin(inv,[i for i in range(len(cell[0])) if (inv==i).sum()>60 and p[inv==i].mean()<.7*eye(lum[inv==i]).mean()])
    if low.any() and most and (j['inside'] or dark>.08):
        lamps=[l for l in j['lights'] if l['kind'] not in('sky','sun')]+[dict(at=(q+[0,u_,0]).tolist(),range=R_,color=[1,.95,.85]) for q in looks for u_ in(0,120) for R_ in(800.,1600.)];cols=[]
        for l in lamps: a,d,_=geo(np.array(l['at']));cols.append(a*fall(d/l['range']))
        # A lamp may not light what is bright enough already: 30% of the rest of the level pulls against it.
        want=np.clip(lum*.8-(base+A@x),0,None)*np.where(low,1,0);ww=W*np.where(low,1,.55);left=list(range(len(lamps)))
        while left:
            B=np.stack([cols[i] for i in left],1);y,_=nnls(B*ww[:,None],want*ww);gain=[(B[:,k]*y[k])[low].sum() for k in range(len(left))]
            keep=[k for k in np.argsort(gain)[::-1][:max(most,len(left)//2)] if gain[k]>.02*max(sum(gain),1e-9)]
            if len(keep)==len(left): break
            left=[left[k] for k in keep]
        if left:
            g=level(A@x+B@y,2.);x=np.minimum(x*g,most_);y=y*g;fill=[(lamps[i],v) for i,v in zip(left,y)];p=eye(base+A@x+B@y)
            R=np.array([(eye(lum[inv==i]).mean(),p[inv==i].mean(),(inv==i).sum()) for i in range(len(cell[0]))]);R=R[R[:,2]>60]
            ratio=R[:,1]/R[:,0];dark=float((R[:,2]*(ratio<.6)).sum()/R[:,2].sum())
    old=j['err'];err=float(np.abs(p-eye(lum)).mean());flat=float(np.abs(eye(lum)-np.median(eye(lum))).mean())
    over=float((R[:,2]*(ratio>1.35)).sum()/R[:,2].sum())
    say(name,'over %.2f err %.3f (lamps %.3f, flat %.3f) dark share %.2f->%.2f cells %s |'%(over,err,old,flat,before,dark,np.quantile(ratio,[.1,.5,.9]).round(2)),' '.join('%s %.2f'%(k[0][:12],v) for k,v in zip(kinds,x)),'| holders',len(wall),'flames',len(flames),'points',len(lone),'panes',sum(len(g[2]) for g in glass),'FILL',len(fill))
    def hue(m):
        u=np.median(C[m]/np.maximum(lum[m],1e-3)[:,None],0) if m.sum()>20 else np.ones(3)
        return u if u@LUM>.01 else np.ones(3)
    out=[]
    for i,((what,_,_),v,o_) in enumerate(zip(kinds,x,own)):
        if v<=1e-4: continue
        c=A[:,i]
        lit=c*v>.5*(base+A@x);u=hue(lit if lit.sum()>20 else c*v>np.quantile(c*v,.95));u=np.clip(u/(u@LUM),.05,None)
        if what=='sky': out.append(dict(kind='sky',color=(u*v).tolist()))
        elif what=='sun': out.append(dict(kind='sun',at=SUN['at'],color=(u*v).tolist()))
        elif what=='candles': out+=[dict(kind='fire',at=q.tolist(),range=800,radius=8,color=(u*v*f_).tolist()) for q,f_ in zip(wall,o_)]
        elif what=='points':
            # The light file has them near white; the light stored around one says its real colour.
            for (q,c_,e),f_,g_ in zip(lone,o_,kinds[i][2]):
                m=(g_*f_*v>.4*(base+A@x))&(g_*f_*v>.02);k=c_@LUM
                if m.sum()>25: u=hue(m);c_=np.clip(u/(u@LUM),.05,None)*k
                out.append(dict(kind='lamp',at=q.tolist(),range=float(np.clip(e*3,500,2600)),radius=15,color=(c_*v*f_).tolist(),own=1))
        elif what=='flames': out+=[dict(kind='fire',at=q.tolist(),range=float(R_),radius=12,color=(c_/(c_@LUM)*s*v*f_).tolist()) for (q,c_,_),s,R_,f_ in zip(flames,share,reach,o_)]
        else:
            ws=next(g[2] for g in glass if 'glass '+g[0]==what)
            out+=[dict(kind='window',at=q.tolist(),facing=[float(f[0]),float(f[2])],radius=r,color=(u*v*f_).tolist()) for (q,f,r),f_ in zip(ws,o_)]
    for l,v in fill:
        c=np.array(l['color']);out.append(dict(kind='lamp',at=l['at'],range=l['range'],radius=60,color=(c/(c@LUM)*v).tolist()))
    return dict(lights=out,err=err,dark=dark)
if __name__=='__main__':
    ap=argparse.ArgumentParser();ap.add_argument('--dumps',required=True);ap.add_argument('--fits',required=True);ap.add_argument('--out',required=True);ap.add_argument('areas',nargs='+')
    a=ap.parse_args();DUMPS=a.dumps
    for s in a.areas:
        n,_,tx=s.partition('=');j=json.load(open(os.path.join(a.fits,n+'.json')))
        r=solve(n,j,[x for x in tx.split(',') if x])
        if r: j['seen']=r['lights'];j['seen_dark']=r['dark'];json.dump(j,open(os.path.join(a.out,n+'.json'),'w'))
