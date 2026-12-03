"""Builds a .frand file: a zip with the piece already fitted to all bodies. Whoever imports it in the app does not need Blender.
Blender -b --factory-startup -P blender/scripts/frand.py -- model.glb sheet.json output.frand     (or from the panel: Export .frand)

sheet.json says what the piece is:
  {"name": "Cape", "slot": "back", "made_for": "male_body"}                the minimum
  "id": "cape"                          piece code; without it, taken from the name
  "fits": ["human_body"]                body kinds it goes on
  "sways": false | {"lower_part": 0.85}      without it, decides automatically
  "attach", "covers", "show_skin", "settle", "size", "spin", "move"     like the options of import_piece.py
  "credit": "Cape, by Someone, CC-BY 4.0, https://..."      who made it: goes along with the piece and with the characters that wear it
  "fields": [{"material": "Hem", "name": "Golden hem", "default": "#E0B020"}]      changes the name or factory color of that material's field

Eye and mouth: how the model must be is in face_pieces.py.
Inside the .frand: piece.json, original.glb, photo.png and, for each body, <body>.glb and (if needed) <body>.json."""
import bpy, json, os, re, shutil, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE) if HERE not in sys.path else None
import frand_file
KEYS = {'name', 'id', 'slot', 'made_for', 'fits', 'sways', 'attach', 'covers', 'show_skin', 'settle', 'size', 'spin', 'move', 'fields', 'credit'}
class Error(Exception): pass
def kinds():
    d = os.path.join(HERE, '..', 'body_kinds'); r = {}
    for f in os.listdir(d):
        if f.endswith('.json'):
            with open(os.path.join(d, f), encoding='utf-8') as a: r[f[:-5]] = json.load(a)
    return r
def code(t):
    import import_piece; return import_piece.clean(t).replace('-', '_')
def options(f):
    r = ['--title', f['name']]
    if f.get('attach'): r += ['--attach', f['attach']]
    if 'covers' in f: r += ['--covers', ','.join(f['covers']) or 'nothing']
    if f.get('show_skin'): r += ['--show-skin']
    if f.get('settle'): r += ['--settle']
    b = f.get('sways')
    if b is False: r += ['--sways', 'no']
    elif isinstance(b, dict): r += ['--sways', str(b['lower_part'])]
    if f.get('size', 1) != 1: r += ['--scale', str(f['size'])]
    for k in ('spin', 'move'):
        if k in f: r += ['--' + k, *map(str, f[k])]
    return r
def store_original(objs, src_file):
    """scene objs in a .glb, with the images inside. The "sways" vertex group goes as an attribute, because the .glb loses groups."""
    for o in bpy.data.objects: o.select_set(False)
    created = []
    for o in objs:
        o.hide_set(False); o.select_set(True); g = o.vertex_groups.get('sways')
        if g and '_sways' not in o.data.attributes:
            a = o.data.attributes.new('_sways', 'FLOAT', 'POINT'); created.append(o)
            for v in o.data.vertices: a.data[v.index].value = max((x.weight for x in v.groups if x.group == g.index), default=0)
    keys = any(o.data.shape_keys for o in objs)      # the .glb does not keep the keys if modifiers are applied
    try: bpy.ops.export_scene.gltf(filepath=src_file, use_selection=True, export_yup=True, export_apply=not keys, export_skins=False, export_morph=keys, export_animations=False, export_attributes=True, export_extras=False)
    finally:
        for o in created: o.data.attributes.remove(o.data.attributes['_sways'])
def pack_up(model, original, sheet, out):
    """model: what the piece is fitted from. original: the same model as .glb, stored in the package (the .glb cuts faces into triangles, which changes the sway a little). Returns (warnings, id)."""
    if not isinstance(sheet, dict) or set(sheet) - KEYS: raise Error('the sheet has a field I do not know: ' + ', '.join(sorted(set(sheet) - KEYS)) if isinstance(sheet, dict) else 'the sheet is wrong')
    for k in ('name', 'slot', 'made_for'):
        if not isinstance(sheet.get(k), str) or not sheet[k].strip(): raise Error(f'"{k}" is missing in the sheet')
    T = kinds(); made = T.get(sheet['made_for'], {}).get('model')
    if not made: raise Error(f"made_for: use one of these: {', '.join(sorted(k for k, j in T.items() if 'model' in j))}")
    pid = sheet.get('id') or code(sheet['name']); tmp = tempfile.mkdtemp()
    try:
        env = dict(os.environ, BLENDER=bpy.app.binary_path, PIECES=f'{tmp}/pieces', FRAND=f'{tmp}/frand', WORK=f'{tmp}/job'); os.makedirs(f'{tmp}/pieces'); os.makedirs(f'{tmp}/job')
        p = subprocess.run([os.path.join(HERE, '..', 'import.sh'), made, model, sheet['slot'], pid, *options(sheet)], env=env, capture_output=True, text=True, encoding='utf-8')
        ls = p.stdout.splitlines(); error = next((l[6:] for l in ls if l.startswith('ERROR ')), None)
        if error or not any(l.startswith('DONE') for l in ls): raise Error(error or 'the fitting stopped halfway')
        files = frand_file.read(f"{tmp}/frand/pieces/{sheet['slot']}/{pid}.frand"); j = json.loads(files['piece.json'])
        with open(f"{tmp}/pieces/{sheet['slot']}/{pid}.json", encoding='utf-8') as a: mats = json.load(a)['materials']
        j = {**{k: x for k, x in j.items() if k != 'order'}, 'made_for': sheet['made_for'], 'fits': sheet.get('fits', ['human_body'])}
        if 'sways' in sheet: j['sways'] = sheet['sways']
        if 'credit' in sheet: j['credit'] = sheet['credit']
        # which material each field came from
        slot_color = any(c['id'] == 'color' for c in j['fields'])
        by_id = {m.get('paints') or ('color' if i == 0 and slot_color else m['id']): m['name'] for i, m in enumerate(mats) if not m.get('skin')}
        for c in j['fields']:
            if c['id'] in by_id: c['material'] = by_id[c['id']]
        for x in sheet.get('fields', []):
            c = next((c for c in j['fields'] if c.get('material', '').lower() == str(x.get('material', '')).lower()), None)
            if not c: raise Error(f"fields: could not find the material '{x.get('material')}'. The ones that exist: {', '.join(c['material'] for c in j['fields'] if 'material' in c)}")
            if 'name' in x: c['name'] = x['name']
            if 'default' in x:
                if not re.fullmatch(r'#[0-9A-Fa-f]{6}', x['default']): raise Error(f"fields: the color {x['default']} is wrong (use #RRGGBB)")
                c['default'] = x['default'].upper()
        files['piece.json'] = frand_file.text(j)
        with open(original, 'rb') as a: files['original.glb'] = a.read()
        f = subprocess.run([bpy.app.binary_path, '-b', '--factory-startup', f'{tmp}/job/{made}.blend', '-P', os.path.join(HERE, 'frand.py'), '--', '--photo', sheet['slot'], pid, f'{tmp}/photo.png'], capture_output=True, text=True)
        warnings = [l[8:] for l in ls if l.startswith('WARNING ')] + ([] if os.path.exists(f'{tmp}/photo.png') else ['could not take the photo'])
        if os.path.exists(f'{tmp}/photo.png'):
            with open(f'{tmp}/photo.png', 'rb') as a: files['photo.png'] = a.read()
        frand_file.write(out, files); return warnings, pid
    finally: shutil.rmtree(tmp, ignore_errors=True)
def photo(slot, piece, out):
    from mathutils import Vector
    import pieces_panel as pp
    sc = bpy.context.scene; pp.animate('body'); pp.split_up(False); pp.measure(); sc.frame_set(1); pp.express({}); pp.factory(); pp.colorize(False); pp.wear(slot, piece)
    sc.render.engine = 'BLENDER_WORKBENCH'; sh = sc.display.shading; sh.light = 'STUDIO'; sh.color_type = 'TEXTURE'; sh.show_specular_highlight = False; sh.background_type = 'VIEWPORT'; sh.background_color = (.82, .84, .88); sc.view_settings.view_transform = 'Standard'
    cam = bpy.data.cameras.new('cam'); co = bpy.data.objects.new('cam', cam); sc.collection.objects.link(co); sc.camera = co; cam.type = 'ORTHO'
    ps = [o.matrix_world @ v.co for s in pp.slots(slot) for o in [bpy.data.objects[f'{s}__{piece}']] for v in o.data.vertices]
    a, z = (Vector([f(p[i] for p in ps) for i in range(3)]) for f in (min, max)); d = Vector((.6, 1, .15) if slot == 'back' else (.45, -1, .12)).normalized()
    co.location = (a + z) / 2 + d * 3; co.rotation_euler = (-d).to_track_quat('-Z', 'Y').to_euler(); cam.ortho_scale = max((z - a).length * 1.05, .3)
    sc.render.resolution_x = sc.render.resolution_y = 256; sc.render.resolution_percentage = 100; sc.render.film_transparent = False; sc.render.use_stamp = False; sc.render.image_settings.file_format = 'PNG'; sc.render.filepath = out
    for k in ('use_stamp_date', 'use_stamp_time', 'use_stamp_render_time', 'use_stamp_frame', 'use_stamp_camera', 'use_stamp_scene', 'use_stamp_filename'): setattr(sc.render, k, False)      # nothing about the author's computer
    bpy.ops.render.render(write_still=True)
def command_line(a):
    if a[:1] == ['--photo']: photo(*a[1:]); return
    if len(a) != 3: raise Error('usage: model sheet.json output.frand')
    model, fic, out = map(os.path.abspath, a)
    if not out.endswith('.frand'): raise Error('the output must end in .frand')
    try:
        with open(fic, encoding='utf-8') as f: sheet = json.load(f)
    except (OSError, ValueError) as e: raise Error(f'the sheet did not open: {e}')
    tmp = tempfile.mkdtemp()
    try:
        original = model
        if not model.lower().endswith('.glb'):      # any other format becomes a .glb, with the images inside
            import import_piece
            bpy.ops.wm.read_factory_settings(use_empty=True)
            try: new_ones = import_piece.open_up(model)
            except import_piece.Error as e: raise Error(str(e))
            original = f'{tmp}/original.glb'; store_original([o for o in new_ones if o.type == 'MESH'], original)
        elif not os.path.isfile(model): raise Error(f'could not find the file {model}')
        warnings, pid = pack_up(model, original, sheet, out)
    finally: shutil.rmtree(tmp, ignore_errors=True)
    for x in warnings: print('WARNING', x)
    print('FRAND', pid, out, os.path.getsize(out), 'bytes')
if __name__ == '__main__' and '--' in sys.argv:
    try: command_line(sys.argv[sys.argv.index('--') + 1:])
    except Error as e: print('NOT PACKED:', e); sys.exit(1)
