"""Turns a 3D model into a character piece. The piece is stored in blender/pieces/<part>/<name>.blend + .json.
In the Blender panel: "Pieces" tab > "Import piece". From the terminal, with the model already in place over the body:

  Blender -b --factory-startup blender/parts_male.blend -P blender/scripts/import_piece.py -- file.glb hat my_hat
    --title "My hat"          name shown in the panel
    --attach body             wears the body (bends with the skin). Or a bone name: Head, Spine2, LeftHand... Without it, the part's usual
    --scale 0.01  --spin 0 0 180  --move 0 0 0.1      fixes size, rotation (degrees) and place, in this order
    --covers foot             body parts that vanish with the piece worn; "nothing" for none. Without it, the part's usual
    --show-skin               does not hide the skin below (wide skirt, transparent clothing)
    --sways no                what sways. Without it, decides automatically: hanging hair and skirts. A number from 0 to 1: that part of the height, from the bottom up
    --no-arms                 sleeveless clothing: the arm skin does not count (the armpit's, which follows the arm only partly, does)
    --only-this-body          the piece fits only the body it was made on: it is not adjusted to the other, and does not show on it
    --settle                  nose, ear, hand, foot: pulls the piece's edge to the skin around the socket, and the rest goes along (model that hugged another face)
    --replace                 may overwrite an imported piece of the same name

Clothing, hair or accessory part: any mesh works.
Nose, ear, hand and foot: the mesh must have ONE hole, facing the body; the seam is sewn automatically. Ear, hand and foot: only its left one (x > 0).
Eyebrow: only its left one (x > 0), touching the forehead. Shape keys brow_raise, brow_angry and brow_sad: missing ones are made automatically. Without an image, it follows the hair color.
Each material becomes a color field. A material with an image takes the image along. On body pieces, a material named "skin" follows the skin.
Eye and mouth: see face_pieces.py.
"sways" vertex group on the mesh: only its points sway (see sway.py)."""
import bpy, bmesh, json, math, os, re, sys
from mathutils import Vector, Matrix
from mathutils.bvhtree import BVHTree
HERE = os.path.dirname(os.path.abspath(__file__)); FOLDER = os.environ.get('PIECES') or os.path.normpath(os.path.join(HERE, '..', 'pieces'))
if HERE not in sys.path: sys.path.insert(0, HERE)
import imported, sway
SOCKETS, FACE, BOUND = ('nose', 'ear', 'hand', 'foot'), ('eye', 'mouth'), 20000
IMAGE_SIDE = 512      # the puppet is small on screen: with 1024, a hat went over 1.7 MB per body
PART_NORMAL = {'eyebrow': 'Head', 'hat': 'Head', 'glasses': 'Head', 'back': 'Spine2'}      # hair: Head; the rest wears the body
UNNAMED = re.compile(r'(none|mat|material|default.*|lambert|initialshadinggroup|scene-root)(-?\d+)?')      # names the programs give by themselves
class Error(Exception): pass
def bone(n): return n.split(':')[-1].replace('_shape', '')
def project_parts():
    import parts; return parts.load(os.path.join(HERE, '..', 'parts'), empty=True)[1]
def clean(t): return re.sub(r'-+', '-', re.sub(r'[^a-z0-9]+', '-', t.lower().translate(str.maketrans('áàâãéêíóôõúüç', 'aaaaeeiooouuc')))).strip('-')[:20]
def hexa(c): return '#' + ''.join('%02X' % round(255 * min(max(12.92 * x if x <= .0031308 else 1.055 * x ** (1 / 2.4) - .055, 0), 1)) for x in c[:3])

def open_up(src_file):
    """Brings a file into the scene. Returns the new objects."""
    before = set(bpy.data.objects); e = os.path.splitext(src_file)[1].lower()
    if not os.path.isfile(src_file): raise Error(f'could not find the file {src_file}')
    try: bring(src_file, e)
    except (RuntimeError, OSError) as x: raise Error(f'the file did not open: {str(x).strip().splitlines()[0].removeprefix("Error: ")}')
    new_ones = [o for o in bpy.data.objects if o not in before]
    if not any(o.type == 'MESH' for o in new_ones): raise Error('the file has no mesh')
    return new_ones
def bring(src_file, e):
    if e in ('.glb', '.gltf'): bpy.ops.import_scene.gltf(filepath=src_file)
    elif e == '.fbx': bpy.ops.import_scene.fbx(filepath=src_file)
    elif e == '.obj': bpy.ops.wm.obj_import(filepath=src_file)
    elif e == '.blend':
        with bpy.data.libraries.load(src_file) as (src, to): to.objects = list(src.objects)
        for o in to.objects:
            if o and o.name not in bpy.context.scene.collection.all_objects: bpy.context.scene.collection.objects.link(o)
    else: raise Error(f'I cannot open {e}: use .glb, .gltf, .fbx, .obj or .blend')
def skin():
    """The whole body idle, with the default pieces: points, faces and weights."""
    pts, faces, weights = [], [], []; soft_ = json.loads(bpy.context.scene.get('soft_follows', '{}'))
    for o in bpy.data.objects:
        if o.name != 'Body' and not ('slot' in o and 'clothing' not in o and o.get('active')): continue
        n, g = len(pts), {x.index: x.name for x in o.vertex_groups if x.name.startswith('mixamorig:')}
        pts += [v.co.copy() for v in o.data.vertices]; faces += [[n + i for i in p.vertices] for p in o.data.polygons]
        for v in o.data.vertices:
            w = {}
            for x in v.groups:
                if x.group in g and x.weight > 0:      # a soft bone counts as the torso bones it follows: the stored piece does not depend on the body (imported.py gives it back)
                    k = bone(g[x.group])
                    for b, y in soft_.get(k, {k: 1}).items(): w[b] = w.get(b, 0) + x.weight * y
            weights.append(w)
    return pts, faces, weights
def image_of(m):
    """Image linked to the material's color (if any) and whether its transparency counts."""
    b = next((n for n in (m.node_tree.nodes if m and m.node_tree else []) if n.type == 'BSDF_PRINCIPLED'), None)
    if not b: return None, False
    row, seen = [l.from_node for l in b.inputs['Base Color'].links], set()
    while row:
        n = row.pop()
        if n in seen: continue
        seen.add(n)
        if n.type == 'TEX_IMAGE' and n.image: return n.image, bool(b.inputs['Alpha'].links)
        row += [l.from_node for s in n.inputs for l in s.links]
    return None, False
def texture(im, name, alfa):
    """Square copy, side 2, 4, 8... up to IMAGE_SIDE, stored inside the piece's file."""
    import numpy as np
    if not im.has_data and not im.size[0]: raise Error(f'the image {im.name} did not open')
    c = im.copy(); L = min(IMAGE_SIDE, 2 ** math.ceil(math.log2(max(c.size[0], c.size[1], 4)))); c.scale(L, L)
    a = np.empty(L * L * 4, 'f4'); c.pixels.foreach_get(a); a = a.reshape(-1, 4)
    if not alfa: a[:, 3] = 1
    if name in bpy.data.images: bpy.data.images[name].name = 'old-' + name      # the old piece, which is being replaced
    n = bpy.data.images.new(name, L, L, alpha=True); n.pixels.foreach_set(a.ravel()); n.update(); n.pack(); bpy.data.images.remove(c); return n
def body_kind(model):      # 'female' -> 'female_body'
    d = os.path.join(HERE, '..', 'body_kinds')
    for f in sorted(os.listdir(d)):
        if f.endswith('.json'):
            with open(os.path.join(d, f), encoding='utf-8') as a: j = json.load(a)
            if j.get('model') == model: return j['id']
    raise Error(f"could not find the body kind '{model}'")
def color_of(m):
    if not m: return (.5, .5, .5)
    b = next((n for n in (m.node_tree.nodes if m.node_tree else []) if n.type == 'BSDF_PRINCIPLED'), None)
    return tuple(b.inputs['Base Color'].default_value)[:3] if b else tuple(m.diffuse_color)[:3]

def store(objs, part, name, title='', attach=None, covers=None, hide=True, swap=False, before=Matrix(), sways=None, settle=False, without_arms=False, only_on_this=False):
    """objs: scene meshes, already in place. sways: None (decides automatically), False or a number from 0 to 1. Returns the list of warnings."""
    warnings, P = [], project_parts(); meshes = [o for o in objs if o.type == 'MESH']
    if part not in P: raise Error(f"part '{part}' does not exist. The ones that exist: {', '.join(P)}")
    if not re.fullmatch(r'[a-z][a-z0-9]*(_[a-z0-9]+)*', name) or len(name) > 24 or name == 'none': raise Error('piece name: lowercase letters without accents, numbers and _ (up to 24), starting with a letter')
    dest = os.path.join(FOLDER, part); src_file = os.path.join(dest, name)
    if name in P[part]['variants'] and 'imported' not in P[part]['variants'][name]: raise Error(f"'{name}' is already a factory piece of {part}")
    if os.path.exists(src_file + '.json') and not swap: raise Error(f"there is already an imported piece '{name}' em {part} (to overwrite it, check replace)")
    if not meshes: raise Error('no mesh chosen')
    socket, brow = part in SOCKETS, part == 'eyebrow'; sc = bpy.context.scene; esq = bpy.data.objects.get('Skeleton')
    if not esq or 'body' not in sc: raise Error("open a body's scene (blender/parts_male.blend)")
    if part in FACE: import face_pieces; return face_pieces.store(sys.modules[__name__], meshes, part, name, title, swap, before, only_on_this)
    bones = {bone(b.name): [round(x, 4) for x in esq.matrix_world @ b.head_local] for b in esq.data.bones if b.name.startswith('mixamorig:') and not b.name.endswith('_shape') and ':soft_' not in b.name}
    attach = attach or ('body' if socket else 'Head' if part.startswith('hair-') else PART_NORMAL.get(part, 'body'))
    if brow and attach != 'Head': raise Error('the eyebrow only attaches to the head (Head)')
    if attach != 'body' and attach not in bones: raise Error(f"bone '{attach}' does not exist")
    # 1. a single mesh, idle, in the place where it shows
    bm = bmesh.new(); uvl = bm.loops.layers.uv.new('UVMap'); sl = bm.verts.layers.float.new('sways'); marked = False; mats = []; recipes = eyebrow_keys() if brow else {}; cl = {k: bm.verts.layers.float_vector.new('key_' + k) for k in recipes}; found = set(); dg = bpy.context.evaluated_depsgraph_get(); no_uv = False
    for o in meshes:
        strip = [x for x in o.modifiers if x.type == 'ARMATURE' and x.show_viewport]
        for x in strip: x.show_viewport = False
        back_to = to_zero(o) if brow else None
        dg.update(); me = bpy.data.meshes.new_from_object(o.evaluated_get(dg)); M = before @ o.matrix_world; flip = M.determinant() < 0
        vs = [bm.verts.new(M @ v.co) for v in me.vertices]
        if brow:
            try: found |= read_keys(o, me, M, vs, cl, dg)
            finally: back_to()
        for x in strip: x.show_viewport = True
        gr = o.vertex_groups.get(sway.GROUP)
        if gr:
            marked = True
            for v, x in zip(me.vertices, vs): x[sl] = max((y.weight for y in v.groups if y.group == gr.index), default=0)
        at = None if gr else next((x for x in me.attributes if x.name.lower() == '_sways' and x.domain == 'POINT' and x.data_type == 'FLOAT'), None)      # the group, stored in a .glb (see frand.py)
        if at:
            marked = True
            for y, x in zip(at.data, vs): x[sl] = y.value
        uv = me.uv_layers.active; no_uv |= uv is None
        for p in me.polygons:
            m = me.materials[p.material_index] if p.material_index < len(me.materials) else None
            if m not in mats: mats.append(m)
            ids = list(p.vertices); ls = list(p.loop_indices)
            if flip: ids.reverse(); ls.reverse()
            if len(set(ids)) < 3: continue
            try: f = bm.faces.new([vs[i] for i in ids])
            except ValueError: continue      # repeated face
            f.material_index = mats.index(m)
            for l, li in zip(f.loops, ls): l[uvl].uv = uv.data[li].uv if uv else (0, 0)
        bpy.data.meshes.remove(me)
    if brow:      # only its left one: the other comes out mirrored
        if any(min(v.co.x for v in f.verts) < -1e-4 and max(v.co.x for v in f.verts) > 1e-4 for f in bm.faces): raise Error('the eyebrow crosses the middle of the face: model only its left one (x > 0); the other side comes out mirrored')
        other = [f for f in bm.faces if sum(v.co.x for v in f.verts) < 0]
        if len(other) == len(bm.faces): raise Error('model the eyebrow on its left side (x > 0); the other side comes out mirrored')
        if other: warnings.append('the model has both eyebrows: I used its left one, and the other came out mirrored'); bmesh.ops.delete(bm, geom=other, context='FACES')
        missing = [k for k in recipes if k not in found]
        if missing: warnings.append(f"the model does not bring {', '.join(missing)}: I made it")
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)      # the .glb splits the points at the color seams
    bmesh.ops.dissolve_degenerate(bm, edges=bm.edges, dist=1e-6); bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
    if not bm.faces: raise Error('the mesh has no faces')
    bm.verts.index_update(); bm.verts.ensure_lookup_table(); tam = [max(v.co[i] for v in bm.verts) - min(v.co[i] for v in bm.verts) for i in range(3)]
    if max(tam) > 2.5 or max(tam) < .01: raise Error(f'strange size: {max(tam):.3f} (the whole body measures 1). Fix the scale')
    if len(bm.faces) > BOUND: raise Error(f'{len(bm.faces)} faces is too many (limit {BOUND}). Reduce the mesh')
    if len(bm.faces) > BOUND // 4: warnings.append(f'{len(bm.faces)} faces: heavy for a puppet that has about 5 thousand')
    # 2. a single hole, on body pieces
    ring = None
    if socket:
        s = part if part == 'nose' else part + '_L'; cx = sum(v.co.x for v in bm.verts) / len(bm.verts)
        if s != part and cx < 0: raise Error('model the piece on its left side (x > 0); the other side comes out mirrored')
        c = bpy.data.objects['Body']; g = c.vertex_groups['border_' + s].index; b = [v for v in c.data.vertices if any(x.group == g and x.weight > 0 for x in v.groups)]
        cen = sum((v.co for v in b), Vector()) / len(b); radius = sum((v.co - cen).length for v in b) / len(b); g_ = {v.index for v in b}; on_body = next(a for a in imported.rings([list(p.vertices) for p in c.data.polygons]) if len(set(a) & g_) > len(a) / 2)
        ring = dict(center=[round(x, 5) for x in cen], radius=round(radius, 5), points=[[round(x, 5) for x in c.data.vertices[i].co] for i in reversed(on_body)])
        n_ = imported.rings([[v.index for v in f.verts] for f in bm.faces]); bm.verts.ensure_lookup_table(); co = [v.co for v in bm.verts]
        if not n_: raise Error('the piece is closed: it needs a hole, facing the body')
        k = imported.the_ring(n_, co, cen, radius)
        if k is None: raise Error('no hole in the piece is near the socket with a similar size. Put the piece in place, with the hole facing the body')
        if settle: warnings.append(f'the edge was settled on the skin: the point that moved the most, {settle_mesh(bm, n_[k], ring):.3f}')
        if len(n_) > 1: warnings.append(f'the piece has {len(n_)} holes: I used the one that matches the body, the others stay open')
    # 3. what each point takes from the skin: weights and distance
    pts, faces, weights = skin()
    if without_arms: faces = [f for f in faces if all(sum(x for k, x in weights[i].items() if imported.ARM.search(k)) < .5 for i in f)]      # sleeveless clothing: as if the body had no arms (near the armpit the cloth still follows the arm a little, like the skin)
    bvh = BVHTree.FromPolygons(pts, faces); W, gap, on_head = [], [], []
    for v in bm.verts:
        h, n, fi, d = bvh.find_nearest(v.co); gap.append(d if (v.co - h).dot(n) >= 0 else -d); w = {}; on_head.append(sum(weights[i].get('Head', 0) for i in faces[fi]) > .5 * len(faces[fi]))
        if attach != 'body': W.append({attach: 1.0}); continue
        ks = [1 / ((pts[i] - h).length + 1e-5) for i in faces[fi]]
        for i, k in zip(faces[fi], ks):
            for b, x in weights[i].items(): w[b] = w.get(b, 0) + x * k
        w4 = sorted(w.items(), key=lambda x: -x[1])[:4]; t = sum(x for _, x in w4); W.append({b: x / t for b, x in w4})
    inside = sum(x < -.002 for x in gap) / len(gap)
    eye, front, down = None, [], {k: [] for k in found}
    if brow:      # its place is counted from the eye, and its thickness from the forehead
        c = bpy.data.objects['Body']; g = c.vertex_groups['border_eye_L'].index; eye = imported.middle([v.co for v in c.data.vertices if any(x.group == g and x.weight > 0 for x in v.groups)])
        bc = BVHTree.FromPolygons([v.co for v in c.data.vertices], [list(p.vertices) for p in c.data.polygons])
        def testa(p): h = bc.ray_cast(Vector((p.x, -1, p.z)), Vector((0, 1, 0)))[0]; return h.y if h else None
        for v, fo in zip(bm.verts, gap):
            h, y = testa(v.co), v.co.y + fo; front.append(h if h is not None and abs(h - y) < .03 else y)
            for k in found:      # how far back the face goes along the way: each body has its own
                w = testa(v.co + v[cl[k]]); down[k].append(w - h if h is not None and w is not None and abs(w - h) < .05 else 0)
        m = imported.middle([v.co for v in bm.verts]) - eye; wide = max(v.co.x for v in bm.verts) - min(v.co.x for v in bm.verts)
        if wide < .002: raise Error('the eyebrow is too narrow')
        if abs(m.x) > .03 or not .02 < m.z < .1: warnings.append('the piece is far from the eyebrow\'s place (just above the eye): fix the size and the place')
        if wide > .12: warnings.append(f'the eyebrow is big: {wide:.3f} wide (ours is 0.056)')
        if min(gap) > .004: warnings.append('the eyebrow does not touch the face')
        elif max(gap) > .02: warnings.append(f'the eyebrow sticks out: {max(gap):.3f} off the face (ours is 0.004)')
        if sum(x < 0 for x in gap) / len(gap) > .6: warnings.append('most of the eyebrow is inside the face: it will vanish')
    if attach == 'body' and not socket and inside > .1: warnings.append(f'{inside:.0%} of the points are inside the skin: it will show through the clothes')
    # what stays loose, to sway
    loose, mesh_ = [False] * len(W), ([v.co.copy() for v in bm.verts], [[v.index for v in f.verts] for f in bm.faces])
    if (socket or brow) and (marked or sways): warnings.append('eyebrows do not sway' if brow else 'nose, ear, hand and foot do not sway')
    elif not socket and not brow: loose = sway.who_is_loose(*mesh_, gap, on_head, 'hair' if part.startswith('hair-') else 'clothing' if attach == 'body' else 'other', sways, [v[sl] > .05 for v in bm.verts] if marked else None, bones)
    if not any(loose) and not socket and not brow and (marked or sways): warnings.append('nothing came loose: the chosen part is too small, or nothing was left attached')
    if any(loose) and attach == 'body': W = sway.clothing_weights(*mesh_, W, loose, bones)
    pierces = []
    if attach == 'body' and not socket:
        nor = [Vector() for _ in pts]
        for f in faces:
            x = sum(((pts[b] - pts[f[0]]).cross(pts[c] - pts[f[0]]) for b, c in zip(f[1:], f[2:])), Vector())
            for i in f: nor[i] += x
        pierces = imported.already_pierces([(p, n.normalized()) for p, n in zip(pts, nor)], [max(w, key=w.get) if w else '' for w in weights], *mesh_)
    # 4. materials: the one with the largest area is the main one
    area = {i: 0 for i in range(len(mats))}
    for f in bm.faces: area[f.material_index] += f.calc_area()
    if brow: area = {i: x for i, x in area.items() if x > 0}      # the material of the discarded one
    order = sorted(area, key=lambda i: -area[i]); listing, used, imgs = [], set(), []; forbidden = set(P[part].get('fields', {})) | {'piece', 'color', 'motion'}
    for i in order:
        m = mats[i]; rot = re.sub(r'\.\d+$', '', m.name) if m else 'Color'; k = clean(rot) or 'color'
        while k in used or (k in forbidden and i != order[0]) or (socket and k in forbidden): k = (k[:17] + '-x') if not k.endswith('-x') else k + 'x'
        used.add(k); im, alfa = image_of(m) if m else (None, False)
        if im and no_uv: raise Error(f'the material {rot} has an image, but the mesh has no UV')
        d = dict(id=k, name=rot[:1].upper() + rot[1:], color=hexa(color_of(m)))
        if socket and (m is None or clean(rot).startswith('skin') or clean(rot).startswith('skin')): d['skin'] = True
        elif socket and not im and UNNAMED.fullmatch(clean(rot)): d['skin'] = True; warnings.append(f'the material "{rot}" does not say what it is: it follows the skin color')
        elif im: d['texture'] = f'tx-{clean(name)}-{k}'; imgs.append(texture(im, d['texture'], alfa))
        listing.append(d)
    for f in bm.faces: f.material_index = order.index(f.material_index)
    # 5. saves
    me = bpy.data.meshes.new('piece_imported'); bm.to_mesh(me); bm.free()
    for _ in listing: me.materials.append(None)
    me.attributes.new('gap', 'FLOAT', 'POINT').data.foreach_set('value', gap); me.attributes.new('loose', 'FLOAT', 'POINT').data.foreach_set('value', [float(x) for x in loose])
    if brow: me.attributes.new('front', 'FLOAT', 'POINT').data.foreach_set('value', front)
    for k in down: me.attributes.new('down_' + k, 'FLOAT', 'POINT').data.foreach_set('value', down[k])
    for k in recipes:
        if k not in found and 'key_' + k in me.attributes: me.attributes.remove(me.attributes['key_' + k])
    if 'sways' in me.attributes and brow: me.attributes.remove(me.attributes['sways'])
    ob = bpy.data.objects.new('piece', me)
    if ob.name != 'piece': bpy.data.objects.remove(ob); raise Error('there is already an object called "piece" in the scene: rename it')
    for b in sorted({b for w in W for b in w}): ob.vertex_groups.new(name=b)
    for i, w in enumerate(W):
        for b, x in w.items(): ob.vertex_groups[b].add([i], x, 'REPLACE')
    cab = head_points(); common = None
    for v in P[part]['variants'].values():
        if 'imported' not in v: common = set(v.get('covers', [])) if common is None else common & set(v.get('covers', []))
    if brow and covers: raise Error('eyebrows do not hide body parts')
    if covers is None: covers = sorted(common or [])
    cfg = dict(name=title or name.replace('_', ' ').capitalize(), body=sc['body'], attach=attach, covers=covers, hide=bool(hide and attach == 'body' and not socket), materials=listing, bones=bones,
        head=[[round(f_(v[i] for v in cab), 4) for i in range(3)] for f_ in (min, max)], **({'ring': ring} if ring else {}), **({'without_arms': True} if without_arms else {}), **({'fits': [body_kind(sc['body'])]} if only_on_this else {}), **({'pierces': pierces} if pierces else {}), **({'sways': {}} if any(loose) else {}), **({'eye': [round(x, 5) for x in eye]} if brow else {}))
    os.makedirs(dest, exist_ok=True); tmp = os.path.join(dest, f'.{name}.tmp.blend')
    for i in imgs: i.use_fake_user = True
    bpy.data.libraries.write(tmp, {ob, *imgs}, fake_user=True, compress=True); os.replace(tmp, src_file + '.blend')
    with open(src_file + '.json', 'w', encoding='utf-8') as f: f.write('{\n' + ',\n'.join(f' {json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}' for k, v in cfg.items()) + '\n}'); f.write('\n')
    bpy.data.objects.remove(ob); bpy.data.meshes.remove(me)
    for i in imgs: bpy.data.images.remove(i)
    print('STORED', part, name, 'points', len(gap), 'attach', attach, 'loose', sum(loose), *(['keys', sorted(found)] if brow else []), 'pierces', pierces, 'covers', covers, 'materials', [(m['id'], m.get('texture') or m['color']) for m in listing]); return warnings
def eyebrow_keys():
    with open(os.path.join(HERE, '..', 'expressions.json'), encoding='utf-8') as f: return json.load(f)['eyebrow']['keys']
def to_zero(o):
    """Turns off the shape keys. Returns how to put everything back."""
    ks = o.data.shape_keys
    if not ks: return lambda: None
    era = [(k, k.value, k.mute) for k in ks.key_blocks]; only = o.show_only_shape_key; ad = ks.animation_data; dr = [(d, d.mute) for d in ad.drivers] if ad else []; ac = ad.action if ad else None
    if ad: ad.action = None
    for d, _ in dr: d.mute = True
    o.show_only_shape_key = False
    for k in ks.key_blocks[1:]: k.value = 0; k.mute = False
    def back_to():
        for k, v, m in era: k.value = v; k.mute = m
        o.show_only_shape_key = only
        for d, m in dr: d.mute = m
        if ac: ad.action = ac
    return back_to
def read_keys(o, base, M, vs, cl, dg):
    """Stores, for each point, how much each shape key moves. The name may come with or without the side: brow_raise or brow_raise_L. Returns the ones found."""
    found, ks = set(), o.data.shape_keys
    for k in ks.key_blocks[1:] if ks else []:
        name = re.sub(r'_L$', '', k.name)
        if name not in cl or name in found: continue
        before, k.slider_max = k.slider_max, max(k.slider_max, 1); k.value = 1; dg.update(); me = bpy.data.meshes.new_from_object(o.evaluated_get(dg)); k.value = 0; k.slider_max = before
        if len(me.vertices) != len(base.vertices): raise Error(f'the key {k.name} changes the number of points: apply the modifiers first')
        if all((b.co - a.co).length < 1e-6 for a, b in zip(base.vertices, me.vertices)): bpy.data.meshes.remove(me); continue      # empty: as if it did not have one
        for a, b, v in zip(base.vertices, me.vertices, vs): v[cl[name]] = M.to_3x3() @ (b.co - a.co)
        bpy.data.meshes.remove(me); found.add(name)
    return found
def settle_mesh(bm, border, ring):
    """Pulls the piece's edge to the skin surface around the socket. The rest goes along, so the piece keeps the same height above the skin. Returns how far the point that moved the most went."""
    import numpy as np
    A = [Vector(p) for p in ring['points']]; c = Vector(ring['center']); n = sum(((a - c).cross(b - c) for a, b in zip(A, A[1:] + A[:1])), Vector()).normalized(); u = n.orthogonal().normalized(); v = n.cross(u)
    def place(p): d = (p - c) / ring['radius']; return d.dot(u), d.dot(v), d.dot(n)
    def curve(ps):      # smooth surface passing through the points
        q = np.array(ps); m = lambda x, y: np.stack([np.ones_like(x), x, y, x * x, x * y, y * y], -1); k = np.linalg.lstsq(m(q[:, 0], q[:, 1]), q[:, 2], rcond=None)[0]
        return lambda x, y: float(m(np.float64(x), np.float64(y)) @ k)
    skin_, hers = curve([place(p) for p in A]), curve([place(bm.verts[i].co) for i in border]); L = [place(x.co) for x in bm.verts]
    leftover = [(L[i][0], L[i][1], skin_(*L[i][:2]) - L[i][2] - (skin_(*L[i][:2]) - hers(*L[i][:2]))) for i in border]; larger = 0      # what the smooth curve does not catch
    on_border = set(border)
    for x, (a, b, h) in zip(bm.verts, L):
        m = skin_(a, b) - hers(a, b); weights = sorted(((a - s[0]) ** 2 + (b - s[1]) ** 2, s[2]) for s in leftover)[:4]; d = weights[0][0] ** .5
        if x.index in on_border: m = skin_(a, b) - h
        else: w = [1 / (y[0] + 1e-9) for y in weights]; m += sum(k * y[1] for k, y in zip(w, weights)) / sum(w) * max(0, 1 - d / .5) ** 2
        x.co += n * (m * ring['radius']); larger = max(larger, abs(m) * ring['radius'])
    return larger
def head_points():
    c = bpy.data.objects['Body'].data; k = next(i for i, m in enumerate(c.materials) if m.name == 'part_head'); return [c.vertices[i].co for i in {i for p in c.polygons if p.material_index == k for i in p.vertices}]
def command_line(a):
    if len(a) < 3: raise Error('missing: file part name')
    src_file, part, name, *rest = a; op, k = {}, 0
    while k < len(rest):
        n = rest[k]
        if n in ('--show-skin', '--replace', '--settle', '--no-arms', '--only-this-body'): op[n] = True; k += 1
        elif n in ('--title', '--attach', '--scale', '--covers', '--sways'): op[n] = rest[k + 1]; k += 2
        elif n in ('--spin', '--move'): op[n] = [float(x) for x in rest[k + 1:k + 4]]; k += 4
        else: raise Error(f'unknown option {n}')
    M = Matrix.Translation(op.get('--move', (0, 0, 0)))
    for e, g in zip('ZYX', reversed(op.get('--spin', (0, 0, 0)))): M = M @ Matrix.Rotation(math.radians(g), 4, e)
    M = M @ Matrix.Scale(float(op.get('--scale', 1)), 4)
    covers = None if '--covers' not in op else [] if op['--covers'] == 'nothing' else op['--covers'].split(',')
    sways = op.get('--sways')
    if sways is not None:
        if sways != 'no' and not (re.fullmatch(r'[01]?\.?\d+', sways) and 0 < float(sways) <= 1): raise Error('--sways: no, or a number from 0 to 1')
        sways = sways != 'no' and float(sways)
    return store(open_up(src_file), part, name, op.get('--title', ''), op.get('--attach'), covers, '--show-skin' not in op, '--replace' in op, M, sways, '--settle' in op, '--no-arms' in op, '--only-this-body' in op)
if __name__ == '__main__' and '--' in sys.argv:
    try:
        for x in command_line(sys.argv[sys.argv.index('--') + 1:]): print('WARNING', x)
    except (Error, IndexError, ValueError) as e: print('NOT IMPORTED:', e); sys.exit(1)
