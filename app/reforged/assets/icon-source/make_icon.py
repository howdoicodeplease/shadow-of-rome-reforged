"""Draws the Shadow of Rome exe icon (app/reforged/assets/shadow-of-rome.ico).

Needs: pip install cairosvg; ImageMagick (convert). Run in an empty folder:
  python3 make_icon.py
  for s in 256 128 64 48; do convert full.png -filter Lanczos -resize ${s}x$s f$s.png; done
  for s in 32 24 16; do convert simple.png -filter Lanczos -resize ${s}x$s f$s.png; done
  convert f16.png f24.png f32.png f48.png f64.png f256.png shadow-of-rome.ico
  convert f256.png -filter Lanczos -resize 64x64 PNG32:shadow-of-rome-64.png
full = bronze gladiator helmet, laurel wreath, crimson shield (48 px and up);
simple = no wreath, bolder lines (16-32 px). build.rs puts the .ico in the exes."""
import math, sys, cairosvg
def leaf(cx, cy, ang, L, W):
    # ellipse-ish leaf pointing along ang (radians), base at cx,cy
    dx, dy = math.cos(ang), math.sin(ang)
    nx, ny = -dy, dx
    tip = (cx+dx*L, cy+dy*L)
    m1 = (cx+dx*L*0.45+nx*W, cy+dy*L*0.45+ny*W)
    m2 = (cx+dx*L*0.45-nx*W, cy+dy*L*0.45-ny*W)
    return f'M{cx:.1f},{cy:.1f} Q{m1[0]:.1f},{m1[1]:.1f} {tip[0]:.1f},{tip[1]:.1f} Q{m2[0]:.1f},{m2[1]:.1f} {cx:.1f},{cy:.1f}Z '
def wreath():
    d = ''; stem=''
    R = 192
    for side in (-1, 1):
        a0, a1 = 100, 215  # degrees, screen coords, left side
        pts=[]
        n = 10
        for i in range(n):
            t = i/(n-1)
            a = math.radians(a0 + (a1-a0)*t)
            if side == 1: a = math.pi - a
            x, y = 256+R*math.cos(a), 256+R*math.sin(a)
            pts.append((x,y))
            # tangent pointing toward top (direction of growth)
            ta = a + (math.pi/2 if side==-1 else -math.pi/2)
            size = 46 - 14*t
            for s in (-1, 1):
                d += leaf(x, y, ta + s*0.55, size, size*0.36)
        d += leaf(pts[-1][0], pts[-1][1], (math.radians(a1)+math.pi/2) if side==-1 else (math.pi-math.radians(a1)-math.pi/2), 30, 9)
        stem += 'M' + ' L'.join(f'{x:.1f},{y:.1f}' for x,y in pts) + ' '
    return d, stem

def svg(simple):
    ring = 22 if simple else 12
    wd, ws = wreath()
    w = '' if simple else f'<path d="{ws}" fill="none" stroke="url(#gold)" stroke-width="5"/><path d="{wd}" fill="url(#gold)" stroke="#3a1a04" stroke-width="1.5"/>'
    s = 1.0 if not simple else 1.22
    grille = ''.join(f'<circle cx="{x}" cy="{y}" r="{9 if simple else 6}" fill="#1a0804" stroke="none"/>' for y in ((346,376) if simple else (340,356,372,388)) for x in ((270,306,342) if simple else range(262,362,16)) if not (y>=388 and (x<270 or x>340)))
    ribs = '' if simple else ''.join(f'<path d="M{220+i*30},{200-i*12} Q{230+i*30},{150-i*8} {250+i*28},{122-i*4}" fill="none" stroke-width="3"/>' for i in range(4))
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
<defs>
<radialGradient id="bg" cx="50%" cy="42%" r="60%"><stop offset="0" stop-color="#a3191b"/><stop offset="0.65" stop-color="#5c0b0c"/><stop offset="1" stop-color="#220304"/></radialGradient>
<linearGradient id="gold" x1="0" y1="0" x2="0.3" y2="1"><stop offset="0" stop-color="#ffe9a8"/><stop offset="0.45" stop-color="#d9a640"/><stop offset="1" stop-color="#7a4f12"/></linearGradient>
<linearGradient id="bronze" x1="0" y1="0" x2="0.6" y2="1"><stop offset="0" stop-color="#fff0b8"/><stop offset="0.35" stop-color="#e0ae48"/><stop offset="0.8" stop-color="#8a5a16"/><stop offset="1" stop-color="#5a3608"/></linearGradient>
</defs>
<circle cx="256" cy="256" r="{246-ring/2}" fill="url(#bg)" stroke="url(#gold)" stroke-width="{ring}"/>
<circle cx="256" cy="256" r="{246-ring-4}" fill="none" stroke="#2a0606" stroke-width="3" opacity="0.8"/>
{w}
<g transform="translate(256 262) scale({s}) translate(-256 -262)" stroke="#2a1204" stroke-width="{7 if simple else 4}" stroke-linejoin="round">
<path d="M176,236 C160,146 250,84 392,100 C380,112 366,118 352,126 C362,150 360,176 352,204 L300,190 Z" fill="url(#bronze)"/>
{ribs}
<path d="M104,312 Q136,290 178,292 C174,212 212,170 266,168 C324,166 360,206 362,266 L366,290 Q398,294 410,312 Q334,328 258,326 Q176,326 104,312 Z" fill="url(#bronze)"/>
<path d="M236,322 L372,318 Q384,360 362,400 Q330,428 290,426 Q250,424 240,398 Z" fill="url(#bronze)"/>
{grille}
<path d="M190,250 Q268,232 356,246" fill="none" stroke-width="{8 if simple else 5}"/>
</g>
</svg>'''
for simple in (False, True):
    name = 'simple' if simple else 'full'
    open(f'{name}.svg','w').write(svg(simple))
    cairosvg.svg2png(url=f'{name}.svg', write_to=f'{name}.png', output_width=512, output_height=512)
