"""python3 list.py FITS OUT: the lights fit.py found, as rt/relight_areas.txt."""
import json,sys,glob,os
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
FLOOR={'090':-500,'093':-500}
LIKE={}
for new in '078 079 07a 07b 07d 08a 08d 0a1 0a3 0a5 0ab 0ac 0ff 100 10a 10b 11a'.split(): LIKE[new]='070'
for new in '072 073 074 075 076 077'.split(): LIKE[new]='071'
for new in '0a4 0a6 0a7'.split(): LIKE[new]='0a2'
out=['# Written by tools/relight-fit: see rt/relight.rs.\n']
for p in sorted(glob.glob(os.path.join(sys.argv[1],'*.json'))):
    j=json.load(open(p))
    if j['area'] in('070','071','0a2') or j.get('skip') or j['area'] in LIKE: continue
    out.append(f"area {int(j['area'],16):x} {NAMES.get(j['area'],'')}".rstrip())
    j['box'][0][1]=FLOOR.get(j['area'],j['box'][0][1])
    out.append('box '+f([x-50 for x in j['box'][0]]+[x+50 for x in j['box'][1]],0))
    out.append('ambient '+f(j['ambient']))
    out.append('gain '+f([GAIN.get(j['area'],j['gain'])],2))
    if j['area'] in('0f5',): out.append('paint 1')
    if j.get('glow'): out.append('glow '+' '.join(j['glow']))
    if j.get('panes'): out.append('panes '+' '.join(j['panes']))
    for l in j['lights']:
        c=f([x*(FIRE.get(j['area'],1) if l['kind']=='fire' else 1) for x in l['color']])
        if l['kind']=='sky': out.append('sky '+c)
        elif l['kind']=='sun': out.append('sun '+f(l['at'],4)+' '+c)
        else: out.append(('fire ' if l['kind']=='fire' else 'lamp ')+f(l['at']+[l['range']],0)+(' 18 ' if l['kind']=='fire' else ' 30 ')+c)
    out+=MORE.get(j['area'],[])+['']
out+=[f'like {int(n,16):x} {int(o,16):x}' for n,o in LIKE.items()]+['']
open(sys.argv[2],'w').write('\n'.join(out))

