"""Exports the sockets of the open scene's body: where the points are to which each piece is sewn. Neither saves nor changes the .blend.
Blender -b <body scene>.blend -P export_sockets.py -- <Bevy assets folder>
  sockets/<body>.json   {"hand_L": [[x, y, z], ...], ...}   from the vertex groups border_<socket>, in the .glb's axes. Places, not vertex numbers: the numbers change
"""
import bpy, json, os, sys
OUT = os.path.join(sys.argv[sys.argv.index('--') + 1], 'sockets'); os.makedirs(OUT, exist_ok=True)
c = bpy.data.objects['Body']; g = {x.index: x.name[7:] for x in c.vertex_groups if x.name.startswith('border_')}; r = {n: [] for n in g.values()}
for v in c.data.vertices:
    for x in v.groups:
        if x.group in g and x.weight > 0: r[g[x.group]].append([round(a, 6) + 0.0 for a in (v.co.x, v.co.z, -v.co.y)])
with open(os.path.join(OUT, bpy.context.scene['body'] + '.json'), 'w', encoding='utf-8') as f: f.write('{\n' + ',\n'.join(f' {json.dumps(k)}: {json.dumps(v)}' for k, v in sorted(r.items())) + '\n}\n')
print('SOCKETS', bpy.context.scene['body'], {k: len(v) for k, v in r.items()})
