"""Exports to Bevy. Neither saves nor changes the .blend.
Blender -b <body scene>.blend --python export_glb.py -- <output folder> [--merged]
  <body>.glb    body + ALL the separate pieces, one skeleton, shape keys and the body animation
  <body>.json   body controls (measures.py), parts and fields (parts.py) and spring bones (springs.py), for the engine to read
  drawings/     copy of blender/drawings (iris, pupil)
  merged.glb    only with --merged: one combination merged into a single mesh (to compare the seam)
"""
import bpy, json, os, shutil, sys
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE); import pieces_panel as pp, measures, springs, slim_glb
OUT = sys.argv[sys.argv.index('--') + 1]; os.makedirs(OUT, exist_ok=True)
sc = bpy.context.scene; pp.animate('body'); pp.split_up(False); pp.measure(); sc.frame_set(1)
pp.express({}); pp.factory(); pp.undress()
esq, body, merged = (bpy.data.objects[n] for n in ('Skeleton', 'Body', 'Character'))
def loose(o):
    # in the game the code drives the shape keys: exports without drivers and with value 0
    sk = o.data.shape_keys
    if sk:
        if sk.animation_data: sk.animation_data_clear()
        for kb in sk.key_blocks[1:]: kb.value = 0
def export(name, objs):
    for o in bpy.data.objects: o.select_set(False)
    for o in [esq] + objs:
        o.hide_viewport = o.hide_render = False; o.hide_set(False); o.location = (0, 0, 0)
        o.select_set(True)
        if o is not esq: loose(o)
    bpy.context.view_layer.update(); bpy.context.view_layer.objects.active = esq
    bpy.ops.export_scene.gltf(filepath=os.path.join(OUT, name), use_selection=True, export_yup=True, export_extras=True,
        export_skins=True, export_morph=True, export_morph_normal=True, export_animations=True, export_animation_mode='ACTIVE_ACTIONS', export_apply=False)
    # the animation only rotates bones (the hips also move); scale and distance stay free for the body controls
    bones = slim_glb.slim(os.path.join(OUT, name), measures.HIPS); print('BONES PER MESH', max(bones.values()), 'at most;', sum(bones.values()) // len(bones), 'on average')
    print('EXPORTED', name, len(objs), 'objects', os.path.getsize(os.path.join(OUT, name)) // 1024, 'KB')
name = pp.current_body()
if '--merged' in sys.argv: export('merged.glb', [merged])
export(name + '.glb', [body] + pp.pieces() + pp.clothes())

dst = os.path.join(OUT, 'drawings')
if os.path.exists(dst): shutil.rmtree(dst)
shutil.copytree(os.path.join(HERE, '..', 'drawings'), dst, ignore=shutil.ignore_patterns('.*'))
with open(os.path.join(OUT, name + '.json'), 'w', encoding='utf-8') as f:
    json.dump(dict(measures.table(esq), parts=[dict(p, base=b, variants=[dict(v, id=n) for n, v in p['variants'].items()]) for b, p in pp.info().items()], palettes=json.loads(sc['palettes']), hairstyles=pp.hairstyles(), expressions=pp.expressions(), mask=[n for n in sc['mask'].split(',') if n], **springs.table(esq)), f, indent=1, ensure_ascii=False)
