import numpy as np
from PIL import Image
from scipy import ndimage as nd
S='/mnt/user-data/uploads/shadow of rome recomp/blender/tex/'
base=np.array(Image.open(S+'mpfb/young_lightskinned_male_diffuse.png').convert('RGB')).astype(np.float32)/255
proj=np.array(Image.open(S+'ag_proj.png').convert('RGBA')).astype(np.float32)/255
Hh=2048
def px(u,v): return (u*Hh, (1-v)*Hh)   # (x,y)
# 1) tan: gain mapping median body skin -> olive tan
skin=base[300:1400,200:1200].reshape(-1,3); med=np.median(skin,0)
tan=np.array([0.70,0.48,0.34])
gain=tan/med
out=np.clip(base*gain,0,1)
# keep a bit of original saturation in lips etc: fine
# 2) stubble region from projection darkness inside head island
a=proj[...,3]>0.5
lum=(proj[...,:3]@np.array([0.3,0.6,0.1]))
lum=lum/ (np.percentile(lum[a],90)+1e-6)
yy,xx=np.mgrid[0:Hh,0:Hh]
# beard zone in uv: u from 0.885 (below nose base) to 0.985 (under chin), |v-0.4832| < 0.11
u=xx/Hh; v=1-yy/Hh
zone=np.clip((u-0.895)/0.02,0,1)*np.clip((0.978-u)/0.015,0,1)*np.clip((0.115-np.abs(v-0.4832))/0.02,0,1)
# moustache light, under nose strip
must=np.clip((u-0.885)/0.008,0,1)*np.clip((0.905-u)/0.008,0,1)*np.clip((0.03-np.abs(v-0.4832))/0.01,0,1)
# exclude lips: lips around u .912-.93 |v-c|<.025
lips=np.exp(-(((u-0.921)/0.010)**2+((v-0.4832)/0.026)**2)**2)
dark=np.clip((0.85-lum)/0.5,0,1)*a
dens=nd.gaussian_filter(dark,10)
dens=dens/ (dens[zone>0.5].max()+1e-6)
region=np.clip(zone*(0.45+0.8*dens)+0.5*must,0,1)*(1-lips)
region=nd.gaussian_filter(region,6)
# hair noise: fine dots elongated
rng=np.random.default_rng(3)
n=rng.random((Hh,Hh)).astype(np.float32)
n=nd.gaussian_filter(n,0.55); n=(n-n.mean())/n.std()
hairs=np.clip(0.55+0.22*n,0,1)
shadow=region*0.45            # bluish 5-o'clock shadow tint
stub=region*hairs*0.42
col=np.array([0.10,0.08,0.07])
out=out*(1-shadow[...,None]*np.array([0.35,0.30,0.22]))
out=out*(1-stub[...,None])+col*stub[...,None]
# 3) scar across nose bridge: from (u.842,v.468) to (u.848,v.505)
p0=np.array(px(0.840,0.462)); p1=np.array(px(0.850,0.507))
d=p1-p0; L=np.linalg.norm(d); t=((xx-p0[0])*d[0]+(yy-p0[1])*d[1])/L**2
t=np.clip(t,0,1); dist=np.hypot(xx-(p0[0]+t*d[0]),yy-(p0[1]+t*d[1]))
wob=nd.gaussian_filter(rng.random((Hh,Hh)).astype(np.float32),3); wob=(wob-wob.mean())/wob.std()
width=4.5*(1-np.abs(2*t-1)**2)+1.0
sc=np.clip(1-(dist+wob*0.8)/width,0,1)
sc=nd.gaussian_filter(sc,0.8)
scol=np.array([0.72,0.52,0.45])
out=out*(1-0.6*sc[...,None])+scol*0.6*sc[...,None]
rim=np.clip(nd.gaussian_filter(sc,4)-sc,0,1)*2.0
out=out*(1-0.35*rim[...,None]*np.array([0.5,0.6,0.6]))
Image.fromarray((np.clip(out,0,1)*255).astype(np.uint8)).save('/root/w/tex/agrippa_skin.png')
# bump for scar (raised) and stubble roughness
bump=np.clip(0.5+0.5*sc-0.15*stub,0,1)
Image.fromarray((bump*255).astype(np.uint8)).save('/root/w/tex/agrippa_skin_bump.png')
crop=Image.fromarray((np.clip(out,0,1)*255).astype(np.uint8)).crop((1600,850,2048,1250)).resize((896,800))
crop=crop.rotate(-90,expand=True); crop.save('/tmp/agskin_crop.png')
print(gain, med)
