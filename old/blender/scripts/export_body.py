"""Exports the open scene's body to .frand files (see frand_file.py). Neither saves nor changes the .blend.
Blender -b <body scene>.blend -P export_body.py -- <frand folder>
  bodies/<body>.frand          this body: skeleton, skin, animation, sockets and its own numbers
  bodies/<what it is>.frand    what both bodies share: slots, parts, fields, colors, expressions, controls and drawings
  bodies/<others>.frand        the rest of blender/body_kinds
The pieces go each in its own file (export_piece.py)."""
import bpy, json, os, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE); import pieces_panel as pp, measures, springs, slim_glb, frand_file, soft
OUT = os.path.join(sys.argv[sys.argv.index('--') + 1], 'bodies')
sc = bpy.context.scene; pp.animate('body'); pp.split_up(False); pp.measure(); sc.frame_set(1); pp.express({}); pp.factory(); pp.undress()
esq, body = bpy.data.objects['Skeleton'], bpy.data.objects['Body']; KINDS = os.path.join(HERE, '..', 'body_kinds'); kinds = {}
for f in sorted(os.listdir(KINDS)):
    if f.endswith('.json'):
        with open(os.path.join(KINDS, f), encoding='utf-8') as a: kinds[f[:-5]] = json.load(a)
        assert kinds[f[:-5]]['id'] == f[:-5], f'{f}: the id must be the file name'
me = next(i for i, j in kinds.items() if j.get('model') == pp.current_body()); up = kinds[me]['base']
def glb():
    for o in bpy.data.objects: o.select_set(False)
    for o in (esq, body): o.hide_viewport = o.hide_render = False; o.hide_set(False); o.location = (0, 0, 0); o.select_set(True)
    sk = body.data.shape_keys
    if sk:      # in the game the code drives the shape keys: no drivers and value 0
        if sk.animation_data: sk.animation_data_clear()
        for kb in sk.key_blocks[1:]: kb.value = 0
    bpy.context.view_layer.update(); bpy.context.view_layer.objects.active = esq
    with tempfile.TemporaryDirectory() as t:
        p = os.path.join(t, 'body.glb')
        bpy.ops.export_scene.gltf(filepath=p, use_selection=True, export_yup=True, export_extras=True, export_skins=True, export_morph=True, export_morph_normal=True, export_animations=True, export_animation_mode='ACTIVE_ACTIONS', export_apply=False)
        # the animation only rotates bones (the hips also move); scale and distance stay free for the body controls
        slim_glb.slim(p, measures.HIPS); slim_glb.no_springs(p)
        with open(p, 'rb') as f: return f.read()
def sockets():
    g = {x.index: x.name[7:] for x in body.vertex_groups if x.name.startswith('border_')}; r = {n: [] for n in g.values()}
    for v in body.data.vertices:
        for x in v.groups:      # places, not vertex numbers: the numbers change
            if x.group in g and x.weight > 0: r[g[x.group]].append([round(a, 6) + 0.0 for a in (v.co.x, v.co.z, -v.co.y)])
    return ('{\n' + ',\n'.join(f' {json.dumps(k)}: {json.dumps(v)}' for k, v in sorted(r.items())) + '\n}\n').encode()
def drawings():
    r, root = {}, os.path.join(HERE, '..', 'drawings')
    for d in sorted(os.listdir(root)):
        for f in sorted(os.listdir(os.path.join(root, d))) if os.path.isdir(os.path.join(root, d)) else []:
            if f.endswith('.png') and not f.startswith('.'):
                with open(os.path.join(root, d, f), 'rb') as a: r[f'drawings/{d}/{f}'] = a.read()
    return r
t = measures.table(esq); own = dict(root=t.pop('root'), colliders=springs.table(esq)['colliders']); soft_ = soft.table(esq, json.loads(sc.get('soft', '{}')))
if soft_: own['soft'] = soft_
shared = dict(t, parts=[{'base': b, **{k: x for k, x in p.items() if k != 'variants'}} for b, p in pp.info().items()], palettes=json.loads(sc['palettes']), hairstyles=pp.hairstyles(), expressions=pp.expressions())
new = {i: {'body.json': frand_file.text(dict(file_format=frand_file.FORMAT, **j))} for i, j in kinds.items()}
new[up] |= {'character.json': frand_file.text(shared), **drawings()}
new[me] |= {'character.json': frand_file.text(own), 'sockets.json': sockets(), 'body.glb': glb()}
for i, files in new.items(): frand_file.update(os.path.join(OUT, i + '.frand'), files, lambda n, i=i: i == up and n.startswith('drawings/'))
for f in sorted(os.listdir(OUT)):
    if f.endswith('.frand') and f[:-6] not in kinds: os.remove(os.path.join(OUT, f)); print('REMOVED', f)
print('EXPORTED', me, os.path.getsize(os.path.join(OUT, me + '.frand')) // 1024, 'KB')
