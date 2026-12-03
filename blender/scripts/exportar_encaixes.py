"""Exporta os encaixes do corpo da cena aberta: onde ficam os pontos em que cada peca e costurada. Nao salva nem altera o .blend.
Blender -b <cena do corpo>.blend -P exportar_encaixes.py -- <pasta assets do Bevy>
  encaixes/<corpo>.json   {"mao_E": [[x, y, z], ...], ...}   dos grupos de vertices borda_<encaixe>, no sistema do .glb. Lugares, e nao numeros de vertice: os numeros mudam
"""
import bpy, json, os, sys
SAIDA = os.path.join(sys.argv[sys.argv.index('--') + 1], 'encaixes'); os.makedirs(SAIDA, exist_ok=True)
c = bpy.data.objects['Corpo']; g = {x.index: x.name[6:] for x in c.vertex_groups if x.name.startswith('borda_')}; r = {n: [] for n in g.values()}
for v in c.data.vertices:
    for x in v.groups:
        if x.group in g and x.weight > 0: r[g[x.group]].append([round(a, 6) + 0.0 for a in (v.co.x, v.co.z, -v.co.y)])
with open(os.path.join(SAIDA, bpy.context.scene['corpo'] + '.json'), 'w', encoding='utf-8') as f: f.write('{\n' + ',\n'.join(f' {json.dumps(k)}: {json.dumps(v)}' for k, v in sorted(r.items())) + '\n}\n')
print('ENCAIXES', bpy.context.scene['corpo'], {k: len(v) for k, v in r.items()})
