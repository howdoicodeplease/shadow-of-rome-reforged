"""Fewer lights for the same picture: every light a pixel has to weigh costs
time, and seen.py leaves many that hardly show.

    python3 thin.py --dumps DIR --fits FITS --out DIR AREA ...

FITS/AREA.json come from seen.py. As long as the level stays as bright as
before (`WHOLE` on the whole, `PART` in any part of it) this leaves out lights
that others can stand in for, joins neighbours of one kind and shortens how far
a light reaches; the rest take over their share. A flame or candle that lights
its own wall stays. Prints lights on each spot's list before and after.
"""
import argparse,json,os
import numpy as np
import fit
from fit import Scene,fall,load,sides,tris,LUM
WHOLE=.022
PART=.10
# Rooms where that showed in pictures: this much of it.
STRICT={'0b5':.4,'025':.4,'043':.4,'0b1':.3,'0b2':.4,'0e5':.4}
# How near lights of a kind have to be to become one.
JOIN=dict(fire=110,lamp=600,window=420)
SIZE=[450,350,450]
eye=lambda v: np.clip(v,0,None)**.4545
def sc_open(sc,o,n,M=24):
    """how much of the sky each spot sees"""
    d=fit.cosdir(n,M);h,_=sc.hit(np.repeat(o,M,0),d);return ((h.reshape(-1,M)<0)*np.clip(d[...,1]*5+.5,0,1)).mean(1)
def thin(j,dumps,NS=12000,say=print):
    fit.rng=rng=np.random.default_rng(1);name=j['area']
    G,T,L=load(os.path.join(dumps,name));t=tris(G,T,L['eye'])
    sg,seen,votes,_=sides(Scene(t),L,j['inside']);N=t['N']*sg[:,None]
    even=np.ptp(t['C'],axis=1).max(1)<1e-6;lit={int(x,16) for x in (j.get('new_glow') or [])+(j.get('new_panes') or [])}
    tex=np.array([g['tex'] for g in G],np.uint64)[t['X']];solid=~np.isin(tex,np.array(sorted(lit),np.uint64))
    sc=Scene({k:v[solid] for k,v in t.items()})
    w=np.sqrt(np.minimum(t['S'],4e5))*seen*np.minimum(votes,6)*solid
    # Every part of the level counts as much as the next, however small: a
    # cutscene may play in any. Somewhat more where the player starts.
    mid=t['P'].mean(1);d=np.linalg.norm(mid-np.array(L['eye'],float)[:3],axis=1);w=w/w.sum()
    part=np.unique(np.round(mid/SIZE).astype(int),axis=0,return_inverse=True)[1].reshape(-1);in_=np.bincount(part,w);v=w/np.maximum(d,300)
    w=w*.25+w/np.sqrt(np.maximum(in_,1e-9)*np.maximum(in_,.0005))[part]*.6/max((in_>0).sum(),1)+v/v.sum()*.15
    i=rng.choice(len(w),NS,p=w/w.sum());b=rng.dirichlet([.7]*3,NS)*.85+.05
    P=(t['P'][i]*b[:,:,None]).sum(1);n=N[i];o=(P+n*4).astype(np.float32);stored=((t['C'][i]*b[:,:,None]).sum(1)@LUM)
    keep=[l for l in j['seen'] if l['kind'] in('sky','sun')];lights=[dict(l) for l in j['seen'] if l['kind'] not in('sky','sun')]
    def col(l):
        v=(np.array(l['at'])-o).astype(np.float32);d=np.linalg.norm(v,axis=1);nd=np.clip((v*n).sum(1)/np.maximum(d,1),0,None);R=l.get('range',1e9);k=(nd>0)&(d<R)
        vis=np.zeros(NS);vis[k]=sc.free(o[k],v[k]/d[k,None],d[k]-12);p=float(np.array(l['color'])@LUM)
        if l['kind']=='window':
            r=l['radius'];f=-(v[:,0]*l['facing'][0]+v[:,2]*l['facing'][1])/np.maximum(d,1);return p*nd*vis*r*r*np.clip(f,0,None)/(d*d+r*r)
        return p*nd*vis*fall(d/R)
    def lists(l):
        """the share of spots that have it on their list"""
        v=P-np.array(l['at'])
        if l['kind']=='window': return ((v[:,0]*l['facing'][0]+v[:,2]*l['facing'][1])>-150).mean()
        return (np.linalg.norm(v,axis=1)<l['range']+200).mean()
    C=[col(l) for l in lights];goal=sum(C) if C else np.zeros(NS);cost0=sum(map(lists,lights));n0=len(lights)
    # What sky, sun and bounced light give as well.
    base=.1*np.minimum(stored,goal)+.02*np.median(stored)+.003
    for l in keep:
        if l['kind']=='sky': base=base+.3*float(np.array(l['color'])@LUM)*sc_open(sc,o,n)
        else:
            q=np.array(l['at'],np.float32);nd=np.clip(n@q,0,None);k=nd>0;v=np.zeros(NS);v[k]=sc.free(o[k],np.tile(q,(k.sum(),1)),1e8);base=base+float(np.array(l['color'])@LUM)*nd*v
    look=eye(base+goal);mean=look.mean();W=1/(base+goal)**.55
    cell=np.unique(np.round(P/SIZE).astype(int),axis=0,return_inverse=True)[1].reshape(-1);many=np.bincount(cell);big=many>4
    def off(c):
        p=eye(base+c);part=np.abs(np.bincount(cell,p-look)/np.maximum(np.bincount(cell,look),1e-6))[big]
        # Single spots too: none of them may go much darker or brighter.
        return max(np.abs(p-look).mean()/mean,np.quantile(np.abs(p-look)/look,.98)/8),part.max() if len(part) else 0
    def refit(A):
        if not len(A): return np.zeros(0),np.zeros(NS)
        A=np.stack(A,1);B=A*W[:,None];h=.02*np.trace(B.T@B)/B.shape[1];q=np.ones(B.shape[1])
        q=np.clip(np.linalg.solve(B.T@B+np.eye(len(q))*h,B.T@(goal*W)+h),.6,1.7);return q,A@q
    hard=STRICT.get(name,1)
    def try_(ls,cs):
        q,c=refit(cs);a,b_=off(c)
        if a>WHOLE*hard or b_>PART*hard: return False
        nonlocal lights,C
        lights=[dict(l,color=[x*k for x in l['color']]) for l,k in zip(ls,q)];C=[c_*k for c_,k in zip(cs,q)];return True
    def own(l,c):
        """whether a flame lights what is around it"""
        if l['kind']!='fire': return False
        k=np.linalg.norm(P-np.array(l['at']),axis=1)<260;return k.sum()>2 and (c[k]/(base+goal)[k]).mean()>.2
    def join(a,b):
        pa,pb=[float(np.array(x['color'])@LUM)*(x['radius']**2 if x['kind']=='window' else 1) for x in(a,b)];s=pa+pb;f=lambda u,v:((np.array(u)*pa+np.array(v)*pb)/s)
        l=dict(a,at=f(a['at'],b['at']).tolist());c=f(np.array(a['color'])/pa,np.array(b['color'])/pb)*s
        if a['kind']=='window': l['radius']=float(np.hypot(a['radius'],b['radius']));c=c/l['radius']**2
        else: l['range']=max(a['range'],b['range']);l['radius']=max(a['radius'],b['radius'])
        if a['kind']=='window':
            c=(np.array(a['color'])*a['radius']**2+np.array(b['color'])*b['radius']**2)/l['radius']**2
        else: c=np.array(a['color'])+np.array(b['color'])
        l['color']=c.tolist();return l
    # Leave out: the least light for the most work first.
    done=False
    while not done:
        done=True
        for k in sorted(range(len(lights)),key=lambda k:(C[k]*W).mean()/max(lists(lights[k]),.01)):
            if own(lights[k],C[k]): continue
            if try_(lights[:k]+lights[k+1:],C[:k]+C[k+1:]): done=False;break
    # Join neighbours, nearest first.
    bad=set();done=False
    while not done:
        done=True;pairs=[]
        for a in range(len(lights)):
            for b in range(a):
                x,y=lights[a],lights[b]
                if x['kind']!=y['kind'] or x.get('own')!=y.get('own') or (x['kind']=='window' and np.dot(x['facing'],y['facing'])<.9): continue
                d=np.linalg.norm(np.array(x['at'])-y['at'])
                if d<(JOIN[x['kind']] if not x.get('own') else 200): pairs.append((d,a,b))
        for d,a,b in sorted(pairs):
            key=(tuple(lights[a]['at']),tuple(lights[b]['at']))
            if key in bad: continue
            l=join(lights[a],lights[b]);rest=[k for k in range(len(lights)) if k not in(a,b)]
            if try_([lights[k] for k in rest]+[l],[C[k] for k in rest]+[col(l)]): done=False;break
            bad.add(key)
    # Shorter reach.
    for f in(.6,.75,.6,.8):
        for k in sorted(range(len(lights)),key=lambda k:-lists(lights[k])):
            l=lights[k]
            if l['kind']=='window' or l['range']*f<350: continue
            n_=dict(l,range=l['range']*f)
            if lists(l)-lists(n_)<.02: continue
            c=col(n_);s=(c*C[k]*W*W).sum()/max((c*c*W*W).sum(),1e-9)
            if not .5<s<1.9: continue
            n_['color']=[x*float(s) for x in l['color']];try_(lights[:k]+[n_]+lights[k+1:],C[:k]+[c*s]+C[k+1:])
    e=off(sum(C)) if C else (0,0);say('%s lights %d -> %d, on a list %.1f -> %.1f, off by %.3f, worst part %.2f'%(name,n0,len(lights),cost0,sum(map(lists,lights)),*e),flush=True)
    j['seen']=keep+lights
if __name__=='__main__':
    ap=argparse.ArgumentParser();ap.add_argument('--dumps',required=True);ap.add_argument('--fits',required=True);ap.add_argument('--out',required=True);ap.add_argument('areas',nargs='+')
    a=ap.parse_args()
    for n in a.areas:
        j=json.load(open(os.path.join(a.fits,n+'.json')))
        if j.get('seen'): thin(j,a.dumps)
        json.dump(j,open(os.path.join(a.out,n+'.json'),'w'))
