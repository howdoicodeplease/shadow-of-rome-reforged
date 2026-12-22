import numpy as np, struct
def load(d):
    b=open(d+'/level.bin','rb').read();o=0;G=[]
    while o<len(b):
        tex,fl,bl,ad,n=struct.unpack_from('<QIIII',b,o);o+=24
        a=np.frombuffer(b,dtype=np.dtype([('p','<f4',3),('uv','<f4',2),('c','u1',4)]),count=n,offset=o);o+=n*24
        G.append(dict(tex=tex,fl=fl,bl=bl,ad=ad,v=a))
    t=open(d+'/textures.bin','rb').read();o=0;T={}
    while o<len(t):
        i,w,h=struct.unpack_from('<QII',t,o);o+=16
        T[i]=np.frombuffer(t,'u1',w*h*4,o).reshape(h,w,4);o+=w*h*4
    L=dict(inf=[],pts=[])
    for l in open(d+'/lights.txt'):
        f=l.split()
        if f[0]=='eye':L['eye']=np.array(f[1:],float)
        if f[0]=='sun':L['inf'].append(np.array(f[1:],float))
        if f[0]=='point':L['pts'].append((np.array(f[1:9],float),f[9]))
    return G,T,L
def lin(c): return (np.asarray(c,np.float32)/128.0)**2.2
def dome(g,eye):
    p=g['v']['p'];n=len(p)//3*3
    if not n: return True
    d=np.linalg.norm(p-eye,axis=1);t=p[:n].reshape(-1,3,3)
    return d.min()>15000 or (d.min()>9000 and np.median(np.linalg.norm(t[:,0]-t[:,1],axis=1))>5000)
def tris(G,T,eye=None):
    """-> dict of arrays per triangle: P (n,3,3), C linear light (n,3,3), alb (n,3), solid flag, tex, grp"""
    P=[];U=[];C=[];A=[];X=[];K=[];cache={}
    for gi,g in enumerate(G):
        if g['fl']&1 or g['fl']&8 or g['bl'] or (eye is not None and dome(g,eye)): continue
        v=g['v'];n=len(v)//3
        if not n: continue
        P.append(v['p'].reshape(n,3,3)); U.append(v['uv'].reshape(n,3,2)); C.append(lin(v['c'][:,:3]).reshape(n,3,3))
        t=T.get(g['tex'])
        if g['tex'] not in cache:
            if t is None: cache[g['tex']]=(np.array([.25]*3),1.0)
            else:
                f=t.reshape(-1,4).astype(np.float32);a=f[:,3]>=(16 if g['fl']&4 else 0)
                cache[g['tex']]=((((f[a,:3] if a.any() else f[:,:3])/255.)**2.2).mean(0),a.mean())
        al,cov=cache[g['tex']]
        A.append(np.tile(al,(n,1)));K.append(np.full(n,cov));X.append(np.full(n,gi))
    P=np.concatenate(P);U=np.concatenate(U);C=np.concatenate(C);A=np.concatenate(A);K=np.concatenate(K);X=np.concatenate(X)
    cr=np.cross(P[:,1]-P[:,0],P[:,2]-P[:,0]);ar=np.linalg.norm(cr,axis=1)/2
    ok=ar>1.0
    P,U,C,A,K,X,cr,ar=[q[ok] for q in(P,U,C,A,K,X,cr,ar)]
    return dict(P=P,U=U,C=C,A=A,K=K,X=X,N=cr/(2*ar[:,None]),S=ar)
