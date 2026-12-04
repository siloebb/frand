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

def carve(region, p):
    """Parts cut out of a region by a plane (and a ball, when given): face and ears out of the head."""
    base, side = (region[:-2], region[-1]) if region[-2:] in ('_L', '_R') else (region, '')
    spec = A.get('parts', {}).get(base)
    if not spec: return region
    for pname, pt in spec['parts'].items():
        for s in (('L', 'R') if pt.get('sided') else ('',)):
            if above(p, plane(pt['cut'], s)): continue
            if 'ball' in pt:
                c = arm.matrix_world @ bone(pt['ball']['bone']).head_local + mirror(pt['ball']['offset'], s)
                if (p - c).length > pt['ball']['radius']: continue
            return pname + ('_' + s if s else '')
    return spec.get('rest', base) + ('_' + side if side else '')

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

for base, spec in A.get('parts', {}).items():
    for pname, pt in spec['parts'].items():
        for sd in (('L', 'R') if pt.get('sided') else ('',)):
            BORDERS.append(({named(pname, sd), base}, plane(pt['cut'], sd)))
def expand(names_):
    """A carved region (head) stands for all its pieces (scalp, face, ears)."""
    out = set(names_)
    for base, spec in A.get('parts', {}).items():
        if base in out:
            out.add(spec.get('rest', base))
            for pname, pt in spec['parts'].items():
                out |= {named(pname, sd) for sd in (('L', 'R') if pt.get('sided') else ('',))}
    return out
BORDERS = [(expand(a), cut) for a, cut in BORDERS]

# first pass, then cut the mesh right on each plane (only near the border) and look again: borders become straight
regions = face_regions()
names = sorted(set(regions))
bm = bmesh.new(); bm.from_mesh(me)
layer = bm.faces.layers.int.new('region')
for f, r in zip(bm.faces, regions): f[layer] = names.index(r)
inv, rot = mw.inverted(), mw.to_3x3().transposed()
NEAR = A.get('cut_near', 0.03)
for sides, (p, n) in BORDERS:
    pl, nl = inv @ p, (rot @ n).normalized()
    ids = {names.index(r) for r in sides if r in names}
    faces = [f for f in bm.faces if f[layer] in ids and abs((f.calc_center_median() - pl).dot(nl)) < NEAR]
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
