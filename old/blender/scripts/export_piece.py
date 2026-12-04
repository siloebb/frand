"""Exports pieces, each in its own .frand, for the open scene's body. Neither saves nor changes the .blend.
Blender -b <body scene>.blend -P export_piece.py -- <frand folder> hat/straw [other/piece...]   (or --all: every piece of the scene)
  pieces/<slot>/<piece>.frand     see frand_file.py. Each body changes only its own part of the file
"""
import bpy, json, os, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE); import pieces_panel as pp, slim_glb, frand_file
OUT, *WHICH = sys.argv[sys.argv.index('--') + 1:]
if WHICH == ['--all']:      # every piece. A .frand that no longer exists in Blender leaves
    WHICH = [f'{s}/{v}' for s, p in pp.info().items() for v in p['variants']]; root = os.path.join(OUT, 'pieces')
    for slot in sorted(os.listdir(root)) if os.path.isdir(root) else []:
        for f in sorted(os.listdir(os.path.join(root, slot))) if os.path.isdir(os.path.join(root, slot)) else []:
            p = os.path.join(root, slot, f)
            # one that came ready from outside does not live in Blender
            if f.endswith('.frand') and f'{slot}/{f[:-6]}' not in WHICH and frand_file.sheet(p).get('origin') != 'frand': os.remove(p); print('REMOVED', f'{slot}/{f[:-6]}', '(no longer exists in Blender)')
KINDS = os.path.join(HERE, '..', 'body_kinds'); loaded = {}
for f in sorted(os.listdir(KINDS)):
    if f.endswith('.json'):
        with open(os.path.join(KINDS, f), encoding='utf-8') as a: j = json.load(a)
        assert j['id'] == f[:-5], f'{f}: the id must be the file name'; loaded[j['id']] = j
IMPORTED = os.environ.get('PIECES') or os.path.join(HERE, '..', 'pieces')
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
    dest = os.path.join(OUT, 'pieces', slot, piece + '.frand'); mine = {body + '.glb': None, body + '.json': None}
    if not set(v.get('fits', ['human_body'])) & set(chain):
        print('SKIPPED', who, '(does not fit', body + ')')
        if os.path.exists(dest): frand_file.update(dest, mine)
        continue
    objs = [bpy.data.objects[f'{s}__{piece}'] for s in pp.slots(slot)]
    has_key = any(o.data.shape_keys for o in objs)      # eyebrow: the expressions go along
    for o in objs: loose(o)
    for o in bpy.data.objects: o.select_set(False)
    for o in [esq] + objs: o.hide_viewport = o.hide_render = False; o.hide_set(False); o.location = (0, 0, 0); o.select_set(True)
    bpy.context.view_layer.update(); bpy.context.view_layer.objects.active = esq
    tmp = tempfile.TemporaryDirectory(); src_file = os.path.join(tmp.name, body + '.glb')
    bpy.ops.export_scene.gltf(filepath=src_file, use_selection=True, export_yup=True, export_extras=False, export_skins=True, export_animations=False, export_apply=False, export_morph=has_key, export_morph_normal=has_key)
    slim_glb.slim(src_file, ''); slim_glb.only_the_piece(src_file)
    with open(src_file, 'rb') as f: mine[body + '.glb'] = f.read()
    tmp.cleanup(); src = os.path.join(IMPORTED, slot, piece + '.json'); origin, credit = 'factory', {}
    if os.path.exists(src):
        origin = 'imported'
        with open(src, encoding='utf-8') as f: credit = {k: x for k, x in json.load(f).items() if k == 'credit'}
    mine['piece.json'] = frand_file.text(dict(file_format=frand_file.FORMAT, id=piece, slot=slot, name=v['name'], origin=origin, order=list(p['variants']).index(piece), covers=v['covers'], fits=v.get('fits', ['human_body']), **credit, fields=v['fields']))
    # what only applies to this body: the springs and the hidden skin
    only = {}; springs = {n.partition('#')[2] or '0': m for n, m in json.loads(esq['springs']).items() if n.split('#')[0] == f'{slot}__{piece}'}
    if springs: only['springs'] = list(springs.values())
    if any(o.get('skin') for o in objs): only['skin'] = skin(sorted({f for o in objs for f in o.get('skin', [])}))
    if only: mine[body + '.json'] = frand_file.text(only, short=True)
    frand_file.update(dest, mine); print('PIECE', who, body, len(mine[body + '.glb']), 'bytes')
