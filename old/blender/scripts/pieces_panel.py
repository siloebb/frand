"""Side panel (N key, "Pieces" tab) to swap parts, colors and split the pieces."""
import bpy, bmesh, functools, json, os
from mathutils import Vector
DEFAULT_SKIN = (.90, .50, .32)
# ---------- parts: it all comes from blender/parts/*.json (see parts.py); build_parts.py leaves the summary ready in the scene ----------
@functools.lru_cache(maxsize=8)
def _json(t): return json.loads(t)
def info(): return _json(bpy.context.scene.get('parts', '{}'))
def order(): return [b for b, p in info().items() if not p['clothing']]
def clothing_list(): return [b for b, p in info().items() if p['clothing']]
def base(slot): return slot.split('_')[0]
def slots(b): return [b + '_L', b + '_R'] if info()[b]['sides'] else [b]
def all_slots(): return [s for b in info() for s in slots(b)]
def pieces(b=None): return [o for o in bpy.data.objects if 'slot' in o and 'clothing' not in o and (b is None or base(o['slot']) == b)]
def clothes(b=None): return [o for o in bpy.data.objects if 'clothing' in o and (b is None or o['clothing'] == b)]
def variants(b): return list(info()[b]['variants'])
def piece(slot): return next((o['variant'] for o in bpy.data.objects if o.get('slot') == slot and o.get('active')), 'none')
def worn(b): return piece(slots(b)[0])
def name_of(b, v): return info()[b]['variants'].get(v, {}).get('name') or v.replace('_', ' ')
def swap(b, variant, side=None, rebuild=True):
    """side: None = both, 'L' or 'R'."""
    for s in slots(b):
        if side and not s.endswith('_' + side): continue
        before = piece(s); per_piece(s, variant)
        old = {d['id']: d['default'] for d in fields(b, before)}      # what was at factory values stays so on the new piece
        for d in fields(b, variant):
            if equal(value(s, d['id']), factory_of(dict(d, default=old.get(d['id'], d['default'])))): put_value(s, d['id'], factory_of(d))
    if rebuild: paint(); build()
def per_piece(slot, variant):
    for o in bpy.data.objects:
        if o.get('slot') == slot: o['active'] = o['variant'] == variant
def wear(b, variant, rebuild=True): swap(b, variant, None, rebuild)
def hairstyles(): return _json(bpy.context.scene.get('hairstyles', '{}'))
def style_hair(name):
    for b, v in hairstyles()[name].items(): swap(b, v, None, False)
    paint(); build()
def undress():
    for o in clothes(): o['active'] = False
    paint(); build()
def mask():      # number with the worn clothes, to compare with the body's "covers" map
    return sum(1 << i for i, n in enumerate(bpy.context.scene.get('mask', '').split(',')) if n and bpy.data.objects[n].get('active'))
def covered(): return {c for o in clothes() if o.get('active') for c in o['covers'].split(',') if c}      # skin hidden under the clothes
# ---------- fields: colors and numbers each piece lets you change ----------
LOCK = [0]      # > 0: changing several things at once, paints only at the end
def fields(b, variant):
    vs = info()[b]['variants']
    return vs[variant]['fields'] if variant in vs else [d for d in vs[next(iter(vs))]['fields'] if d['id'] == 'color']      # without a piece, the color stays stored
def all_fields(b):
    r = {}
    for v in info()[b]['variants'].values():
        for d in v['fields']: r.setdefault(d['id'], d)
    return r
def rna(slot, k): return 'frand_p_' + (slot + '__' + k).replace('-', '_').replace('.', '_')
def value(slot, k):
    """Current value: color (linear), number, or None when the optional color is off."""
    sc, d = bpy.context.scene, all_fields(base(slot))[k]
    if d['kind'] == 'number': return round(getattr(sc, rna(slot, k)), 3)
    if d['kind'] == 'drawing': return getattr(sc, rna(slot, k))
    if d['kind'] == 'optional_color' and not getattr(sc, rna(slot, k) + '_on'): return None
    return tuple(getattr(sc, rna(slot, k)))
def put_value(slot, k, v):
    sc, d = bpy.context.scene, all_fields(base(slot))[k]; LOCK[0] += 1
    if d['kind'] == 'optional_color': setattr(sc, rna(slot, k) + '_on', v is not None)
    if d['kind'] == 'number': setattr(sc, rna(slot, k), float(v))
    elif d['kind'] == 'drawing': setattr(sc, rna(slot, k), v)
    else: setattr(sc, rna(slot, k), v if v is not None else from_hex(d['on']))
    LOCK[0] -= 1
def factory_of(d): return d['default'] if d['kind'] in ('number', 'drawing') or d['default'] is None else from_hex(d['default'])
def equal(a, b): return hexa(a) == hexa(b) if isinstance(a, tuple) and isinstance(b, tuple) else a == b
def color_of(slot, k, turns=4):
    """The color that shows: the field's or, when off, the one it follows. None = the chunk vanishes."""
    v = value(slot, k); d = next((x for x in fields(base(slot), piece(slot)) if x['id'] == k), all_fields(base(slot))[k]); follows = d.get('follows')
    if v is not None or not follows or not turns: return v
    if follows == 'skin': sc = bpy.context.scene; return tuple(bpy.data.materials['part_' + base(slot)]['part_color'] if sc.get('by_part') else sc.get('skin', DEFAULT_SKIN))
    b, _, k2 = follows.partition('.'); target = slot if not b else next((s for s in slots(b) if s[-2:] == slot[-2:]), slots(b)[0])
    return color_of(target, k2, turns - 1)
def off():      # materials of an optional chunk that does not show
    return {f'fabric_{s}+{m}' for s in all_slots() for d in fields(base(s), piece(s)) if d['kind'] == 'optional_color' and not d['palette'] and color_of(s, d['id']) is None for m in d['targets']}
def paint_mat(m, c):
    m.diffuse_color = (*c, 1)
    for n in (m.node_tree.nodes if m.node_tree else []):
        if n.type == 'BSDF_PRINCIPLED': n.inputs['Base Color'].default_value = (*c, 1)
        if n.name == 'ink': [i for i in n.inputs if i.type == 'RGBA'][1].default_value = (*c, 1)      # piece with image: the color tints
def paint():
    pals = _json(bpy.context.scene.get('palettes', '{}'))
    for s in all_slots():
        b = base(s); vals, flat = {}, {}
        for d in fields(b, piece(s)):
            if d['channel'] == 'motion': continue      # the sway belongs to the engine
            v = value(s, d['id']) if d['kind'] in ('number', 'drawing') else color_of(s, d['id']); vals[d['id']] = v
            if v is None or d['channel'] == 'paint': continue
            for m in d['targets']:
                if d['palette']: flat[m] = v
                else: paint_mat(bpy.data.materials['fabric_' + s + ('' if m == 'fabric' else '+' + m)], v)
        if pals.get(b, {}).get('paints', {}).get('fabric'): paint_fabric(s, pals[b]['paints']['fabric'], vals)
        if vals and 'palette_' + s in bpy.data.images: paint_palette(s, pals[b], vals, flat)
def point_by_point(im):
    import numpy as np
    a = np.empty(im.size[0] * im.size[1] * 4, 'f4'); im.pixels.foreach_get(a); return a.reshape(im.size[1], im.size[0], 4)
def layer(c, vals, w, h):
    """One paint layer: color (h, w, 3), how much it covers (h, w, 1) and the glow. The same math is in Bevy (parts.rs)."""
    import numpy as np
    sr = lambda v: np.array([srgb(q) for q in v], 'f4'); X, Y = np.meshgrid((np.arange(w) + .5) / w * 2 - 1, (np.arange(h) + .5) / h * 2 - 1); one = np.ones((h, w, 1), 'f4'); br = vals.get(c.get('glow'), 0)
    if 'gradient' in c:
        a, z = sr(vals[c['gradient'][0]]), sr(vals[c['gradient'][1]]); t = np.clip(((Y + 1) / 2 - .15) / .7, 0, 1); t = (t * t * (3 - 2 * t))[..., None]; return a + (z - a) * t, one, br
    color = sr(vals[c['color']])
    if 'drawing' not in c:
        x, y, rx, ry = c.get('ellipse') or c['outside']; d = (1 - np.sqrt(((X - x) / rx) ** 2 + ((Y - y) / ry) ** 2)) * min(rx * w, ry * h) / 2
        return color, np.clip((d if 'ellipse' in c else -d) + .5, 0, 1)[..., None], br
    name = vals[c['drawing']]
    if name == 'none': return color, one * 0, 0
    folder = all_drawings()[c['drawing']]; D = point_by_point(bpy.data.images[f'drawing_{folder}_{name}']); H, W = D.shape[:2]; x, y, rx, ry = c.get('at', (0, 0, 1, 1)); e = vals[c['scale']] if 'scale' in c else 1
    if 'repeat' in c: n = max(round(vals[c['repeat']]), 1); X, Y = (((q + 1) / 2 * n) % 1 * 2 - 1 for q in (X, Y))      # side by side
    u, v = (X - x) / (rx * e), (Y - y) / (ry * e); outside = (np.abs(u) > 1) | (np.abs(v) > 1); px, py = np.clip((u + 1) / 2 * W - .5, 0, W - 1), np.clip((v + 1) / 2 * H - .5, 0, H - 1)
    i, j = px.astype(int), py.astype(int); i2, j2 = np.minimum(i + 1, W - 1), np.minimum(j + 1, H - 1); fx, fy = (px - i)[..., None], (py - j)[..., None]
    q = (D[j, i] * (1 - fx) + D[j, i2] * fx) * (1 - fy) + (D[j2, i] * (1 - fx) + D[j2, i2] * fx) * fy
    return q[..., :3] * color, np.where(outside[..., None], 0, q[..., 3:]), br
def all_drawings(): return {d['id']: d['folder'] for b in info() for d in all_fields(b).values() if d['kind'] == 'drawing'}
def paint_fabric(s, cs, vals, L=512):
    """Pattern over the fabric's main color. Without one, the material goes back to the plain color."""
    import numpy as np
    m = bpy.data.materials.get('fabric_' + s); cs = [c for c in cs if all(vals.get(k) is not None for k in c_uses(c)) and vals[c['drawing']] != 'none']
    if not m or not m.node_tree: return
    t, b = m.node_tree, next(n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED'); no = t.nodes.get('pattern')
    if not cs:
        if no: t.nodes.remove(no)
        return
    color = np.ones((L, L, 3), 'f4') * np.array([srgb(q) for q in vals['color']], 'f4')
    for c in cs: k, a, _ = layer(c, vals, L, L); color += (k - color) * a
    im = bpy.data.images.get('pattern_' + s) or bpy.data.images.new('pattern_' + s, L, L); im.pixels.foreach_set(np.concatenate([color, np.ones((L, L, 1))], 2).astype('f4').ravel()); im.update(); im.pack()
    if not no: no = t.nodes.new('ShaderNodeTexImage'); no.name = 'pattern'; t.links.new(no.outputs['Color'], b.inputs['Base Color'])
    no.image = im
def paint_palette(s, pal, vals, flat):
    import numpy as np
    L = pal['side']; color, light = np.ones((L, L, 3), 'f4'), np.zeros((L, L, 1), 'f4')
    for m, v in flat.items(): x, y, w, h = pal['cells'][m]; color[y:y + h, x:x + w] = [srgb(q) for q in v]
    for m, cs in pal['paints'].items():
        if m not in pal['cells']: continue
        x, y, w, h = pal['cells'][m]
        for c in cs:
            if any(k not in vals or vals[k] is None for k in c_uses(c)): continue
            k, a, br = layer(c, vals, w, h); r = (slice(y, y + h), slice(x, x + w)); color[r] += (k - color[r]) * a; light[r] += (br - light[r]) * a
    li = np.where(color <= .04045, color / 12.92, ((color + .055) / 1.055) ** 2.4) * light; br = np.where(li <= .0031308, 12.92 * li, 1.055 * np.maximum(li, 1e-9) ** (1 / 2.4) - .055)
    for n, a in (('palette_', color), ('glow_', br)): im = bpy.data.images[n + s]; im.pixels.foreach_set(np.concatenate([a, np.ones((L, L, 1))], 2).astype('f4').ravel()); im.update(); im.pack()
    for n in bpy.data.materials['palette_' + s].node_tree.nodes:
        if n.type == 'BSDF_PRINCIPLED': n.inputs['Emission Strength'].default_value = 1 if light.max() > 0 else 0
def c_uses(c): return [x for k in ('gradient', 'drawing', 'color', 'scale', 'repeat', 'glow') if k in c for x in (c[k] if isinstance(c[k], list) else [c[k]])]
def factory():
    for b, p in info().items():
        for s in slots(b):
            per_piece(s, p['default'])
            for k, d in all_fields(b).items(): put_value(s, k, factory_of(d))
            for d in fields(b, p['default']): put_value(s, d['id'], factory_of(d))
    paint(); build()
# in the sheet, what a side (or the whole part) has: {"piece": ..., "iris": {"top": ...}}. Only what is not at factory values
def write_part(s):
    j = dict(piece=piece(s))
    for d in fields(base(s), piece(s)):
        v, p = value(s, d['id']), factory_of(d)
        if equal(v, p): continue
        *gs, k = d['id'].split('.'); x = j
        for g in gs: x = x.setdefault(g, {})
        x[k] = hexa(v) if isinstance(v, tuple) else v
    return j
def write_parts():
    r = {}
    for b, p in info().items():
        if p['optional'] and piece(b) == 'none': continue
        js = [write_part(s) for s in slots(b)]
        if all(x == js[0] for x in js): r[b] = js[0]
        else: r.update(zip(slots(b), js))
    return r
def joint(a, b): return {**a, **{k: joint(a[k], v) if isinstance(v, dict) and isinstance(a.get(k), dict) else v for k, v in b.items()}}
def ids(j, before=''): return [x for k, v in j.items() for x in (ids(v, before + k + '.') if isinstance(v, dict) else [before + k])]
def read_parts(j, warnings):
    obj = lambda x: x if isinstance(x, dict) else {}
    warnings += [f"parte '{k}' does not exist" for k in j if k not in info() and k not in all_slots()]
    for b, p in info().items():
        for s in slots(b):
            x = joint(obj(j.get(b)), obj(j.get(s))) if s != b else obj(j.get(b)); v = x.pop('piece', p['default']) if 'piece' in x and (x := dict(x)) else p['default']
            if v not in p['variants'] and not (v == 'none' and p['clothing']): warnings.append(f"{s} '{v}' does not exist"); v = p['default']
            per_piece(s, v); cs = {d['id']: d for d in fields(b, v)}
            for k, d in all_fields(b).items(): put_value(s, k, factory_of(d))
            warnings += [f"'{s}.{k}' does not apply to {v}" for k in ids(x) if k not in cs]
            for k, d in cs.items():
                y, has = x, True
                for q in k.split('.'):
                    if not isinstance(y, dict) or q not in y: has = False; break
                    y = y[q]
                val = factory_of(d)
                if has and y is None and d['kind'] == 'optional_color': val = None
                elif has and d['kind'] == 'number':
                    if isinstance(y, bool) or not isinstance(y, (int, float)): warnings.append(f'{s}.{k} has an error')
                    else:
                        if not d['min'] <= y <= d['max']: warnings.append(f'{s}.{k} out of limits')
                        val = min(max(y, d['min']), d['max'])
                elif has and d['kind'] == 'drawing':
                    if y in d['options']: val = y
                    else: warnings.append(f'{s}.{k} has an error')
                elif has:
                    try: val = from_hex(y)
                    except ValueError: warnings.append(f'{s}.{k} has an error')
                put_value(s, k, val)
def build():
    """Merges the body and the active pieces into a single mesh ("Character"), welding the borders.
    Without it Blender recomputes each piece's light on its own and the seam shows when bending."""
    body = bpy.data.objects['Body']; some = covered(); parts = [body] + [o for o in pieces() if o.get('active') and base(o['slot']) not in some]; outside = off()
    index, nor, mats, keys = {}, [], [], {}
    bm = bmesh.new(); dl = bm.verts.layers.deform.verify(); uvl = bm.loops.layers.uv.new('UVMap'); vs = []
    for o in parts:
        me = o.data; n = [Vector() for _ in me.vertices]; mapping = []
        cob, msc = me.uv_layers.get('covers'), mask()
        stays = [p for p in me.polygons if me.materials[p.material_index].name.replace('part_', '') not in some and me.materials[p.material_index].name not in outside and not (cob and int(cob.data[p.loop_start].uv[0]) & msc)]; uses = {i for p in stays for i in p.vertices}
        for l, c in zip(me.loops, me.corner_normals): n[l.vertex_index] += c.vector
        for v in me.vertices:
            if v.index not in uses: mapping.append(None); continue
            k = tuple(v.co)                      # the piece's border has exactly the same position as the body's border
            if k not in index:
                index[k] = len(vs); bv = bm.verts.new(v.co); vs.append(bv); nor.append(n[v.index].normalized())
                for g in v.groups: bv[dl][g.group] = g.weight
            mapping.append(index[k])
        if me.shape_keys:
            for kb in me.shape_keys.key_blocks[1:]:
                basis = me.shape_keys.key_blocks[0].data
                keys.setdefault(kb.name, {}).update({mapping[i]: d.co.copy() for i, d in enumerate(kb.data) if mapping[i] is not None and (d.co - basis[i].co).length > 1e-7})
        uv = me.uv_layers.active.data
        for p in stays:
            m = me.materials[p.material_index]
            if m not in mats: mats.append(m)
            f = bm.faces.new([vs[mapping[i]] for i in p.vertices]); f.smooth = True; f.material_index = mats.index(m)
            for lp, li in zip(f.loops, p.loop_indices): lp[uvl].uv = uv[li].uv
    new_one = bpy.data.meshes.new('Character'); bm.to_mesh(new_one); bm.free()
    for m in mats: new_one.materials.append(m)
    new_one.normals_split_custom_set_from_vertices(nor)
    ob = bpy.data.objects.get('Character')
    if ob is None:
        ob = bpy.data.objects.new('Character', new_one); bpy.context.scene.collection.objects.link(ob)
        ob.parent = body.parent; ob.matrix_parent_inverse = body.matrix_parent_inverse
        ob.modifiers.new('Armature', 'ARMATURE').object = body.parent
    else:
        old = ob.data; ob.data = new_one; bpy.data.meshes.remove(old)
    # group names live on the mesh: new mesh = recreate them, or it comes off the bones
    for g in body.vertex_groups:
        if g.name not in ob.vertex_groups: ob.vertex_groups.new(name=g.name)
    # the pieces' shape keys (blink, mouth) move to the merged mesh
    if keys:
        ob.shape_key_add(name='Basis', from_mix=False)
        for name, ds in keys.items():
            kb = ob.shape_key_add(name=name, from_mix=False)
            for i, co in ds.items(): kb.data[i].co = co
    for o in [ob] + pieces() + clothes(): link_up(o)
    show()
def expressions(): return json.loads(bpy.context.scene.get('expressions', '{"controls": [], "speech": [], "presets": {}}'))
def controls(): return expressions()['controls']
def from_expression(k): return not k.startswith('blink') and k not in expressions()['speech']      # the others belong to the blink and talk animation
def blend(name, ks, speech):
    """How a shape key follows the controls: {variable: control} and the math. The same math is in Bevy (expression.rs)."""
    g, L = name.split('_')[0], name[-2:]
    if g == 'eye':        # eyelids: together they never pass 1, and they vanish while the eye blinks
        siblings = [k for k in ks if k.startswith('eye_') and k.endswith(L)]; v = {f'v{i}': k for i, k in enumerate(siblings)}; total = '+'.join(v); v |= {'p': 'blink' + L, 'f': 'eye_happy' + L}
        return v, f"v{siblings.index(name)}/max(1,{total})*(1-p*(1-f))"
    if g == 'mouth' and name not in speech:        # expression mouth: loses strength while talking
        siblings = [k for k in ks if k.startswith('mouth_') and k not in speech]; v = {f'v{i}': k for i, k in enumerate(siblings)}; f = {f'f{i}': k for i, k in enumerate(speech)}
        return {**v, **f}, f"v{siblings.index(name)}/max(1,{'+'.join(v)})*(1-.6*min(1,{'+'.join(f)}))"
    if g == 'blink' and 'eye_happy' + L in ks: return {'p': name, 'f': 'eye_happy' + L}, 'p*(1-f)'      # a happy eye is already closed: it does not blink
    return {'v': name}, 'v'
def link_up(o):
    """Each shape key follows the control of the same name on the "Face" object (simple driver, no Python)."""
    sk, r = o.data.shape_keys, bpy.data.objects.get('Face')
    if not sk or not r or (sk.animation_data and sk.animation_data.drivers): return
    ks, speech = controls(), expressions()['speech']
    for kb in sk.key_blocks[1:]:
        if kb.name not in r: continue
        d = kb.driver_add('value').driver; vs, tally = blend(kb.name, ks, speech)
        for n, k in vs.items():
            v = d.variables.new(); v.name = n; v.type = 'SINGLE_PROP'; v.targets[0].id = r; v.targets[0].data_path = f'["{k}"]'
        if tally == 'v': d.type = 'AVERAGE'
        else: d.type = 'SCRIPTED'; d.expression = tally; assert d.is_simple_expression, tally
def current_face():      # expression only: blinking and talking are temporary
    r = bpy.data.objects['Face']; return {k: round(r[k], 3) for k in controls() if from_expression(k) and r[k] > .0005}
def express(v):
    r = bpy.data.objects['Face']
    for k in controls():
        if from_expression(k): r[k] = float(v.get(k, 0))
    r.update_tag(); bpy.context.view_layer.update()
MODES = {'everything': ('body', 'blink', 'mouth'), 'body': ('body',), 'blink': ('blink',), 'mouth': ('mouth',), 'face': ('blink', 'mouth'), 'idle': ()}
def curves(action):
    return [f for cam in action.layers for st in cam.strips for cb in st.channelbags for f in cb.fcurves]
def link_action(o, name):
    ad = o.animation_data_create()
    if ad.action is None or ad.action.name != name: ad.action = bpy.data.actions[name]
    if ad.action_slot is None and len(ad.action_suitable_slots): ad.action_slot = ad.action_suitable_slots[0]
def active(): return MODES.get(bpy.context.scene.get('anim', 'everything'), ())
def animate(mode):
    """Chooses what moves. What is left out goes back to the idle position."""
    before = active(); sc = bpy.context.scene; sc['anim'] = mode; now = active()
    esq, r = bpy.data.objects['Skeleton'], bpy.data.objects['Face']
    bpy.data.actions['joints_test'].use_fake_user = True
    if 'body' in now: link_action(esq, 'joints_test')
    elif esq.animation_data and esq.animation_data.action:
        esq.animation_data.action = None
        for pb in esq.pose.bones: pb.matrix_basis.identity()
    link_action(r, 'face_test')
    for f in curves(r.animation_data.action):
        group = 'blink' if 'blink' in f.data_path else 'mouth'
        f.mute = group not in now
    for k in controls():
        if from_expression(k): continue
        g = k.split('_')[0]
        if g in before and g not in now: r[k] = 0.0
    r.animation_data.action.update_tag(); r.update_tag(); sc.frame_set(sc.frame_current)
def animate_face(sim):      # used by the photo and test scripts
    c = 'body' in active(); animate(('everything' if c else 'face') if sim else ('body' if c else 'idle'))
def by(**v):
    r = bpy.data.objects['Face']
    for k in controls(): r[k] = float(v.get(k, 0))
    r.update_tag(); bpy.context.view_layer.update()
BODY_GROUPS = (('General', ('height', 'head', 'neck')), ('Torso', ('shoulder', 'torso', 'belly', 'hips')),
                ('Breasts', ('breast', 'breast_motion')), ('Arms', ('arm_length', 'arm_thick', 'hand')), ('Legs', ('leg_length', 'leg_thick', 'foot')))
BODY_NAMES = {'arm_length': 'length', 'arm_thick': 'thickness', 'leg_length': 'length', 'leg_thick': 'thickness', 'torso': 'torso length', 'breast': 'size', 'breast_motion': 'movement'}
def body_controls(ks=None):      # only those this body has
    m = bpy.data.objects['Measures']; return [k for k in (ks or [k for _, g in BODY_GROUPS for k in g]) if k in m]
def measure(**v):
    """set_measures(head=1.2, leg_length=.8): what is not mentioned goes back to 1."""
    m = bpy.data.objects['Measures']
    for k in body_controls(): m[k] = float(v.get(k, 1))
    m.update_tag(); bpy.context.view_layer.update()
def show():
    sep = bool(bpy.context.scene.get('separated'))
    for o in pieces(): o.hide_viewport = o.hide_render = not (sep and o.get('active'))
    for o in clothes(): o.hide_viewport = o.hide_render = sep or not o.get('active')
    for n, view in (('Body', sep), ('Character', not sep)):
        o = bpy.data.objects[n]; o.hide_viewport = o.hide_render = not view
def colorize(by_part):
    bpy.context.scene['by_part'] = bool(by_part)
    SKIN = bpy.context.scene.get('skin', DEFAULT_SKIN)
    for m in bpy.data.materials:
        if 'part_color' in m: paint_mat(m, m['part_color'] if by_part else SKIN)
    paint()
DIR = {'nose': (0, -.16, 0), 'eye': (.05, -.12, .05), 'mouth': (0, -.16, -.05), 'ear': (.12, 0, 0), 'hand': (.10, 0, -.08), 'foot': (.05, 0, -.14)}
def split_up(sim):
    bpy.context.scene['separated'] = sim; show()
    for o in pieces():
        b, _, side = o['slot'].partition('_'); d = Vector(DIR[b]); d.x *= -1 if side == 'R' else 1
        o.location = d if sim else (0, 0, 0)
# ---------- sheet: the character in a file (Bevy reads and writes the same format, see sheet.rs) ----------
def current_body(): return bpy.context.scene.get('body', 'male')
def folder(): return os.environ.get('CHARACTERS') or os.path.normpath(os.path.join(os.path.dirname(bpy.data.filepath), '..', 'characters'))
def clean_name(n): return ''.join(c for c in n.strip() if c.isalnum() or c in ' -_')[:40].strip()
def sheets():
    try: return sorted(f[:-6] for f in os.listdir(folder()) if f.endswith('.frand') and not f.startswith('.'))
    except OSError: return []
def srgb(x): return 12.92 * x if x <= .0031308 else 1.055 * x ** (1 / 2.4) - .055
def linear(x): return x / 12.92 if x <= .04045 else ((x + .055) / 1.055) ** 2.4
def hexa(color): return '#' + ''.join('%02X' % round(min(max(srgb(c), 0), 1) * 255) for c in color)
def from_hex(h):
    h = str(h).lstrip('#')
    if len(h) != 6: raise ValueError(h)
    return tuple(linear(int(h[i:i + 2], 16) / 255) for i in (0, 2, 4))
def limits(k):
    d = bpy.data.objects['Measures'].id_properties_ui(k).as_dict(); return d['min'], d['max']
def write_sheet():
    m, of_body = bpy.data.objects['Measures'], body_controls()
    color = bpy.context.scene.get('skin', DEFAULT_SKIN)
    j = dict(version=2, body=current_body(), skin=hexa(color), parts=write_parts(), face=current_face(), measures={k: round(m[k], 3) for k in of_body if abs(m[k] - 1) > .0005})
    return json.dumps(j, indent=2, sort_keys=True, ensure_ascii=False) + '\n'
def read_sheet(txt):
    """Applies the sheet. What is missing stays at default; what does not exist is ignored and comes back in the warning list."""
    try: j = json.loads(txt)
    except ValueError as e: raise ValueError(f'file with an error: {e}')
    if not isinstance(j, dict) or j.get('version') != 2: raise ValueError('unknown version')
    c_ = j.get('body', 'male')
    if c_ != current_body(): raise ValueError(f"this sheet uses the body '{c_}''; this scene is of the body ''{current_body()}'")
    warnings, med = [], j.get('measures', {})
    read_parts(j.get('parts', {}), warnings)
    measures_, of_body = {}, body_controls()
    for k, x in med.items():
        if k not in of_body or isinstance(x, bool) or not isinstance(x, (int, float)): warnings.append(f"medida '{k}is not valid"); continue
        a, z = limits(k)
        if not a - 1e-6 <= x <= z + 1e-6: warnings.append(f'{k} out of limits')
        measures_[k] = min(max(x, a), z)
    color = DEFAULT_SKIN
    if 'skin' in j:
        try: color = from_hex(j['skin'])
        except ValueError: warnings.append('skin color has an error')
    look = {}
    for k, x in j.get('face', {}).items():
        if k not in controls() or not from_expression(k) or isinstance(x, bool) or not isinstance(x, (int, float)): warnings.append(f"rosto '{k}is not valid"); continue
        if not 0 <= x <= 1: warnings.append(f'{k} out of limits')
        look[k] = min(max(x, 0), 1)
    express(look); sc = bpy.context.scene; pp_ = sc.get('by_part', False)
    if hasattr(sc, 'frand_skin'): sc.frand_skin = color       # the panel's color square follows
    sc['skin'] = color; build(); measure(**measures_); colorize(pp_); return warnings
def save_sheet(name):
    n = clean_name(name)
    if not n: raise ValueError('type a name')
    import frand_file
    frand_file.write(os.path.join(folder(), n + '.frand'), frand_file.character(write_sheet(), {(base(s), piece(s)) for s in all_slots()})); return n      # no photo: the app takes it when saving
def load_sheet(name):
    import frand_file
    d = frand_file.read(os.path.join(folder(), name + '.frand')).get('sheet.json')
    if d is None: raise ValueError('it is not a character')
    return read_sheet(d.decode('utf-8'))
def skin_changed(sc, c):
    sc['skin'] = tuple(sc.frand_skin); colorize(False)
class FRAND_OT_save(bpy.types.Operator):
    bl_idname = 'frand.save'; bl_label = 'Save sheet'
    def execute(self, c):
        try: self.report({'INFO'}, 'Salvo: ' + save_sheet(c.scene.frand_name))
        except (ValueError, OSError) as e: self.report({'ERROR'}, f'Not saved: {e}'); return {'CANCELLED'}
        return {'FINISHED'}
class FRAND_OT_load(bpy.types.Operator):
    bl_idname = 'frand.load'; bl_label = 'Load sheet'; bl_options = {'REGISTER', 'UNDO'}
    name: bpy.props.StringProperty()
    def execute(self, c):
        try: loose_res = load_sheet(self.name)
        except (ValueError, OSError) as e: self.report({'ERROR'}, f'Not loaded: {e}'); return {'CANCELLED'}
        c.scene.frand_name = self.name
        if loose_res: self.report({'WARNING'}, '; '.join(loose_res))
        return {'FINISHED'}
class FRAND_OT_swap(bpy.types.Operator):
    bl_idname = 'frand.swap'; bl_label = 'Swap piece'; bl_options = {'REGISTER', 'UNDO'}
    base: bpy.props.StringProperty(); variant: bpy.props.StringProperty()
    def execute(self, c): swap(self.base, self.variant, screen_side(self.base)); return {'FINISHED'}
class FRAND_OT_style_hair(bpy.types.Operator):
    bl_idname = 'frand.style_hair'; bl_label = 'Ready hairstyle'; bl_options = {'REGISTER', 'UNDO'}
    name: bpy.props.StringProperty()
    def execute(self, c): style_hair(self.name); return {'FINISHED'}
class FRAND_OT_express(bpy.types.Operator):
    bl_idname = 'frand.express'; bl_label = 'Ready expression'; bl_options = {'REGISTER', 'UNDO'}
    name: bpy.props.StringProperty()
    def execute(self, c): express(expressions()['presets'][self.name]); return {'FINISHED'}
class FRAND_OT_color(bpy.types.Operator):
    bl_idname = 'frand.color'; bl_label = 'Colors'; bl_options = {'REGISTER', 'UNDO'}
    parts: bpy.props.BoolProperty()
    def execute(self, c): colorize(self.parts); return {'FINISHED'}
class FRAND_OT_split(bpy.types.Operator):
    bl_idname = 'frand.split'; bl_label = 'Split'; bl_options = {'REGISTER', 'UNDO'}
    sim: bpy.props.BoolProperty()
    def execute(self, c): split_up(self.sim); return {'FINISHED'}
class FRAND_OT_animate(bpy.types.Operator):
    bl_idname = 'frand.animate'; bl_label = 'Play animation'; bl_options = {'REGISTER', 'UNDO'}
    mode: bpy.props.StringProperty()
    def execute(self, c):
        playing = bool(c.screen and c.screen.is_animation_playing)
        if self.mode == 'idle':
            if playing: bpy.ops.screen.animation_cancel(restore_frame=False)
            c.scene.frame_set(1); animate('idle')
        else:
            animate(self.mode)
            if c.screen and not playing: bpy.ops.screen.animation_play()
        return {'FINISHED'}
class FRAND_OT_measure(bpy.types.Operator):
    bl_idname = 'frand.measure'; bl_label = 'Normal body'; bl_options = {'REGISTER', 'UNDO'}
    def execute(self, c): measure(); return {'FINISHED'}
class FRAND_OT_props(bpy.types.Operator):
    bl_idname = 'frand.props'; bl_label = 'Factory'; bl_options = {'REGISTER', 'UNDO'}
    base: bpy.props.StringProperty()
    def execute(self, c):
        for s in moves(self.base):
            for d in fields(self.base, piece(s)): put_value(s, d['id'], factory_of(d))
        paint(); build(); return {'FINISHED'}
# ---------- import piece (see import_piece.py) ----------
def importer():
    import sys; d = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, d) if d not in sys.path else None
    import import_piece; return import_piece
class FRAND_OT_open_model(bpy.types.Operator):
    bl_idname = 'frand.open_model'; bl_label = 'Bring file'; bl_description = 'Brings a .glb, .fbx, .obj or .blend into the scene'; bl_options = {'REGISTER', 'UNDO'}
    filepath: bpy.props.StringProperty(subtype='FILE_PATH'); filter_glob: bpy.props.StringProperty(default='*.glb;*.gltf;*.fbx;*.obj;*.blend', options={'HIDDEN'})
    def invoke(self, c, e): c.window_manager.fileselect_add(self); return {'RUNNING_MODAL'}
    def execute(self, c):
        imp = importer()
        try: new_ones = imp.open_up(self.filepath)
        except (imp.Error, RuntimeError) as e: self.report({'ERROR'}, str(e)); return {'CANCELLED'}
        for o in c.selected_objects: o.select_set(False)
        for o in new_ones: o.select_set(True)
        c.view_layer.objects.active = next(o for o in new_ones if o.type == 'MESH'); self.report({'INFO'}, 'Put the piece in place and click Store'); return {'FINISHED'}
class FRAND_OT_store_piece(bpy.types.Operator):
    bl_idname = 'frand.store_piece'; bl_label = 'Store as piece'; bl_description = 'Stores the selected meshes as a character piece'
    def execute(self, c):
        imp, sc = importer(), c.scene; mine = {'Body', 'Character', 'Face', 'Measures', 'Skeleton'}
        objs = [o for o in c.selected_objects if o.type == 'MESH' and o.name not in mine and 'slot' not in o]
        if not objs: self.report({'ERROR'}, "Select the piece's meshes"); return {'CANCELLED'}
        if c.mode != 'OBJECT': bpy.ops.object.mode_set(mode='OBJECT')
        try: loose_res = imp.store(objs, sc.frand_imp_part, piece_name(sc.frand_imp_name), sc.frand_imp_name, sc.frand_imp_bone.strip() or None, None, sc.frand_imp_hide, sc.frand_imp_replace, sways={'ALONE': None, 'NOT': False, 'BOTTOM': sc.frand_imp_loose}[sc.frand_imp_sway])
        except imp.Error as e: self.report({'ERROR'}, str(e)); return {'CANCELLED'}
        for a in loose_res: self.report({'WARNING'}, a)
        self.report({'INFO'}, 'Stored. Now run blender/update.sh'); return {'FINISHED'}
class FRAND_OT_export_frand(bpy.types.Operator):
    bl_idname = 'frand.export_frand'; bl_label = 'Export .frand'; bl_description = 'Saves the selected meshes into a .frand file, ready to import in the app without Blender. Takes about 10 seconds'
    filepath: bpy.props.StringProperty(subtype='FILE_PATH'); filter_glob: bpy.props.StringProperty(default='*.frand', options={'HIDDEN'})
    def invoke(self, c, e): self.filepath = (piece_name(c.scene.frand_imp_name) or 'piece') + '.frand'; c.window_manager.fileselect_add(self); return {'RUNNING_MODAL'}
    def execute(self, c):
        import tempfile, shutil
        importer(); import frand; sc = c.scene; mine = {'Body', 'Character', 'Face', 'Measures', 'Skeleton'}
        objs = [o for o in c.selected_objects if o.type == 'MESH' and o.name not in mine and 'slot' not in o]
        if not objs: self.report({'ERROR'}, "Select the piece's meshes"); return {'CANCELLED'}
        if c.mode != 'OBJECT': bpy.ops.object.mode_set(mode='OBJECT')
        sheet = dict(name=sc.frand_imp_name.strip(), slot=sc.frand_imp_part, made_for=next(k for k, j in frand.kinds().items() if j.get('model') == current_body()), show_skin=not sc.frand_imp_hide)
        if sc.frand_imp_bone.strip(): sheet['attach'] = sc.frand_imp_bone.strip()
        if sc.frand_imp_sway != 'ALONE': sheet['sways'] = False if sc.frand_imp_sway == 'NOT' else {'lower_part': round(sc.frand_imp_loose, 3)}
        out = bpy.path.ensure_ext(bpy.path.abspath(self.filepath), '.frand'); tmp = tempfile.mkdtemp(); sel, at = list(c.selected_objects), c.view_layer.objects.active
        try: orig = os.path.join(tmp, 'original.glb'); model = os.path.join(tmp, 'model.blend'); bpy.data.libraries.write(model, set(objs), path_remap='ABSOLUTE', fake_user=True); frand.store_original(objs, orig); warnings, _ = frand.pack_up(model, orig, sheet, out)
        except frand.Error as e: self.report({'ERROR'}, str(e)); return {'CANCELLED'}
        finally:
            shutil.rmtree(tmp, ignore_errors=True)
            for o in bpy.data.objects: o.select_set(o in sel)
            c.view_layer.objects.active = at
        for a in warnings: self.report({'WARNING'}, a)
        self.report({'INFO'}, f'Ready: {out}'); return {'FINISHED'}
def piece_name(t): return importer().clean(t).replace('-', '_')
# ---------- the panel builds itself from what each part and piece has ----------
def rna_side(b): return 'frand_side_' + b.replace('-', '_')
def screen_side(b):      # None = both sides together
    x = getattr(bpy.context.scene, rna_side(b), 'BOTH') if info()[b]['sides'] else 'BOTH'; return None if x == 'BOTH' else x
def moves(b): return [s for s in slots(b) if not screen_side(b) or s.endswith('_' + screen_side(b))]
def draw_part(l, sc, b):
    p = info()[b]; bx = l.box(); rw = bx.row(); rw.label(text=p['name'])
    if p['sides']: bx.row(align=True).prop(sc, rna_side(b), expand=True)
    s = moves(b)[0]; at = piece(s); g = bx.grid_flow(columns=2, align=True, even_columns=True)
    for v in (['none'] if p['clothing'] else []) + variants(b): op = g.operator('frand.swap', text=name_of(b, v), depress=at == v); op.base = b; op.variant = v
    cs = fields(b, at)
    if not cs or at not in p['variants']: return
    col = bx.column(align=True); group = []
    for d in cs:
        if d['group'] != group: group = d['group']; col.label(text=' > '.join(group))
        rw = col.row(align=True); k = d['id']
        if d['kind'] == 'optional_color': rw.prop(sc, rna(s, k) + '_on', text=d['name']); q = rw.row(); q.enabled = getattr(sc, rna(s, k) + '_on'); q.prop(sc, rna(s, k), text='')
        else: rw.prop(sc, rna(s, k), text=d['name'] + (' (in game only)' if d['channel'] == 'motion' else ''), slider=d['kind'] == 'number')
    bx.operator('frand.props', icon='LOOP_BACK').base = b
class FRAND_PT_pieces(bpy.types.Panel):
    bl_label = 'Pieces'; bl_space_type = 'VIEW_3D'; bl_region_type = 'UI'; bl_category = 'Pieces'
    def draw(self, c):
        l = self.layout
        bx = l.box(); bx.label(text='Character sheet'); r = bx.row(align=True); n = clean_name(c.scene.frand_name); fs = sheets()
        r.prop(c.scene, 'frand_name', text=''); r.operator('frand.save', text='Save over' if n in fs else 'Save', icon='FILE_TICK')
        g = bx.grid_flow(columns=2, align=True, even_columns=True)
        for f in fs: g.operator('frand.load', text=f, icon='USER').name = f
        l.prop(c.scene, 'frand_skin', text='Skin color')
        r = l.row(align=True)
        o = r.operator('frand.color', text='Color by part'); o.parts = True
        o = r.operator('frand.color', text='Skin'); o.parts = False
        r = l.row(align=True)
        o = r.operator('frand.split', text='SplitUp'); o.sim = True
        o = r.operator('frand.split', text='Fit'); o.sim = False
        bx = l.box(); bx.label(text='Play animation'); current = c.scene.get('anim', 'everything')
        g = bx.grid_flow(columns=2, align=True, even_columns=True)
        for m, tx in (('blink', 'Blink only'), ('mouth', 'Talk only'), ('face', 'Blink and talk'), ('body', 'Body only'), ('everything', 'Everything')):
            g.operator('frand.animate', text=tx, icon='PLAY', depress=current == m).mode = m
        bx.operator('frand.animate', text='Stop', icon='PAUSE', depress=current == 'idle').mode = 'idle'
        r = bpy.data.objects.get('Face')
        if r:
            bx = l.box(); bx.label(text='Expression'); ex = expressions(); at = current_face()
            g = bx.grid_flow(columns=3, align=True, even_columns=True)
            for n, p in ex['presets'].items(): g.operator('frand.express', text=n, depress=p == at).name = n
            bx = l.box(); bx.label(text='Move the face (blink and speech: only if not playing)')
            for g_ in ('blink', 'mouth', 'gaze', 'eye', 'brow'):
                col = bx.column(align=True)
                for k in ex['controls']:
                    if k.startswith(g_): rw = col.row(); rw.enabled = from_expression(k) or g_ not in active(); rw.prop(r, f'["{k}"]', text=k.replace('_', ' '), slider=True)
        m = bpy.data.objects.get('Measures')
        if m:
            bx = l.box(); bx.label(text='Body')
            for name, ks in ((n, body_controls(ks)) for n, ks in BODY_GROUPS if body_controls(ks)):
                col = bx.column(align=True); col.label(text=name)
                for k in ks: col.prop(m, f'["{k}"]', text=BODY_NAMES.get(k, k), slider=True)
            bx.operator('frand.measure', icon='LOOP_BACK')
        bx = l.box(); bx.label(text='Import piece', icon='IMPORT'); sc = c.scene
        bx.operator('frand.open_model', icon='FILE_FOLDER'); col = bx.column(align=True)
        for k in ('part', 'name', 'bone', 'hide', 'swap', 'sways') + (('loose',) if sc.frand_imp_sway == 'BOTTOM' else ()): col.prop(sc, 'frand_imp_' + k)
        bx.operator('frand.export_frand', icon='EXPORT'); bx.operator('frand.store_piece', icon='FILE_TICK')
        for tx in ('Store as piece: then run blender/update.sh', 'This scene is rebuilt: keep the original', 'model in another file'): bx.label(text=tx)
        for tab in dict.fromkeys(p['tab'] for p in info().values()):
            l.label(text=tab)
            if any(b in pr for b in info() if info()[b]['tab'] == tab for pr in hairstyles().values()):
                bx = l.box(); bx.label(text='Ready hairstyles', icon='STRANDS'); g = bx.grid_flow(columns=3, align=True, even_columns=True)
                for n, pr in hairstyles().items(): g.operator('frand.style_hair', text=n, depress=all(worn(b) == v for b, v in pr.items())).name = n
            for b, p in info().items():
                if p['tab'] == tab: draw_part(l, c.scene, b)
CLASSES = (FRAND_OT_open_model, FRAND_OT_store_piece, FRAND_OT_export_frand, FRAND_OT_props, FRAND_OT_express, FRAND_OT_style_hair, FRAND_OT_save, FRAND_OT_load, FRAND_OT_swap, FRAND_OT_color, FRAND_OT_split, FRAND_OT_animate, FRAND_OT_measure, FRAND_PT_pieces)
def on_change(slot, k):      # Blender only accepts a 2-argument function that returns nothing
    def f(sc, c):
        if LOCK[0]: return
        b = base(slot); v = value(slot, k)
        for s in moves(b):
            if s != slot and slot in moves(b): put_value(s, k, v)
        d = all_fields(b)[k]; paint()
        if d['kind'] == 'optional_color' and not d.get('follows'): build()      # the chunk appears or vanishes
    return f
def register():
    S, P = bpy.types.Scene, bpy.props
    for b, p in info().items():
        if p['sides']: setattr(S, rna_side(b), P.EnumProperty(name='Side', items=[('BOTH', 'Both', ''), ('L', 'Left', 'Left side of the character'), ('R', 'Right', 'Right side of the character')]))
        for s in slots(b):
            for k, d in all_fields(b).items():
                if d['kind'] == 'number': setattr(S, rna(s, k), P.FloatProperty(name=d['name'], min=d['min'], max=d['max'], default=d['default'], update=on_change(s, k)))
                elif d['kind'] == 'drawing': setattr(S, rna(s, k), P.EnumProperty(name=d['name'], items=[(x, x.replace('_', ' '), '') for x in d['options']], default=d['default'], update=on_change(s, k)))
                else: setattr(S, rna(s, k), P.FloatVectorProperty(name=d['name'], subtype='COLOR', min=0, max=1, default=from_hex(d['default'] or d['on']), update=on_change(s, k)))
                if d['kind'] == 'optional_color': setattr(S, rna(s, k) + '_on', P.BoolProperty(name=d['name'], default=d['default'] is not None, update=on_change(s, k)))
    S.frand_imp_part = P.EnumProperty(name='Part', items=[(b, p['name'], '') for b, p in importer().project_parts().items()])
    S.frand_imp_name = P.StringProperty(name='Name', description='Piece name'); S.frand_imp_bone = P.StringProperty(name='Bone', description='Empty: the part\'s usual. "body": wears the body. Or a bone: Head, Spine2, LeftHand')
    S.frand_imp_hide = P.BoolProperty(name='Hide the skin below', default=True, description='Turn off for a wide skirt or transparent clothing'); S.frand_imp_replace = P.BoolProperty(name='Replace, if it exists')
    S.frand_imp_sway = P.EnumProperty(name='Sway', items=[('ALONE', 'Decide automatically', 'Hanging hair and skirts sway. The "sways" vertex group on the mesh overrides everything'), ('NOT', 'No sway', ''), ('BOTTOM', 'Lower part', 'Choose how much of the height is loose')])
    S.frand_imp_loose = P.FloatProperty(name='How much is loose', min=.05, max=1, default=.8, subtype='FACTOR')
    bpy.types.Scene.frand_name = bpy.props.StringProperty(name='Name', description='Sheet name')
    bpy.types.Scene.frand_skin = bpy.props.FloatVectorProperty(name='Skin color', subtype='COLOR', min=0, max=1, default=DEFAULT_SKIN, update=skin_changed)
    for k in CLASSES:
        try: bpy.utils.unregister_class(getattr(bpy.types, k.__name__))
        except Exception: pass
        bpy.utils.register_class(k)
if __name__ in ('__main__', 'pieces_panel') or __name__.startswith('pieces_panel'): register()
