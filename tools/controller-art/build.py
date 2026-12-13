"""Builds the controller pictures for the PC settings menu.
Sources (all allow redistribution): daidr/dualsense-tester (MIT),
Open Joystick Display (BSD-style, credit required). Logos are removed and the
art is recoloured to the menu's bronze and gold."""
import re, io, sys, json
import cairosvg
from PIL import Image
from lxml import etree
from svgelements import SVG, Shape, Group
SRC=sys.argv[2] if len(sys.argv)>2 else 'src'; OUT=sys.argv[1] if len(sys.argv)>1 else 'out'
W=900
PAD=4
DARK=(0x3a,0x2c,0x20); LIGHT=(0xf3,0xe7,0xcd); LINE='#c9b79a'; BODY='#3a2c20'

def bboxes(svgtext):
    s=SVG.parse(io.StringIO(svgtext))
    d={}
    for e in s.elements():
        if not isinstance(e,(Shape,Group)): continue
        try: bb=e.bbox()
        except Exception: bb=None
        if not bb: continue
        for k in (e.values.get('id'), e.values.get('{http://www.inkscape.org/namespaces/inkscape}label'), e.values.get('inkscape:label')):
            if k and k not in d: d[k]=bb
    return s, d

def drop(svg, ids=(), pat=None, region=None, regbb=None):
    t=etree.fromstring(svg.encode())
    lab='{http://www.inkscape.org/namespaces/inkscape}label'
    kill=[]
    for el in t.iter():
        i=el.get('id'); l=el.get(lab)
        if (i in ids) or (l in ids) or (pat and i and re.fullmatch(pat,i)):
            kill.append(el)
        elif region and i in regbb:
            x0,y0,x1,y1=regbb[i]; X0,Y0,X1,Y1=region
            if x0>=X0 and y0>=Y0 and x1<=X1 and y1<=Y1: kill.append(el)
    for el in kill:
        p=el.getparent()
        if p is not None: p.remove(el)
    return etree.tostring(t).decode()

def raster(svg):
    png=cairosvg.svg2png(bytestring=svg.encode(), output_width=W)
    return Image.open(io.BytesIO(png)).convert('RGBA')

def duotone(im, gamma):
    px=im.load()
    for y in range(im.height):
        for x in range(im.width):
            r,g,b,a=px[x,y]
            if a==0: continue
            l=((0.3*r+0.59*g+0.11*b)/255)**gamma
            px[x,y]=tuple(int(DARK[i]+(LIGHT[i]-DARK[i])*l) for i in range(3))+(a,)
    return im

def outline(im, width=3, col=(0xc9,0xb7,0x9a)):
    """Puts a light rim around a filled picture so it reads on the panel."""
    from PIL import ImageFilter
    a=im.split()[3]
    grown=a.filter(ImageFilter.MaxFilter(2*width+1))
    rim=Image.new('RGBA',im.size,col+(0,)); rim.putalpha(grown)
    pad=Image.new('RGBA',im.size,(0,0,0,0)); pad.alpha_composite(rim); pad.alpha_composite(im)
    return pad

def finish(name, svg, im, anchors_doc):
    """anchors_doc: button -> (x, y, r) in document px; returns normalised."""
    s,_=bboxes(svg)
    k=W/float(s.width)
    bb=im.getbbox(); im=im.crop(bb)
    im.save(f'{OUT}/{name}.png', optimize=True)
    a={b:(round((x*k-bb[0])/im.width,4), round((y*k-bb[1])/im.height,4), round(r*k/im.width,4)) for b,(x,y,r) in anchors_doc.items()}
    return name, im.size, a

def c(bb): return ((bb[0]+bb[2])/2,(bb[1]+bb[3])/2, max(bb[2]-bb[0],bb[3]-bb[1])/2)
def top(bb): return ((bb[0]+bb[2])/2, bb[1]+(bb[3]-bb[1])*0.3, (bb[2]-bb[0])/3.2)

res=[]
# DualSense (daidr line art).
s=open(f'{SRC}/dualsense.svg').read()
_,B=bboxes(s)
dl,dr=sorted([B['dpad-left'],B['dpad-right']],key=lambda b:b[0])
an={'LeftTrigger2':top(B['l2']),'RightTrigger2':top(B['r2']),'LeftTrigger':c(B['l1']),'RightTrigger':c(B['r1']),
    'DPadUp':c(B['dpad-up']),'DPadDown':c(B['dpad-down']),'DPadLeft':c(dl),'DPadRight':c(dr),
    'North':c(B['triangle']),'South':c(B['cross']),'West':c(B['rect']),'East':c(B['circle']),
    'Select':c(B['create']),'Start':c(B['options']),'LeftThumb':c(B['l3']),'RightThumb':c(B['r3'])}
s=drop(s,ids=('ps',))
s=s.replace('stroke:#f00','stroke:'+LINE).replace('fill:#900000','fill:'+BODY).replace('fill:#f00','fill:'+LINE)
res.append(finish('dualsense',s,raster(s),an))
# DualSense Edge and DualShock 4 (daidr).
for name,src in [('dualsense_edge','dualsenseEdge'),('dualshock4','dualshock')]:
    s=open(f'{SRC}/{src}.svg').read()
    _,B=bboxes(s)
    act=lambda *ks: next(B[k] for k in ks if k in B)
    sq=act('Square'); tri=act('Triangle'); cr=act('Cross'); ci=act('Circle')
    if src=='dualsenseEdge':
        l1,r1=sorted([B['Active_L1'],B['Active_L2']],key=lambda b:b[0])
        up,dn,lf,rt=B['DPadUp'],B['DPadDown'],B['DPadLeft'],B['DPadRight']
        sel,st=B['Create'],B['Option']; ls,rs=B['Active_LS'],B['Active_RS']
    else:
        l1,r1=B['Active_L1'],B['Active_R1']
        up,dn,lf,rt=B['Active_DPadTop'],B['Active_DPadBottom'],B['Active_DPadLeft'],B['Active_DPadRight']
        sel,st=B['Active_Share'],B['Active_Options']; ls,rs=B['Active_LS'],B['Active_RS']
    an={'LeftTrigger2':top(B['LT']),'RightTrigger2':top(B['RT']),'LeftTrigger':c(l1),'RightTrigger':c(r1),
        'DPadUp':c(up),'DPadDown':c(dn),'DPadLeft':c(lf),'DPadRight':c(rt),
        'North':c(tri),'South':c(cr),'West':c(sq),'East':c(ci),'Select':c(sel),'Start':c(st),'LeftThumb':c(ls),'RightThumb':c(rs)}
    s=drop(s,ids=('PS','Background'),pat=r'Active_.*|ActiveDPad\d*')
    s=re.sub(r'fill:rgb\(242,94,14\)|fill:#f25e0d',f'fill:{BODY}',s)
    s=re.sub(r'stroke:black|stroke:#000\b','stroke:'+LINE,s)
    s=re.sub(r'fill:rgb\(35,31,32\)|fill:#000\b','fill:'+LINE,s)
    s=s.replace('<svg ','<svg fill="'+LINE+'" ',1)
    res.append(finish(name,s,raster(s),an))
# Xbox (Open Joystick Display).
s=open(f'{SRC}/ojd-xbo.svg').read()
_,B=bboxes(s)
bl,br=B['btnL'],B['btnR']
an={'LeftTrigger2':(c(bl)[0],bl[1]+4,14),'RightTrigger2':(c(br)[0],br[1]+4,14),'LeftTrigger':(c(bl)[0],c(bl)[1]+8,14),'RightTrigger':(c(br)[0],c(br)[1]+8,14),
    'DPadUp':c(B['btnUp']),'DPadDown':c(B['btnDown']),'DPadLeft':c(B['btnLeft']),'DPadRight':c(B['btnRight']),
    'North':c(B['btnY']),'South':c(B['btnA']),'West':c(B['btnX']),'East':c(B['btnB']),'Select':c(B['btnSelect']),'Start':c(B['btnStart']),
    'LeftThumb':(123.5,156.5,48),'RightThumb':(317.5,239.5,48)}
s=drop(s,ids=('btnL2','btnR2','btnL3','btnR3','lblL2','lblR2','lblL3','lblR3','labelXbox'))
res.append(finish('xbox',s,outline(duotone(raster(s),0.75)),an))
# Switch Pro (Open Joystick Display).
s=open(f'{SRC}/switchpro.svg').read()
sv,B=bboxes(s)
l1,r1=B['L1'],B['R1']
an={'LeftTrigger2':(c(l1)[0],l1[1]+6,13),'RightTrigger2':(c(r1)[0],r1[1]+6,13),'LeftTrigger':(c(l1)[0],l1[1]+26,13),'RightTrigger':(c(r1)[0],r1[1]+26,13),
    'DPadUp':c(B['btnUp']),'DPadDown':c(B['btnDown']),'DPadLeft':c(B['btnLeft']),'DPadRight':c(B['btnRight']),
    'North':c(B['btnX']),'South':c(B['btnB']),'West':c(B['btnY']),'East':c(B['btnA']),'Select':c(B['btnMinus']),'Start':c(B['btnPlus']),
    'LeftThumb':(149,178,49),'RightThumb':(370,253,49)}
s=drop(s,ids=('btnL2','brnR2','btnL3','btnR3'),region=(270,94,330,153),regbb=B)
res.append(finish('switch_pro',s,outline(duotone(raster(s),0.9)),an))
json.dump(res,open(f'{OUT}/anchors.json','w'),indent=1)
for n,sz,a in res: print(n,sz)
