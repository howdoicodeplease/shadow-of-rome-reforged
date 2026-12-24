"""python3 list.py FITS OUT: the lights fit.py found, as rt/relight_areas.txt."""
# FITS/by_eye.json, area -> [r,g,b]: how much stronger the lights of seen.py
# are than it worked out, from the finished picture next to the original.
import json,sys,glob,os
EYE={}
NAMES={'011': 'Underground Arena',
    '012': "Gladiators' Dorm",
    '013': 'Mess Hall',
    '014': 'Training Ground',
    '015': "Sextus' Area 1F",
    '016': "Sextus' Area 2F",
    '020': "Pansa's House",
    '021': 'Storage Area',
    '022': "Octavianus' Room",
    '024': 'Tavern',
    '025': 'Insulae',
    '041': 'Syracuse Prison 1F',
    '042': 'Syracuse Prison 2F',
    '043': 'Syracuse Prison 3F',
    '052': 'Fort Rear Gate',
    '053': 'Germanic Tribe Fort',
    '090': 'Temple Path',
    '091': 'Temple Square',
    '092': 'Temple Altar',
    '094': 'Temple Square',
    '0a0': 'The Forum, night',
    '0b0': "Antonius' Entrance",
    '0b1': "Guards' Break Room",
    '0b2': "Antonius' Garden",
    '0b3': "Guards' Anteroom",
    '0b4': 'Galley',
    '0b5': "Antonius' Estate 2F",
    '0b7': 'Basement',
    '0b8': "Near Antonius' Home",
    '0ba': 'Bath',
    '0c0': 'City Streets',
    '0c2': 'Port of Ostia',
    '0d0': 'City Gates',
    '0d1': "Merchants' Area",
    '0e1': 'Front Garden',
    '0e2': 'Inner Garden',
    '0e3': 'Senate Hall South',
    '0e4': 'Senate Hall East',
    '0e5': 'Senate Hall North',
    '0e7': 'Senate Offices',
    '0e8': 'In Front of Senate',
    '0e9': 'Library'}
f=lambda v,d=3:' '.join(('%.*f'%(d,x)).rstrip('0').rstrip('.') if d else '%d'%round(x) for x in v)
# Added by hand: daylight coming in at the door, which the solver leaves out.
MORE={'020':['lamp 5400 600 6050 1300 30 0.75 0.66 0.5']}
# Brighter or darker than the solver's own number, by eye.
GAIN={}
# The burning city and ships: flames everywhere that the stored light hardly
# shows.
FIRE={a:2.2 for a in '0c0 0c1 0c5 0c7 0c9 0cd 0cf'.split()}
# The level ends here: a river bed below keeps the game's light, as the
# water over it does.
# The same for the open sea around the ships: the moon would light it like a
# white floor (0cf: the sun, like a grey one).
FLOOR={'090':-500,'093':-500,'0c5':-420,'0c7':-360,'0c9':-760,'0cf':-45}
# Night outdoors: the moon where the sky shows it (0a0 0e8 0c5 0c7 0c9: its
# place on the sky dome), else where the game's own light for the characters
# comes from (05x: only clouds up there). Direction to it, its light, the
# light of the sky around it. The solver's stored light had neither.
MOON={'0a0':((-0.26,0.47,-0.84),(0.36,0.47,0.70),(0.085,0.122,0.2)),
    '0e8':((-0.37,0.35,-0.86),(0.36,0.47,0.70),(0.075,0.105,0.17)),
    '0c5':((0.23,0.34,-0.91),(0.36,0.47,0.7),(0.11,0.14,0.22)),
    '0c7':((0.91,0.34,-0.26),(0.36,0.47,0.7),(0.1,0.13,0.21)),
    '0c9':((-0.86,0.36,-0.35),(0.36,0.47,0.7),(0.08,0.115,0.19)),
    '050':((-0.32,0.93,-0.19),(0.14,0.19,0.3),(0.042,0.06,0.1)),
    '051':((-0.84,0.5,0.2),(0.3,0.4,0.58),(0.065,0.088,0.14)),
    '052':((-0.91,0.37,0.19),(0.36,0.47,0.7),(0.075,0.105,0.17)),
    '053':((0.31,0.75,0.58),(0.32,0.42,0.62),(0.08,0.11,0.175)),
    '054':((0.42,0.9,0.04),(0.32,0.42,0.62),(0.075,0.1,0.16)),
    '055':((0.8,0.6,0.04),(0.32,0.42,0.62),(0.065,0.09,0.145)),
    '056':((0.5,0.72,0.48),(0.32,0.42,0.62),(0.075,0.1,0.16))}
# The numbers above came out like dusk (2.5 to 5 times the game's own light
# in the forum). With F1 "Light sources" on Visible: moon, sky, fires and ambient
# each times this.
NIGHT={'0a0':(.18,.22,.7,.2),'0e8':(.22,.28,.7,.3)}
NIGHT.update({a:(.4,.4,1,.6) for a in '050 051 052 053 054 055 056'.split()})
NIGHT.update({a:(.28,.32,1,.6) for a in '0c5 0c7 0c9'.split()})
# Here every `lamp` of the solver stands where nothing glows: Visible leaves them out.
HIDDEN={'0a0','0e8'}
# Good as they are (project owner, Dec 22-23 2026), or no room at all: no other lights
# with Visible.
KEEP={'0c0','0c1','0cd','0cf','0a0','0e8','0c5','0c7','0c9','050','051','052','053','054','055','056'}
# Lights put in or changed by hand, `fire`/`lamp` lines: the forum's funeral
# fire and the temple's two braziers burn but had no light (0a0).
MORE['0a0']=['fire 0 860 -780 4500 90 5.5 2.6 0.85','fire -945 1040 -1760 2000 30 2.4 1.15 0.4','fire 945 1040 -1760 2000 30 2.4 1.15 0.4']
# A night fire's own colour and strength against the moon, for all of the
# area's flames.
FLAME={'050':(3.6,1.6,0.45),'0a0':(1.7,0.95,0.38),'0e8':(1.3,0.74,0.25)}
LIKE={}
for new in '078 079 07a 07b 07d 08a 08d 0a1 0a3 0a5 0ab 0ac 0ff 100 10a 10b 11a'.split(): LIKE[new]='070'
for new in '072 073 074 075 076 077'.split(): LIKE[new]='071'
for new in '0a4 0a6 0a7'.split(): LIKE[new]='0a2'
# Polished floors over an upside-down copy of the room: height, textures.
MIRROR={'0ba':'0 c8bcba373d322037 7895ba85fea0dc1f','0ef':'189 4e5dc2aa65908b25 1ccce113f619dcba'}
# One light of seen.py's as it looks best in pictures: place, how much stronger
# per colour. The wall torches by the locked gate light their bricks yellow (0bd).
# The game's light file has fires here that its level shows no light of (109).
TWEAK={'0bd':[((479,127,1291),(1.3,1.1,.7)),((1083,-226,1117),(2.4,3.,1.7)),((1083,-226,716),(2.4,3.,1.7))],'109':[((947,65,366),(.35,.35,.35)),((470,210,395),(.35,.35,.35))]}
p=os.path.join(sys.argv[1],'by_eye.json')
if os.path.exists(p): EYE=json.load(open(p))
out=['# Written by tools/relight-fit: see rt/relight.rs.\n']
for p in sorted(glob.glob(os.path.join(sys.argv[1],'*.json'))):
    if p.endswith('by_eye.json'): continue
    j=json.load(open(p))
    if j['area'] in('070','071','0a2') or j.get('skip') or j['area'] in LIKE: continue
    out.append(f"area {int(j['area'],16):x} {NAMES.get(j['area'],'')}".rstrip())
    if j['area'] in MIRROR: out.append('mirror '+MIRROR[j['area']])
    j['box'][0][1]=FLOOR.get(j['area'],j['box'][0][1])
    out.append('box '+f([x-50 for x in j['box'][0]]+[x+50 for x in j['box'][1]],0))
    out.append('ambient '+f(j['ambient']))
    more=sum(EYE.get(j['area'],[1,1,1]))/3
    # Dim places: the light bounced around many times counts as much as the lamps.
    if j.get('seen') and j['area'] not in KEEP and more>1.3: out.append('new ambient '+f([x*min(more*1.25,3) for x in j['ambient']]))
    out.append('gain '+f([GAIN.get(j['area'],j['gain'])],2))
    if j['area'] in('0f5',): out.append('paint 1')
    if j.get('glow'): out.append('glow '+' '.join(j['glow']))
    if j.get('panes'): out.append('panes '+' '.join(j['panes']))
    if j['area'] in NIGHT: out.append('dim '+f(NIGHT[j['area']]))
    moon=MOON.get(j['area'])
    if moon: out+=['sky '+f(moon[2]),'moon '+f(moon[0])+' '+f(moon[1])]
    seen=j.get('seen')
    # Only sun, sky and flames already: nothing to leave out.
    if j['area'] in KEEP or not [l for l in j['lights'] if l['kind'] not in('sky','sun','fire')]: seen=None
    for k in('glow','panes'):
        if seen and j.get('new_'+k,j.get(k))!=j.get(k): out.append('new '+k+' '+' '.join(j['new_'+k]))
    if seen and j.get('backdrop'): out.append('new backdrop '+' '.join(j['backdrop']))
    for l in j['lights']:
        if moon and l['kind'] in('sky','sun'): continue
        if l['kind']=='fire' and j['area'] in FLAME: l['color']=FLAME[j['area']]
        c=f([x*(FIRE.get(j['area'],1) if l['kind']=='fire' else 1) for x in l['color']])
        old='old ' if seen else ''
        if l['kind']=='sky': out.append(old+'sky '+c)
        elif l['kind']=='sun': out.append(old+'sun '+f(l['at'],4)+' '+c)
        else: out.append(('old ' if seen or (l['kind']!='fire' and j['area'] in HIDDEN) else '')+('fire ' if l['kind']=='fire' else 'lamp ')+f(l['at']+[l['range']],0)+(' 18 ' if l['kind']=='fire' else ' 30 ')+c)
    for l in seen or []:
        own=next((k for at,k in TWEAK.get(j['area'],[]) if l.get('at') and sum((a-b)**2 for a,b in zip(l['at'],at))<900),(1,1,1))
        c=f([x*k*m for x,k,m in zip(l['color'],EYE.get(j['area'],[1,1,1]),own)])
        if l['kind']=='sky': out.append('new sky '+c)
        elif l['kind']=='sun': out.append('new sun '+f(l['at'],4)+' '+c)
        elif l['kind']=='window': out.append('new window '+f(l['at'],0)+' '+f(l['facing'],2)+' '+f([l['radius']],0)+' '+c)
        else: out.append('new '+l['kind']+' '+f(l['at']+[l['range'],l['radius']],0)+' '+c)
    out+=MORE.get(j['area'],[])+['']
out+=[f'like {int(n,16):x} {int(o,16):x}' for n,o in LIKE.items()]+['']
open(sys.argv[2],'w').write('\n'.join(out))

