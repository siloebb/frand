"""Packs a base into one .frand: base.json for the app and bodies/<body>.glb. Does not need bpy.
python3 pack_base.py bases/<base>/base.json <folder with <body>.glb and <body>.json> [out.frand]
The app's base.json has what the interface needs: bodies (regions, animations, height), regions (group, color, side) and slots.
The cutting rules (anatomy) stay out: they are only for Blender.
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import frand_file

src, built = sys.argv[1], sys.argv[2]
with open(src, encoding='utf-8') as f: B = json.load(f)
out = sys.argv[3] if len(sys.argv) > 3 else os.path.join(frand_file.FOLDER, 'bases', B['name'] + '.frand')
A = B['anatomy']

# group of each region: the chain it comes from, or the part it was carved from (head, face)
group = {}
for cname, c in A['chains'].items():
    for s in c['segments'] + [d for d in c.get('digits', {}) if d != 'in']: group[s] = cname
for base, spec in A.get('parts', {}).items():
    g = base if base in ('head', 'face') else group.get(base, base)
    group[spec.get('rest', base)] = g
    for p in spec['parts']: group[p] = g if p != 'face' else 'face'
ORDER = ['head', 'face', 'trunk', 'arm', 'leg']

files, bodies, regions = {}, [], {}
for bid, b in B['bodies'].items():
    with open(os.path.join(built, bid + '.json')) as f: info = json.load(f)
    with open(os.path.join(built, bid + '.glb'), 'rb') as f: files[f'bodies/{bid}.glb'] = f.read()
    bodies.append({'id': bid, 'title': b.get('title', bid.title()), 'height': info['height'], 'animations': info['animations'], 'regions': info['regions']})
    for r in info['regions']:
        side = r[-1] if r[-2:] in ('_L', '_R') else ''
        name = r[:-2] if side else r
        regions[r] = {'name': name, 'side': side, 'group': group.get(name, 'trunk'), 'color': A['colors'][name]}
app = {'file_format': frand_file.FORMAT, 'id': B['name'], 'title': B.get('title', B['name']), 'skin': B.get('skin', '#F2D3C2'),
       'groups': [g for g in ORDER if any(r['group'] == g for r in regions.values())],
       'bodies': bodies, 'regions': regions, 'slots': B.get('slots', [])}
files['base.json'] = frand_file.text(app)
frand_file.write(out, files)
print('FRAND', out, len(bodies), 'bodies', len(regions), 'regions', len(app['slots']), 'slots')
