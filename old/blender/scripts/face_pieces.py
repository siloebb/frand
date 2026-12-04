"""Eye and mouth made from an imported model. Blinking, looking and talking come from our own math (build_parts.py); from the model we take:
  eye    the outline of the white, the size and place of the iris, the colors, and the mesh of everything else (eyelashes, lines)
  mouth  the outline of the opening, the colors, and the mesh of everything else (lips)
How the model must be: only its left eye (x > 0); the parts told apart by the name of the material (or of the object):
  eye    white, iris, pupil. Out: reflection and skin (ours are used)        mouth   inside. Out: tooth, tongue (only their color is used) and skin
A model out of place or of another size is put in place by itself."""
import bpy, bmesh, json, math, os, re
from mathutils import Vector
from mathutils.kdtree import KDTree
N = 48      # columns of the outline
STEP = .006      # longest edge of the mesh, which must follow the curve of the head
ROLES = dict(
    eye=[('white', r'white|sclera|esclera|branco'), ('pupil', r'pupil'), ('iris', r'iris'), ('out', r'refle[cx]|highlight|brilho|skin|pele')],
    mouth=[('inside', r'inside|interior|dentro|cavity'), ('tooth', r'tooth|teeth|dente'), ('tongue', r'tongue|lingua'), ('out', r'skin|pele')])
WIDE = dict(eye=.066, mouth=.048); NAMES = dict(eye='the eye white "white" and the iris "iris"', mouth='the opening "inside"')
def role(part, *names):
    for n in names:
        for r, p in ROLES[part]:
            if re.search(p, n.lower()): return r
    return 'form'
def sockets(part):
    """Center and radii of the socket, on the open scene's body."""
    c = bpy.data.objects['Body']; s = 'eye_L' if part == 'eye' else part; g = c.vertex_groups['border_' + s].index; ps = [v.co for v in c.data.vertices if any(x.group == g and x.weight > 0 for x in v.groups)]
    a, z = (Vector([f(p[i] for p in ps) for i in range(3)]) for f in (min, max)); return (a + z) / 2, (z.x - a.x) / 2, (z.z - a.z) / 2
def box(ps): return [Vector([f(p[i] for p in ps) for i in range(3)]) for f in (min, max)]
def outline(tris):
    """Upper and lower edge, column by column, seen from the front: [[x, up, down], ...] from the inner to the outer corner."""
    x0, x1 = min(p.x for t in tris for p in t), max(p.x for t in tris for p in t); c, h = (x0 + x1) / 2, (x1 - x0) / 2; r = []
    for k in range(N + 1):
        x = c - h * math.cos(math.pi * k / N); x = min(max(x, x0 + h * 1e-3), x1 - h * 1e-3); zs = []
        for t in tris:
            for a, b in zip(t, t[1:] + t[:1]):
                if (a.x - x) * (b.x - x) <= 0 and abs(a.x - b.x) > 1e-9: zs.append(a.z + (b.z - a.z) * (x - a.x) / (b.x - a.x))
        if zs: r.append([x, max(zs), min(zs)])
    for q in (1, 2):      # a little smoothing: the model has few points
        for _ in range(2): v = [p[q] for p in r]; r = [p[:q] + [(v[max(i - 1, 0)] + 2 * v[i] + v[min(i + 1, len(v) - 1)]) / 4 if 0 < i < len(v) - 1 else v[i]] + p[q + 1:] for i, p in enumerate(r)]
    for e in (0, -1): m = (r[e][1] + r[e][2]) / 2; r[e][1] = r[e][2] = m      # the corners close
    return r
def store(ip, objs, part, name, title, swap, before, fits_only):
    """ip: the import_piece module. Same answer as import_piece.store."""
    Error, warnings = ip.Error, []; dg = bpy.context.evaluated_depsgraph_get(); faces = []      # (role, material, points, uvs)
    for o in objs:
        me = bpy.data.meshes.new_from_object(o.evaluated_get(dg)); M = before @ o.matrix_world; flip = M.determinant() < 0; P = [M @ v.co for v in me.vertices]; uv = me.uv_layers.active
        for p in me.polygons:
            m = me.materials[p.material_index] if p.material_index < len(me.materials) else None; ids, us = list(p.vertices), [tuple(uv.data[i].uv) if uv else (0, 0) for i in p.loop_indices]
            if flip: ids.reverse(); us.reverse()
            faces.append((role(part, m.name if m else '', o.name), m, [P[i].copy() for i in ids], us))
        bpy.data.meshes.remove(me)
    main = 'white' if part == 'eye' else 'inside'; have = {f[0] for f in faces}
    if part == 'eye':
        mid = [sum(p.x for p in f[2]) / len(f[2]) for f in faces]
        if min(mid) < -1e-4 and max(mid) > 1e-4 and (w := [m for m, f in zip(mid, faces) if f[0] == 'white']) and min(w) < -.02 < .02 < max(w): warnings.append('the model has both eyes: I used its left one, and the other came out mirrored'); faces = [f for m, f in zip(mid, faces) if m > 0]
    if main not in have and part == 'mouth' and have == {'form'}: faces = [('inside', *f[1:]) for f in faces]; warnings.append('no material called "inside": I took the whole model as the opening of the mouth')
    elif main not in have: raise Error(f'I could not tell the parts apart. Name the materials: {NAMES[part]}. The ones there are: ' + ', '.join(sorted({f[1].name if f[1] else 'no material' for f in faces})))
    if len(faces) > ip.BOUND // 4: raise Error(f'{len(faces)} faces is too many for an eye or a mouth (limit {ip.BOUND // 4}). Reduce the mesh')
    # in place: the middle of the white (or of the opening) on the socket
    a, z = box([p for f in faces if f[0] == main for p in f[2]]); cen, rx, rz = sockets(part); c0 = (a + z) / 2; wide = z.x - a.x
    if wide < 1e-5: raise Error('seen from the front the model has no size: fix the rotation')
    k = 1
    if not .4 * WIDE[part] < wide < 2 * rx or abs(c0.x - cen.x) > rx * .6 or abs(c0.z - cen.z) > rz * .9:
        k = WIDE[part] / wide; warnings.append(f'the model was out of place: I put it on the socket' + (f', {k:.3g} times its size' if abs(k - 1) > .01 else '')); faces = [(r, m, [cen + (p - c0) * k for p in ps], us) for r, m, ps, us in faces]
    R = [(r, m, [Vector((p.x - cen.x, p.y, p.z - cen.z)) for p in ps], us) for r, m, ps, us in faces]      # x and z from the middle of the socket
    ol = outline([f[2] for f in R if f[0] == main]); biggest = max(math.hypot(x / rx, v / rz) for x, u, d in ol for v in (u, d)); room = .88
    if biggest > room:      # must fit with skin around it
        e = room / biggest; warnings.append(f'too big for the socket: reduced to {e:.0%}'); R = [(r, m, [Vector((p.x * e, p.y, p.z * e)) for p in ps], us) for r, m, ps, us in R]; ol = [[x * e, u * e, d * e] for x, u, d in ol]
    hi = max(u - d for _, u, d in ol)
    if part == 'eye' and hi < .006: raise Error('the eye white is too thin')
    flat = lambda m: ip.color_of(m); hexa = ip.hexa; first = lambda r: next((f[1] for f in R if f[0] == r and f[1]), None); defaults, cfg = {}, dict(outline=[[round(v, 5) for v in p] for p in ol])
    dim = lambda c, e: tuple(x * e for x in c); lit = lambda c, e: tuple(x + (1 - x) * e for x in c); images = []
    if part == 'eye':
        ir = [p for f in R if f[0] == 'iris' for p in f[2]] or [p for f in R if f[0] == 'pupil' for p in f[2]]
        if ir: a, z = box(ir); cfg['iris'] = [round(v, 5) for v in ((z.x - a.x) / 2, (z.z - a.z) / 2, (a.z + z.z) / 2, (a.x + z.x) / 2)]
        else: w = ol[-1][0] - ol[0][0]; cfg['iris'] = [round(w * .34, 5), round(min(w * .4, hi * .45), 5), round(sum(u + d for _, u, d in ol) / 2 / len(ol), 5), round((ol[0][0] + ol[-1][0]) / 2, 5)]; warnings.append('no iris in the model: I used a size that fits')
        m = first('iris')
        if m and not ip.image_of(m)[0]: c = flat(m); defaults |= {'iris.bottom': hexa(c), 'iris.top': hexa(dim(c, .35)), 'iris.light': hexa(lit(c, .6)), 'iris.rim': hexa(dim(c, .12))}
        elif m: warnings.append('the iris image stays out: use "Iris or pupil drawing" to bring it in')
        if first('pupil') and not ip.image_of(first('pupil'))[0]: defaults['pupil.color'] = hexa(flat(first('pupil')))
        if first('white') and not ip.image_of(first('white'))[0]: defaults['white.color'] = hexa(flat(first('white')))
    else:
        for r in ('inside', 'tooth', 'tongue'):
            if first(r) and not ip.image_of(first(r))[0]: defaults[r] = hexa(flat(first(r)))
    # the rest of the mesh: how far each point stands out
    form = [f for f in R if f[0] == 'form']; mats, area = [], {}
    if form:
        ref = [p for f in R if f[0] == 'white' for p in f[2]] if part == 'eye' else [p for f in form for p in f[2]]
        kd = KDTree(len(ref)); [kd.insert((p.x, 0, p.z), i) for i, p in enumerate(ref)]; kd.balance(); yb = max(p.y for p in ref)
        def out(p):
            if part == 'eye': y = ref[kd.find((p.x, 0, p.z))[1]].y; return min(max(-.0055 + (y - p.y), .0010), .012)
            y = max(ref[i].y for _, i, _ in kd.find_range((p.x, 0, p.z), .010)); return min(max(y - p.y, 0), .012) + .0006
        for f in form:
            if f[1] not in mats: mats.append(f[1])
            q = sum(((y - f[2][0]).cross(x - f[2][0]) for x, y in zip(f[2][1:], f[2][2:])), Vector()).length; area[mats.index(f[1])] = area.get(mats.index(f[1]), 0) + q
    order = sorted(area, key=lambda i: -area[i]); listing, used = [], set()
    for i in order:
        m = mats[i]; rot = re.sub(r'\.\d+$', '', m.name) if m else 'Color'; key = ip.clean(rot) or 'color'
        while key in used or key in ('iris', 'pupil', 'white', 'reflection', 'eyelash', 'inside', 'tongue', 'tooth', 'piece', 'color', 'motion'): key = (key[:17] + '-x') if not key.endswith('-x') else key + 'x'
        used.add(key); im, alfa = ip.image_of(m) if m else (None, False); d = dict(id=key, name=rot[:1].upper() + rot[1:], color=hexa(flat(m)))
        if im: d['texture'] = f'tx-{ip.clean(name)}-{key}'; images.append(ip.texture(im, d['texture'], alfa))
        elif part == 'eye' and i == order[0]: d['paints'] = 'eyelash.color'; defaults['eyelash.color'] = d['color']
        listing.append(d)
    # the mesh: x and z from the socket, y = how much it stands out
    me = bpy.data.meshes.new('piece_imported'); pts, idx, fs, us, mi = [], {}, [], [], []
    for f in form:
        ids = []
        for p in f[2]:
            q = (round(p.x, 5), round(p.z, 5), round(out(p), 5))
            if q not in idx: idx[q] = len(pts); pts.append((q[0], q[2], q[1]))
            ids.append(idx[q])
        if len(set(ids)) == len(ids): fs.append(ids); us += f[3]; mi.append(order.index(mats.index(f[1])))
    me.from_pydata(pts, [], fs)
    if fs:
        l = me.uv_layers.new(name='UVMap'); [setattr(l.data[i], 'uv', x) for i, x in enumerate(us)]
        for _ in listing: me.materials.append(None)
        me.polygons.foreach_set('material_index', mi)
    if fs:      # large faces would cut through the curve of the head
        bm = bmesh.new(); bm.from_mesh(me)
        for _ in range(4):
            es = [e for e in bm.edges if e.calc_length() > STEP]
            if not es or len(bm.faces) > ip.BOUND // 4: break
            bmesh.ops.subdivide_edges(bm, edges=es, cuts=1, use_grid_fill=True)
        bm.to_mesh(me); bm.free()
    for a in ('gap', 'loose'): me.attributes.new(a, 'FLOAT', 'POINT')
    ob = bpy.data.objects.new('piece', me)
    if ob.name != 'piece': raise Error('there is already an object called "piece" in the scene: rename it')
    sc = bpy.context.scene; cfg = dict(name=title or name.replace('_', ' ').capitalize(), body=sc['body'], attach='Head', covers=[], hide=False, materials=listing, defaults=defaults, bones={}, head=[[0] * 3, [1] * 3], face=cfg, **({'fits': [ip.body_kind(sc['body'])]} if fits_only else {}))
    dest = os.path.join(ip.FOLDER, part); src_file = os.path.join(dest, name); os.makedirs(dest, exist_ok=True); tmp = os.path.join(dest, f'.{name}.tmp.blend')
    for i in images: i.use_fake_user = True
    bpy.data.libraries.write(tmp, {ob, *images}, fake_user=True, compress=True); os.replace(tmp, src_file + '.blend')
    with open(src_file + '.json', 'w', encoding='utf-8') as f: f.write('{\n' + ',\n'.join(f' {json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}' for k, v in cfg.items()) + '\n}\n')
    bpy.data.objects.remove(ob); bpy.data.meshes.remove(me)
    for i in images: bpy.data.images.remove(i)
    print('STORED', part, name, 'outline', len(ol), 'form faces', len(fs), 'iris', cfg['face'].get('iris'), 'materials', [(m['id'], m.get('paints') or m.get('texture') or m['color']) for m in listing], 'defaults', defaults); return warnings

# ---------- on the body (build_parts.py) ----------
class Lids:
    """The outline as two edges along x. t = 0 is the outer corner (on the left side), pi the inner one; the upper edge is 0..pi."""
    def __init__(self, ol):
        self.xs, self.up, self.down = ([p[i] for p in ol] for i in range(3)); self.x0, self.x1 = self.xs[0], self.xs[-1]; self.c, self.h = (self.x0 + self.x1) / 2, (self.x1 - self.x0) / 2
    def at(self, v, x):
        import numpy as np; return float(np.interp(x, self.xs, v))
    def edges(self, x): return self.at(self.up, x), self.at(self.down, x)
    def point(self, t, sx=1):
        c, s = math.cos(t), math.sin(t); x = self.c * sx + self.h * c; up, down = self.edges(x * sx); return x, up if s > 1e-9 else down
def lids(d): return Lids(d['cfg']['face']['outline'])
def mesh(d, mat_name, part, sx):
    """The rest of the mesh: points (x, how much it stands out, z), faces and uvs; mirrored on the right side."""
    P = [Vector((p.x * sx, p.y, p.z)) for p in d['pts']]; F = [(f if sx > 0 else f[::-1], mat_name(d, i, part)) for f, i in d['faces']]; U = [u if sx > 0 else u[::-1] for u in d['uvs']]; return P, F, U
def follow(base, curve, n=256):
    """For each point, which place of the closed curve base(t) it follows and how far from it. Returns f(new curve) -> points (x, z)."""
    ts = [2 * math.pi * i / n for i in range(n)]; kd = KDTree(n); B = [base(t) for t in ts]; [kd.insert((x, 0, z), i) for i, (x, z) in enumerate(B)]; kd.balance(); who = []
    for p in curve:
        mid = (base(math.acos(min(max((p.x - B[n // 2][0]) / max(B[0][0] - B[n // 2][0], 1e-9) * 2 - 1, -1), 1)))[1] + base(-math.acos(min(max((p.x - B[n // 2][0]) / max(B[0][0] - B[n // 2][0], 1e-9) * 2 - 1, -1), 1)))[1]) / 2
        i = kd.find((p.x, 0, p.z), filter=lambda i, up=p.z >= mid: (math.sin(ts[i]) >= -1e-9) == up or abs(math.sin(ts[i])) < .05)[1]; who.append((ts[i], p.x - B[i][0], p.z - B[i][1]))
    return lambda f: [(f(t)[0] + dx, f(t)[1] + dz) for t, dx, dz in who]
