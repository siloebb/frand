"""Splits a base body into anatomical regions (head, neck, chest, upper arm, thumb...).
Blender -b --factory-startup -P anatomy.py -- bases/<base>/base.json <body> [--save out.blend] [--photos folder]
The rules are in the base file, under "anatomy". Each face gets one region; each region becomes a vertex group 'region_<name>'.
Sided regions end in _L or _R (the character's left and right). Does not change the original .blend.
"""
import bpy, bmesh, sys, os, json, math, fnmatch
from collections import Counter
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.normpath(os.path.join(HERE, '..', '..'))
ARGS = sys.argv[sys.argv.index('--') + 1:]
BASE_FILE, BODY = ARGS[0], ARGS[1]
def option(name):
    return ARGS[ARGS.index(name) + 1] if name in ARGS else None
with open(BASE_FILE, encoding='utf-8') as f_: BASE = json.load(f_)
A, PREFIX = BASE['anatomy'], BASE.get('bone_prefix', '')
bpy.ops.wm.open_mainfile(filepath=os.path.join(ROOT, BASE['bodies'][BODY]['source']))
arm = next(o for o in bpy.data.objects if o.type == 'ARMATURE')
body = next(o for o in bpy.data.objects if o.type == 'MESH' and o.parent == arm)
SIDES = {'L': 'Left', 'R': 'Right'}

def bone(name):
    return arm.data.bones[PREFIX + name]
def mirror(v, side):
    return Vector((-v[0], v[1], v[2])) if side == 'R' else Vector(v)
def bone_dir(name):
    b = bone(name); return ((arm.matrix_world @ b.tail_local) - (arm.matrix_world @ b.head_local)).normalized()

def plane(cut, side):
    """(point, normal) of a cut. The normal points to the root side."""
    name = cut['bone'].replace('{side}', SIDES.get(side, ''))
    b = bone(name)
    h, t = arm.matrix_world @ b.head_local, arm.matrix_world @ b.tail_local
    p = h.lerp(t, cut.get('along', 0)) + mirror(cut.get('offset', (0, 0, 0)), side)
    n = cut['normal']
    if n == 'bone': n = -bone_dir(name)
    elif n == 'joint': n = -(bone_dir(name) + bone_dir(b.parent.name[len(PREFIX):])).normalized()
    else: n = mirror(n, side)
    if 'tilt' in cut: n = n.normalized() + mirror(cut['tilt'], side)
    return p, n.normalized()

def above(p, cut):
    return (p - cut[0]).dot(cut[1]) >= 0

# skin weights per vertex, by bone name without prefix
gname = {g.index: g.name[len(PREFIX):] if g.name.startswith(PREFIX) else g.name for g in body.vertex_groups}

def bones_of(patterns, side):
    names = set(gname.values()); out = set()
    for pat in patterns:
        out |= set(fnmatch.filter(names, pat.replace('{side}', SIDES.get(side, ''))))
    return out

# chains: trunk once, sided chains once per side
CHAINS = {}      # key -> (chain name, side, bone set)
for cname, c in A['chains'].items():
    for side in (('L', 'R') if c.get('sided') else ('',)):
        bset = set()
        for pat in c['bones']:
            for s in (('L', 'R') if '{side}' in pat and not side else (side,)):
                bset |= bones_of([pat], s)
        CHAINS[(cname, side)] = bset
CUTS = {k: [plane(c, k[1]) for c in A['chains'][k[0]]['cuts']] for k in CHAINS}
ROOTS = {k: plane(A['chains'][k[0]]['root'], k[1]) for k in CHAINS if 'root' in A['chains'][k[0]]}

def seg_dist(p, a, b):
    ab = b - a; t = max(0, min(1, (p - a).dot(ab) / max(ab.length_squared, 1e-12)))
    return (p - (a + ab * t)).length
BONE_SEGS = {k: [(arm.matrix_world @ bone(n).head_local, arm.matrix_world @ bone(n).tail_local) for n in b if PREFIX + n in arm.data.bones]
             for k, b in CHAINS.items()}
def near_bones(key, p):
    """Chains with a 'radius' only take what is that close to their bones (keeps the side of the chest out of the arm)."""
    r = A['chains'][key[0]].get('radius')
    return r is None or min(seg_dist(p, a, b) for a, b in BONE_SEGS[key]) < r

LANDMARKS = BASE['bodies'][BODY].get('landmarks', {})      # points measured on this body (left side), for the face
def point(name):
    """A landmark is [x, y, z] or {"point": [x, y, z], "size": [rx, rz]} when this body's shape differs."""
    v = LANDMARKS[name]; return v['point'] if isinstance(v, dict) else v
def size(name):
    v = LANDMARKS.get(name); return v.get('size') if isinstance(v, dict) else None

def anchor(spec, side):
    """Where a shape sits: a landmark of the body ('at') or a bone's head ('bone'), plus 'offset'. Right side mirrored."""
    if 'at' in spec: base = mirror(point(spec['at']), side)
    else: base = arm.matrix_world @ bone(spec['bone'].replace('{side}', SIDES.get(side, ''))).head_local
    return base + mirror(spec.get('offset', (0, 0, 0)), side)

def shape(pt, side):
    """A part is inside some planes: (point, normal pointing out, edge or None). An 'oval' is seen from the front."""
    planes = []
    if 'cut' in pt:
        c = dict(pt['cut'])
        if 'at' in c:
            n = c['normal']; planes.append((anchor(c, side), mirror(n, side).normalized(), None))
        else:
            planes.append(plane(c, side) + (None,))
    if 'oval' in pt:
        o = pt['oval']; c = anchor(o, side); rx, rz = (o.get('at') and size(o['at'])) or o['radius']; k = o.get('sides', 16)
        pts = [c + Vector((rx * math.cos(2 * math.pi * i / k), 0, rz * math.sin(2 * math.pi * i / k))) for i in range(k)]
        for i in range(k):
            a, b = pts[i], pts[(i + 1) % k]; e = b - a
            n = Vector((e.z, 0, -e.x)).normalized()
            if n.dot(a - c) < 0: n = -n
            planes.append((a, n, (a, b)))
    ball = None
    if 'ball' in pt: ball = (anchor(pt['ball'], side), pt['ball']['radius'])
    return planes, ball

PARTS = A.get('parts', {})
SHAPES = {(base, pname, sd): shape(pt, sd) for base, spec in PARTS.items() for pname, pt in spec['parts'].items()
          for sd in (('L', 'R') if pt.get('sided') else ('',))}

def inside(key, p):
    planes, ball = SHAPES[key]
    if key[2] and (p.x < 0) != (key[2] == 'R'): return False          # sided parts only on their own side
    if any((p - q).dot(n) > 0 for q, n, _ in planes): return False
    return ball is None or (p - ball[0]).length <= ball[1]

def carve(region, p):
    """Parts cut out of a region, one level after the other: head -> face, ears; face -> eyes, nose, mouth..."""
    while True:
        base, side = (region[:-2], region[-1]) if region[-2:] in ('_L', '_R') else (region, '')
        spec = PARTS.get(base)
        if not spec: return region
        hit = next((k for k in SHAPES if k[0] == base and inside(k, p)), None)
        if hit is None: return spec.get('rest', base) + ('_' + side if side else '')
        region = hit[1] + ('_' + hit[2] if hit[2] else '')

def segment(key, p):
    segs = A['chains'][key[0]]['segments']
    for i, cut in enumerate(CUTS[key]):
        if above(p, cut): return segs[i]
    return segs[len(CUTS[key])]

def digit(key, p, w, region):
    c = A['chains'][key[0]].get('digits')
    if not c or region != c['in']: return region
    hand = sum(w.get(n, 0) for n in bones_of(['{side}Hand'], key[1]))
    best, best_w = None, hand
    for dname, d in c.items():
        if dname == 'in': continue
        dw = sum(w.get(n, 0) for n in bones_of(d['bones'], key[1]))
        if dw > best_w and not above(p, plane(d['cut'], key[1])): best, best_w = dname, dw
    return best or region

def classify(p, w):
    totals = {k: sum(w.get(n, 0) for n in b) for k, b in CHAINS.items()}
    trunk = next(k for k in CHAINS if k[0] == 'trunk')
    # a limb needs some of its weight and to be past its root cut; the root cut decides the border, not the weights
    limbs = [k for k, r in ROOTS.items() if totals[k] >= A.get('limb_weight', 0.1) and not above(p, r) and near_bones(k, p)]
    owner = max(limbs, key=totals.get) if limbs else trunk
    region = digit(owner, p, w, segment(owner, p))
    return carve(region + ('_' + owner[1] if owner[1] else ''), p)

me = body.data
mw = body.matrix_world
def face_regions():
    vw = [{gname[e.group]: e.weight for e in v.groups} for v in me.vertices]
    out = []
    for f in me.polygons:
        w = Counter()
        for i in f.vertices:
            for n, x in vw[i].items(): w[n] += x / len(f.vertices)
        out.append(classify(mw @ f.center, w))
    return out

# borders: which two sides each cut separates
def named(r, side): return r + ('_' + side if side else '')
TRUNK_REGIONS = set(next(c for c in A['chains'].values() if not c.get('sided'))['segments'])
BORDERS = []
for key, cuts in CUTS.items():
    segs = A['chains'][key[0]]['segments']
    for i, cut in enumerate(cuts):
        BORDERS.append(({named(segs[i], key[1]), named(segs[i + 1], key[1])}, cut))
    if key in ROOTS:
        BORDERS.append(({named(segs[0], key[1])} | TRUNK_REGIONS, ROOTS[key]))
    for dname, d in A['chains'][key[0]].get('digits', {}).items():
        if dname != 'in': BORDERS.append(({named('hand', key[1]), named(dname, key[1])}, plane(d['cut'], key[1])))

for (base, pname, sd), (planes, ball) in SHAPES.items():
    for q, n, edge in planes:
        BORDERS.append(({named(pname, sd), base}, (q, n), edge))
def expand(names_):
    """A carved region (head) stands for all its pieces (scalp, face, ears, and the face's own pieces)."""
    out = set(names_)
    while True:
        more = set(out)
        for base, spec in PARTS.items():
            if base in out:
                more.add(spec.get('rest', base))
                for pname, pt in spec['parts'].items():
                    more |= {named(pname, sd) for sd in (('L', 'R') if pt.get('sided') else ('',))} | {pname}
        if more == out: return out
        out = more
BORDERS = [(expand(b[0]), b[1], b[2] if len(b) > 2 else None) for b in BORDERS]

# first pass, then cut the mesh right on each plane (only near the border) and look again: borders become straight
regions = face_regions()
names = sorted(set(regions))
bm = bmesh.new(); bm.from_mesh(me)
layer = bm.faces.layers.int.new('region')
for f, r in zip(bm.faces, regions): f[layer] = names.index(r)
inv, rot = mw.inverted(), mw.to_3x3().transposed()
NEAR = A.get('cut_near', 0.03)
NEAR_EDGE = A.get('cut_near_edge', 0.006)
def along(c, edge):
    """Where c falls along an oval's edge, seen from the front: 0 at one end, 1 at the other."""
    a, b = edge; e = Vector((b.x - a.x, b.z - a.z)); d = Vector((c.x - a.x, c.z - a.z))
    return d.dot(e) / max(e.length_squared, 1e-12)
for sides, (p, n), edge in BORDERS:
    pl, nl = inv @ p, (rot @ n).normalized()
    ids = {names.index(r) for r in sides if r in names}
    near = NEAR_EDGE if edge else NEAR
    faces = [f for f in bm.faces if f[layer] in ids and abs((f.calc_center_median() - pl).dot(nl)) < near
             and (edge is None or -0.3 <= along(mw @ f.calc_center_median(), edge) <= 1.3)]
    if not faces: continue
    geom = list(faces) + list({e for f in faces for e in f.edges}) + list({v for f in faces for v in f.verts})
    bmesh.ops.bisect_plane(bm, geom=geom, dist=1e-5, plane_co=pl, plane_no=nl)
bm.to_mesh(me); bm.free()
regions = face_regions()

# vertex groups: a vertex goes to the region of most of its faces
vote = [Counter() for _ in me.vertices]
for f, r in zip(me.polygons, regions):
    for i in f.vertices: vote[i][r] += 1
groups = {}
for i, c in enumerate(vote):
    r = c.most_common(1)[0][0]
    if r not in groups: groups[r] = body.vertex_groups.new(name='region_' + r)
    groups[r].add([i], 1.0, 'REPLACE')
count = Counter(regions)
for r in sorted(count): print('REGION %-14s faces %5d' % (r, count[r]))
print('REGIONS', len(count))

# one flat color per region, to look at
def srgb(h):
    return tuple((lambda x: x / 12.92 if x <= .04045 else ((x + .055) / 1.055) ** 2.4)(int(h[i:i + 2], 16) / 255) for i in (1, 3, 5))
me.materials.clear()
slot = {}
for r in sorted(count):
    m = bpy.data.materials.new('region_' + r)
    col = srgb(A['colors'][r[:-2] if r[-2:] in ('_L', '_R') else r])
    if r.endswith('_R'): col = tuple(min(1, x * 0.6) for x in col)     # right side a bit darker, to tell them apart
    m.diffuse_color = (*col, 1); slot[r] = len(me.materials); me.materials.append(m)
for f, r in zip(me.polygons, regions): f.material_index = slot[r]

if option('--save'):
    bpy.ops.wm.save_as_mainfile(filepath=os.path.abspath(option('--save')))

if option('--photos'):
    out = os.path.abspath(option('--photos')); os.makedirs(out, exist_ok=True)
    sc = bpy.context.scene
    arm.data.pose_position = 'REST'
    for o in list(sc.objects):
        if o.type in ('CAMERA', 'LIGHT'): bpy.data.objects.remove(o)
    cam = bpy.data.objects.new('cam', bpy.data.cameras.new('cam')); sc.collection.objects.link(cam); sc.camera = cam
    cam.data.type = 'ORTHO'
    sc.render.engine = 'BLENDER_WORKBENCH'
    sh = sc.display.shading; sh.light = 'STUDIO'; sh.color_type = 'MATERIAL'; sh.show_object_outline = False
    sc.render.film_transparent = False
    views = {'front': (0, 1, 0), 'back': (0, -1, 0), 'left': (-1, 0, 0), 'three_quarter': (-0.7, 0.7, 0)}      # where the camera looks
    shots = [('full', 0.5, 1.1, 500, 1100), ('face', 0.88, 0.26, 600, 600), ('hand', None, 0.16, 600, 600)]
    for shot, z, size, rx, ry in shots:
        for vname, d in views.items():
            if shot != 'full' and vname == 'back': continue
            d = Vector(d).normalized()
            if shot == 'hand':
                if vname == 'left': continue
                c = arm.matrix_world @ bone('LeftHand').tail_local
            else:
                c = Vector((0, 0, z))
            cam.location = c - d * 3
            cam.rotation_euler = d.to_track_quat('-Z', 'Y').to_euler()
            cam.data.ortho_scale = size
            sc.render.resolution_x, sc.render.resolution_y = rx, ry
            sc.render.filepath = os.path.join(out, f'{BODY}_{shot}_{vname}.png')
            bpy.ops.render.render(write_still=True)
    print('PHOTOS', out)
