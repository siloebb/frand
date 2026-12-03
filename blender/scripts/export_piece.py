"""Exports pieces, each in its own folder, for the open scene's body. Neither saves nor changes the .blend.
Blender -b <body scene>.blend -P export_piece.py -- <Bevy assets folder> hat/straw [other/piece...]   (or --all: the ones that already have a folder)
  pieces/<slot>/<piece>/piece.json     name, colors and which bodies it fits (same for all bodies)
  pieces/<slot>/<piece>/<body>.glb     the mesh fitted to that body, with only the bones it uses
  pieces/<slot>/<piece>/<body>.json    if needed: how it sways and which skin it hides, on that body
  bodies/*.json                        copy of blender/body_kinds
"""
import bpy, json, os, shutil, sys
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE); import pieces_panel as pp, slim_glb
OUT, *WHICH = sys.argv[sys.argv.index('--') + 1:]
if WHICH == ['--all']:      # the ones that already have a folder. One that no longer exists in Blender loses its folder
    WHICH = []; root = os.path.join(OUT, 'pieces')
    for slot in sorted(os.listdir(root)) if os.path.isdir(root) else []:
        for piece in sorted(os.listdir(os.path.join(root, slot))) if os.path.isdir(os.path.join(root, slot)) else []:
            d = os.path.join(root, slot, piece)
            if not os.path.exists(os.path.join(d, 'piece.json')): continue
            with open(os.path.join(d, 'piece.json'), encoding='utf-8') as f:
                if json.load(f).get('origin') == 'frand': continue      # came from a .frand: does not live in Blender
            if piece in pp.info().get(slot, dict(variants={}))['variants']: WHICH.append(f'{slot}/{piece}')
            else: shutil.rmtree(d); print('REMOVED', f'{slot}/{piece}', '(no longer exists in Blender)')
KINDS = os.path.join(HERE, '..', 'body_kinds'); loaded = {}
for f in sorted(os.listdir(KINDS)):
    if f.endswith('.json'):
        with open(os.path.join(KINDS, f), encoding='utf-8') as a: j = json.load(a)
        assert j['id'] == f[:-5], f'{f}: the id must be the file name'; loaded[j['id']] = j
shutil.copytree(KINDS, os.path.join(OUT, 'bodies'), dirs_exist_ok=True, ignore=shutil.ignore_patterns('.*'))
body = next(i for i, j in loaded.items() if j.get('model') == pp.current_body())
chain, x = [], body      # female_body -> human_body -> body
while x: chain.append(x); x = loaded[x].get('base')
sc = bpy.context.scene; pp.animate('body'); pp.split_up(False); pp.measure(); sc.frame_set(1); pp.express({}); pp.factory(); pp.undress()
esq = bpy.data.objects['Skeleton']
def skin(faces):
    """The hidden skin: points, in ranges [from, to]. A triangle vanishes when all three points are on the list, except those in "less" (they touch three hidden points, but stay)."""
    me = bpy.data.objects['Body'].data; some = set(faces); pts = {v for f in faces for v in me.polygons[f].vertices}; limits = []
    for v in sorted(pts):
        if limits and limits[-1][1] == v: limits[-1][1] = v + 1
        else: limits.append([v, v + 1])
    me.calc_loop_triangles()
    return dict(points=[[a + 1, b] for a, b in limits], less=[sorted(v + 1 for v in t.vertices) for t in me.loop_triangles if t.polygon_index not in some and pts.issuperset(t.vertices)])
def loose(o):      # in the game the code drives the shape keys: no drivers and value 0
    sk = o.data.shape_keys
    if sk:
        if sk.animation_data: sk.animation_data_clear()
        for kb in sk.key_blocks[1:]: kb.value = 0
for who in WHICH:
    slot, piece = who.split('/'); p = pp.info()[slot]; v = p['variants'][piece]
    if not set(v.get('fits', ['human_body'])) & set(chain): print('SKIPPED', who, '(does not fit', body + ')'); continue
    objs = [bpy.data.objects[f'{s}__{piece}'] for s in pp.slots(slot)]
    has_key = any(o.data.shape_keys for o in objs)      # eyebrow: the expressions go along
    for o in objs: loose(o)
    for o in bpy.data.objects: o.select_set(False)
    for o in [esq] + objs: o.hide_viewport = o.hide_render = False; o.hide_set(False); o.location = (0, 0, 0); o.select_set(True)
    bpy.context.view_layer.update(); bpy.context.view_layer.objects.active = esq
    folder = os.path.join(OUT, 'pieces', slot, piece); os.makedirs(folder, exist_ok=True); src_file = os.path.join(folder, body + '.glb')
    bpy.ops.export_scene.gltf(filepath=src_file, use_selection=True, export_yup=True, export_extras=False, export_skins=True, export_animations=False, export_apply=False, export_morph=has_key, export_morph_normal=has_key)
    slim_glb.slim(src_file, ''); slim_glb.only_the_piece(src_file)
    with open(os.path.join(folder, 'piece.json'), 'w', encoding='utf-8') as f:
        json.dump(dict(id=piece, slot=slot, name=v['name'], covers=v['covers'], fits=v.get('fits', ['human_body']), fields=v['fields']), f, indent=1, ensure_ascii=False); f.write('\n')
    # what only applies to this body: the springs and the hidden skin
    only = {}; springs = {n.partition('#')[2] or '0': m for n, m in json.loads(esq['springs']).items() if n.split('#')[0] == f'{slot}__{piece}'}
    if springs: only['springs'] = list(springs.values())
    if any(o.get('skin') for o in objs): only['skin'] = skin(sorted({f for o in objs for f in o.get('skin', [])}))
    if only or os.path.exists(os.path.join(folder, body + '.json')):
        with open(os.path.join(folder, body + '.json'), 'w', encoding='utf-8') as f: json.dump(only, f, ensure_ascii=False, separators=(',', ':')); f.write('\n')
    print('PIECE', who, body, os.path.getsize(src_file), 'bytes')
