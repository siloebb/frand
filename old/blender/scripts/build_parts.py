"""Builds a body's scene with swappable parts. Does not change the original .blend.
Blender -b --factory-startup -P build_parts.py -- blender/bodies/<body>.json [output.blend]
The body file says which base mesh to use and where each division and socket is.
"""
import bpy, bmesh, sys, os, math, json
import numpy as np
from math import pi, sin, cos, atan2, copysign
from collections import defaultdict
from mathutils import Vector, Matrix, Quaternion
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree
from mathutils.geometry import barycentric_transform

HERE = os.path.dirname(os.path.abspath(__file__)); PROJECT_ROOT = os.path.normpath(os.path.join(HERE, '..', '..'))
ARGS = sys.argv[sys.argv.index('--') + 1:]
with open(ARGS[0], encoding='utf-8') as f_: K = json.load(f_)
DV, EN = K['divisions'], K['sockets']
OUT = os.path.abspath(ARGS[1]) if len(ARGS) > 1 else os.path.join(PROJECT_ROOT, K['scene'])
bpy.ops.wm.open_mainfile(filepath=os.path.join(PROJECT_ROOT, K['base']))
arm = next(o for o in bpy.data.objects if o.type == 'ARMATURE')
orig = next(o for o in bpy.data.objects if o.type == 'MESH')
arm.name = 'Skeleton'
arm.data.pose_position = 'POSE'
sys.path.insert(0, HERE); import soft
SOFT = K.get('soft', {}); FOLLOWS = soft.weigh(orig, SOFT)      # soft parts: their bones already have the skin's weights from here on
GROUPS = [g.name for g in orig.vertex_groups]
G = {n.split(':')[-1]: i for i, n in enumerate(GROUPS)}
def head(bone): return arm.matrix_world @ arm.data.bones['mixamorig:' + bone].head_local

COLORS = {
 'head': (1,.72,.12), 'neck': (.30,.13,.05), 'torso': (.05,.22,.90), 'hips': (.30,.06,.70),
 'arm': (.0,.65,.60), 'forearm': (.45,.90,.10), 'thigh': (.95,.15,.50), 'shin': (.95,.38,.18),
 'nose': (.85,.01,.01), 'eye': (.02,.50,1), 'mouth': (.70,.01,.35), 'ear': (1,.25,.0),
 'hand': (.02,.45,.06), 'foot': (.16,.02,.32)}
sys.path.insert(0, HERE); import parts
DEFAULTS, PARTS = parts.load(os.path.join(HERE, '..', 'parts'))      # one file per part: pieces and fields that can be changed
hexa = lambda h: tuple((lambda x: x / 12.92 if x <= .04045 else ((x + .055) / 1.055) ** 2.4)(int(h[i:i + 2], 16) / 255) for i in (1, 3, 5))
MATS, TEXTURES = {}, {}      # TEXTURES: images brought by the imported pieces
def new_mat(name, color):
    m = bpy.data.materials.new(name); m.diffuse_color = (*color, 1); m.use_nodes = True
    b = next((n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED'), None)
    if b: b.inputs['Base Color'].default_value = (*color, 1); b.inputs['Roughness'].default_value = .7
    return m
for k, c in COLORS.items():
    MATS[k] = new_mat('part_' + k, c); MATS[k]['part_color'] = c
# palette: one image per slot (eye_L, mouth...). Each color takes a little square; the layered painted area (the iris) is on the left. The whole piece becomes a single draw
SIDE_P = {b: 256 if set(ps.get('paints', {})) - {'fabric'} else 64 for b, ps in PARTS.items()}; AREA = 192
AREAS = {b: sorted(set(ps.get('paints', {})) - {'fabric'}) for b, ps in PARTS.items()}
CELLS, USED = defaultdict(dict), defaultdict(set)      # place of each color in the part's palette; what each piece uses
def cell(b, m):
    cs = CELLS[b]
    if m not in cs:
        L = SIDE_P[b]; q = L // 8; w = AREA // max(len(AREAS[b]), 1)
        if m in AREAS[b]: cs[m] = (AREAS[b].index(m) * w, 0, w, L)
        else:
            x0 = AREA if AREAS[b] else 0; n = sum(k not in AREAS[b] for k in cs); cs[m] = (x0 + n // 8 * q, n % 8 * q, q, q)
        assert cs[m][0] + cs[m][2] <= SIDE_P[b], (b, 'palette is full')
    return cs[m]
def with_palette(slot):
    m = new_mat('palette_' + slot, (1, 1, 1)); nt = m.node_tree; b = next(n for n in nt.nodes if n.type == 'BSDF_PRINCIPLED'); b.inputs['Emission Strength'].default_value = 0
    for name, enters in (('glow_', 'Emission Color'), ('palette_', 'Base Color')):
        t = nt.nodes.new('ShaderNodeTexImage'); t.image = bpy.data.images.new(name + slot, *[SIDE_P[slot.split('_')[0]]] * 2); t.interpolation = 'Linear'; t.extension = 'EXTEND'; nt.links.new(t.outputs['Color'], b.inputs[enters])
    nt.nodes.active = t; t.select = True; return m
def with_texture(m, im):
    nt = m.node_tree; b = next(n for n in nt.nodes if n.type == 'BSDF_PRINCIPLED'); t = nt.nodes.new('ShaderNodeTexImage'); t.image = im; x = nt.nodes.new('ShaderNodeMix'); x.data_type = 'RGBA'; x.blend_type = 'MULTIPLY'; x.name = 'ink'
    x.inputs['Factor'].default_value = 1; colors_ = [i for i in x.inputs if i.type == 'RGBA']; nt.links.new(t.outputs['Color'], colors_[0]); colors_[1].default_value = (1, 1, 1, 1); nt.links.new(next(o for o in x.outputs if o.type == 'RGBA'), b.inputs['Base Color'])
    nt.nodes.active = t; t.select = True
def material(name, m):
    """A face's material and its little square in the palette. Skin: the part's. "fabric": gets light and outline. The rest: flat color, in the palette."""
    if m in COLORS: return MATS[m], None
    slot = name.split('__')[0]; b = slot.split('_')[0]
    if m.startswith('fabric'):
        n, uses, cel = 'fabric_' + slot + ('+' + m.split('+')[1] if '+' in m else ''), m.split('+')[1] if '+' in m else 'fabric', None
        if n not in MATS: MATS[n] = new_mat(n, (.5, .5, .5)); with_texture(MATS[n], TEXTURES[uses]) if uses in TEXTURES else None
    else:
        n, uses, cel = 'palette_' + slot, m, cell(b, m)
        if n not in MATS: MATS[n] = with_palette(slot)
    USED[b, name.split('__')[1]].add(uses); return MATS[n], cel

# ---------- 1. measures (hands and feet: borders on edges the mesh already has; face and ears: elliptical cut, 1b) ----------
bm = bmesh.new(); bm.from_mesh(orig.data)
# original surface, before the cuts: the shading (normals) comes from it
bm0 = bmesh.new(); bm0.from_mesh(orig.data); bmesh.ops.triangulate(bm0, faces=bm0.faces)
bm0.faces.ensure_lookup_table(); BVH0 = BVHTree.FromBMesh(bm0)
N0 = {tuple(v.co): orig.data.vertices[v.index].normal.copy() for v in bm0.verts}
def normal_original(co):
    h, _, fi, _ = BVH0.find_nearest(co); vs = bm0.faces[fi].verts
    w = barycentric_transform(h, *[v.co for v in vs], Vector((1, 0, 0)), Vector((0, 1, 0)), Vector((0, 0, 1)))
    return sum((N0[tuple(v.co)] * x for v, x in zip(vs, w)), Vector()).normalized()
dl = bm.verts.layers.deform.verify()
ARM = {s: {i for n, i in G.items() if n.startswith(s) and any(k in n for k in ('Arm', 'Hand'))} for s in ('Left', 'Right')}
def arm_weight(f, s): return sum(v[dl].get(i, 0) for v in f.verts for i in ARM[s]) / len(f.verts)
SIDES = {'Left': 1, 'Right': -1}
PL = {}   # arm planes: (point, normal)
for s in SIDES:
    o, c, m = head(s + 'Arm'), head(s + 'ForeArm'), head(s + 'Hand')
    PL[s] = {'shoulder': (o.lerp(c, .18), (c - o).normalized()), 'elbow': (c, (m - o).normalized()),
             'wrist': (m, (m - c).normalized())}
Z = DV; EO = EN['ear']
EAR = {}
for s, sx in SIDES.items():
    n = Vector(EO['direction']); n.x *= sx; n.normalize(); p = Vector(EO['point']); p.x *= sx; p += n * .003
    EAR[s] = (p, n)

# ---------- 1b. head sockets: curved cuts ----------
# Only on the head, which does not bend (a single bone): the new points change neither shape nor light.
ENC = bm.faces.layers.int.new('socket'); NAMES = ['']; SMOOTH = {}
OR = bm.faces.layers.int.new('face_original')
def cut_curve(name, c, rx, ry, ux, uy, filt, n, regular=False):
    """Cuts out an ellipse (n sides) seen along the direction perpendicular to ux, uy.
    regular: the border keeps only the n points of the ellipse (crossings slide to the nearest point)."""
    old = set(bm.verts)
    ridge = [c + ux * (cos(2 * pi * i / n) * rx) + uy * (sin(2 * pi * i / n) * ry) for i in range(n)]
    S_ = {f for f in bm.faces if filt(f.calc_center_median())}
    for f in bm.faces: f[OR] = 0
    for i, f in enumerate(S_): f[OR] = i + 1
    for a, b in zip(ridge, ridge[1:] + ridge[:1]):
        outside_ = (ux * (b - a).dot(uy) - uy * (b - a).dot(ux)).normalized()
        geom = list({x for f in S_ for x in (*f.verts, *f.edges, f)})
        res = bmesh.ops.bisect_plane(bm, geom=geom, plane_co=a, plane_no=outside_, dist=1e-5)
        S_ = {f for f in ({f for f in S_ if f.is_valid} | {g for g in res['geom'] if isinstance(g, bmesh.types.BMFace)}) if (f.calc_center_median() - a).dot(outside_) < 0}
    NAMES.append(name)
    K = len(NAMES) - 1
    for f in S_: f[ENC] = K
    inside = lambda f: f[ENC] == K
    on_border = lambda e: len(e.link_faces) == 2 and inside(e.link_faces[0]) != inside(e.link_faces[1])
    # each cut plane overshoots the point and leaves a line; together they turn around the ellipse: erase
    leftover = [e for e in bm.edges if len(e.link_faces) == 2 and e.link_faces[0][OR] and e.link_faces[0][OR] == e.link_faces[1][OR] and not on_border(e)]
    bmesh.ops.dissolve_edges(bm, edges=leftover, use_verts=False, use_face_split=False)
    bv = {v for e in bm.edges if on_border(e) for v in e.verts}
    bmesh.ops.dissolve_verts(bm, verts=[v for v in bm.verts if v not in old and v not in bv and len(v.link_edges) == 2])
    if regular:
        bv = {v for e in bm.edges if on_border(e) for v in e.verts}
        plane = lambda q: Vector(((q - c).dot(ux), (q - c).dot(uy)))
        corner = [min(bv, key=lambda v: (plane(v.co) - plane(q)).length) for q in ridge]
        assert len(set(corner)) == n, name
        assert max((plane(v.co) - plane(q)).length for v, q in zip(corner, ridge)) < 1e-3, name
        bmesh.ops.weld_verts(bm, targetmap={v: min(corner, key=lambda k_: (k_.co - v.co).length) for v in bv if v not in corner})
    for side in (True, False):      # faces with many sides become quads and triangles
        many = [f for f in bm.faces if len(f.verts) > 4 and inside(f) == side and (f[OR] or any(v in bv for v in f.verts))]
        tri = bmesh.ops.triangulate(bm, faces=many, quad_method='BEAUTY', ngon_method='BEAUTY')['faces']
        bmesh.ops.join_triangles(bm, faces=[f for f in tri if f.is_valid], angle_face_threshold=.6, angle_shape_threshold=1.0)
    S_ = [f for f in bm.faces if inside(f)]
    print('BORDER', name, sum(on_border(e) for e in bm.edges), 'open in the mesh', sum(e.is_boundary for e in bm.edges), 'non manifold', sum(len(e.link_faces) > 2 for e in bm.edges))
    iH = G['Head']; print('SOCKET', name, 'faces', len(S_), 'minimum weight on the head', round(min(v[dl].get(iH, 0) for f in S_ for v in f.verts), 3))
eX, eZ = Vector((1, 0, 0)), Vector((0, 0, 1))
def front(cx, cz, radius_): return lambda q: q.y < K['face_y'] and abs(q.x - cx) < radius_ and abs(q.z - cz) < radius_
for name_, leftover_ in (('nose', .07), ('mouth', .10)):
    k_ = EN[name_]; cx_, cz_ = k_['cut']; cut_curve(name_, Vector((cx_, 0, cz_)), *k_['rays'], eX, eZ, front(0, cz_, leftover_), k_['points'], regular=name_ == 'mouth')
OL = EN['eye']; ox_, oz_ = OL['cut']
for L, sx in (('L', 1), ('R', -1)):
    cut_curve('eye_' + L, Vector((ox_ * sx + OL['middle'], 0, oz_)), *OL['rays'], eX, eZ, front(ox_ * sx, oz_, .09), OL['points'], regular=True)
for s_, L in (('Left', 'L'), ('Right', 'R')):
    sx = SIDES[s_]; p, n = EAR[s_]
    (ya, yb), (za, zb), (va, vb), (wa, wb) = EO['tab_y'], EO['tab_z'], EO['back_to_y'], EO['back_to_z']
    on_ear = lambda c, f=0: ya - f < c.y < yb + f and za - f < c.z < zb + f
    hv = [v.co for v in bm.verts if v.co.x * sx > .03 and va < v.co.y < vb and wa < v.co.z < wb and not on_ear(v.co)]
    base_ = lambda y, z: [1, y, z, y*y, y*z, z*z, y**3, y*y*z, y*z*z, z**3]
    for _ in range(6):      # throws away points that are not on the smooth side of the head
        CF = np.linalg.lstsq(np.array([base_(v.y, v.z - .75) for v in hv]), np.array([v.x * sx for v in hv]), rcond=None)[0]
        er = [abs(float(np.dot(CF, base_(v.y, v.z - .75))) - v.x * sx) for v in hv]
        if max(er) < .003 or len(hv) < 40: break
        lim_ = max(.003, sorted(er)[int(len(er) * .92)]); hv = [v for v, x in zip(hv, er) if x <= lim_]
    SMOOTH[L] = lambda y, z, CF=CF: float(np.dot(CF, base_(y, z - .75)))      # head without ear: |x| = f(y, z)
    up = (eZ - n * eZ.dot(n)).normalized(); fr = n.cross(up).normalized()
    leaves = [v.co for v in bm.verts if on_ear(v.co) and v.co.x * sx > EO['tab_x'] and v.co.z > EO['tab_z_min'] and (v.co - p).dot(n) > .001]   # only the ear flap
    us = [(q - p).dot(fr) for q in leaves]; vs_ = [(q - p).dot(up) for q in leaves]
    c2 = p + fr * ((min(us) + max(us)) / 2) + up * ((min(vs_) + max(vs_)) / 2); ru, rv = (max(us) - min(us)) / 2, (max(vs_) - min(vs_)) / 2
    fwd = Vector((0, -1, 0)); fwd = (fwd - n * fwd.dot(n)).normalized()
    c2 = c2 + fwd * EO['front']; (ru, rv), k = EO['rays'], 1          # widened to the front: takes the whole base of the ear
    print('EAR', L, 'points', len(leaves), 'rays', round(ru * k, 4), round(rv * k, 4), 'center', [round(x, 3) for x in c2], 'smooth head error', round(max(er), 4))
    cut_curve('ear_' + L, c2, ru * k, rv * k, fr, up, lambda q: q.x * sx > .04 and (q - p).length < .13, EO['points'], regular=True)
# ---------- 2. classify each face ----------
def class_(f):
    if f[ENC]: return NAMES[f[ENC]]
    c = f.calc_center_median(); s = 'Left' if c.x > 0 else 'Right'; L = 'L' if s == 'Left' else 'R'
    if arm_weight(f, s) > .25 and c.z < DV['arm_ceiling']:
        d = {k: (c - p).dot(n) for k, (p, n) in PL[s].items()}
        if d['wrist'] > 0: return 'hand_' + L
        if d['elbow'] > 0: return 'forearm_' + L
        p0, n0 = PL[s]['shoulder']; axis = (c - p0) - n0 * (c - p0).dot(n0)
        if d['shoulder'] > 0 and axis.length < DV['shoulder_radius']: return 'arm_' + L
    if c.z > Z['neck_top'] or (c.z > DV['chin_z'] and c.y < DV['chin_y']):
        ax = abs(c.x)
        return 'head'
    if c.z > Z['neck_base'] and abs(c.x) < DV['neck_width']: return 'neck'
    if c.z < Z['ankle']: return 'foot_' + L
    if c.z < Z['knee']: return 'shin_' + L
    if c.z < Z['thigh']: return 'thigh_' + L
    return 'hips' if c.z < Z['waist'] else 'torso'
bm.faces.ensure_lookup_table()
cl = {f: class_(f) for f in bm.faces}
# border = smallest edge outline between the part's tip (inside) and the body (outside)
def smallest_outline(reg, inside, outside):
    R_ = set(reg); cap = defaultdict(dict)
    for f in reg:
        for e in f.edges:
            for g in e.link_faces:
                if g is not f:
                    h = g if g in R_ else 'T'
                    cap[f][h] = cap[f].get(h, 0) + e.calc_length()
                    if h != 'T': cap[h].setdefault(f, 0)
    for f in reg:
        if inside(f): cap['S'][f] = 1e9; cap[f].pop('T', None)
        elif outside(f) or 'T' in cap[f]: cap[f]['T'] = 1e9
    while True:
        parent = {'S': None}; row = ['S']
        for u in row:
            for v, x in cap[u].items():
                if x > 1e-9 and v not in parent: parent[v] = u; row.append(v)
        if 'T' not in parent: return [f for f in parent if f != 'S']
        v, fl = 'T', 1e9
        while parent[v] is not None: fl = min(fl, cap[parent[v]][v]); v = parent[v]
        v = 'T'
        while parent[v] is not None:
            u = parent[v]; cap[u][v] -= fl; cap[v][u] = cap[v].get(u, 0) + fl; v = u
CM = {f: f.calc_center_median() for f in bm.faces}
for s_, L in (('Left', 'L'), ('Right', 'R')):
    sx = SIDES[s_]
    p, n = PL[s_]['wrist']; d = lambda f: (CM[f] - p).dot(n)
    reg = [f for f in bm.faces if cl[f] in ('hand_' + L, 'forearm_' + L)]
    m = set(smallest_outline(reg, lambda f: d(f) > .014, lambda f: d(f) < -.022))
    for f in reg: cl[f] = ('hand_' if f in m else 'forearm_') + L
    reg = [f for f in bm.faces if cl[f] in ('foot_' + L, 'shin_' + L)]
    m = set(smallest_outline(reg, lambda f: CM[f].z < DV['right_foot'], lambda f: CM[f].z > DV['right_shin']))
    for f in reg: cl[f] = ('foot_' if f in m else 'shin_') + L
    # the other divisions (color only, for now) follow the same rule
    for A, B, k in (('forearm_', 'arm_', 'elbow'), ('arm_', 'torso', 'shoulder')):
        A, B = A + L, B + (L if B.endswith('_') else ''); p, n = PL[s_][k]; d = lambda f: (CM[f] - p).dot(n)
        reg = [f for f in bm.faces if cl[f] == A or (cl[f] == B and (B != 'torso' or ((CM[f] - p).length < .085 and CM[f].x * sx > .03)))]
        m = set(smallest_outline(reg, lambda f: cl[f] == A and d(f) > .022, lambda f: cl[f] == B and (d(f) < -.022 or arm_weight(f, s_) < .25)))
        for f in reg: cl[f] = A if f in m else B
    for A, B, z in (('shin_' + L, 'thigh_' + L, Z['knee']), ('thigh_' + L, 'hips', Z['thigh'])):
        reg = [f for f in bm.faces if cl[f] == A or (cl[f] == B and CM[f].x * sx > 0)]
        m = set(smallest_outline(reg, lambda f: CM[f].z < z - .022, lambda f: CM[f].z > z + .022))
        for f in reg: cl[f] = A if f in m else B
for A, B, z in (('torso', 'hips', Z['waist']), ('neck', 'torso', Z['neck_base'])):
    reg = [f for f in bm.faces if cl[f] in (A, B) or (A == 'neck' and cl[f] == 'head')]
    m = set(smallest_outline(reg, lambda f: cl[f] == 'head' or CM[f].z > z + (.022 if A == 'torso' else .012), lambda f: CM[f].z < z - .022))
    for f in reg:
        if cl[f] != 'head': cl[f] = A if f in m else B
reg = [f for f in bm.faces if cl[f] in ('head', 'neck')]
m = set(smallest_outline(reg, lambda f: cl[f] == 'head' and (CM[f].z > DV['right_head_z'] or CM[f].y < K['face_y']), lambda f: cl[f] == 'neck' and CM[f].z < DV['right_neck_z']))
for f in reg: cl[f] = 'head' if f in m else 'neck'
bm.normal_update()
SLOTS = ['nose', 'eye_L', 'eye_R', 'mouth', 'ear_L', 'ear_R', 'hand_L', 'hand_R', 'foot_L', 'foot_R']
BVH = BVHTree.FromBMesh(bm)
verts = list(bm.verts); bm.verts.index_update()
NORMAL = {v.index: normal_original(v.co) for v in verts}
WEIGHT = {v.index: dict(v[dl].items()) for v in verts}
POS = {v.index: v.co.copy() for v in verts}
kd = KDTree(len(verts)); [kd.insert(v.co, v.index) for v in verts]; kd.balance()
uvl = bm.loops.layers.uv.active
FACES = defaultdict(list)
FINAL_CLASS = [cl[f] for f in bm.faces]
for f in bm.faces: FACES[cl[f]].append(([v.index for v in f.verts], [l[uvl].uv.copy() for l in f.loops]))
print('CLASSES', {k: len(v) for k, v in sorted(FACES.items())})

# ---------- 3. create objects ----------
def collection(name, parent=None):
    c = bpy.data.collections.new(name); (parent or bpy.context.scene.collection).children.link(c); return c
C_BODY = collection('Body'); C_PIECES = collection('Pieces'); C_SLOT = {}
BODY_CENTER = Vector((0, 0, .5))
def object_(name, pts, faces, mats, weights, fixed_normals, col, uvs=None):
    """faces: [(indices, material_name)]; fixed_normals: {index: normal}"""
    me = bpy.data.meshes.new(name); me.from_pydata(pts, [], [f for f, _ in faces]); me.update()
    used, uvs = [], [list(x) for x in uvs] if uvs else None
    for i, (_, m) in enumerate(faces):
        mt, c = material(name, m)
        if mt not in used: used.append(mt); me.materials.append(mt)
        me.polygons[i].material_index = used.index(mt)
        if c: b = name.split('_')[0]; ar = m in AREAS[b]; uvs[i] = [((c[0] + (min(max(u, 0), 1) if ar else .5) * c[2]) / SIDE_P[b], (c[1] + (min(max(v, 0), 1) if ar else .5) * c[3]) / SIDE_P[b]) for u, v in uvs[i]]
    me.polygons.foreach_set('use_smooth', [True] * len(me.polygons))
    if uvs:
        lay = me.uv_layers.new(name='UVMap'); k = 0
        for fuv in uvs:
            for uv in fuv: lay.data[k].uv = uv; k += 1
    ob = bpy.data.objects.new(name, me); col.objects.link(ob)
    for g in GROUPS: ob.vertex_groups.new(name=g)
    for g in sorted({g for w in weights for g in w if isinstance(g, str)}): ob.vertex_groups.new(name=g)      # spring bones
    for i, w in enumerate(weights):
        for g, x in w.items(): ob.vertex_groups[g].add([i], x, 'REPLACE')
    ns = [v.normal.copy() for v in me.vertices]
    for i, n in fixed_normals.items(): ns[i] = n
    me.normals_split_custom_set_from_vertices(ns)
    ob.parent = arm; ob.matrix_parent_inverse = arm.matrix_world.inverted()
    ob.modifiers.new('Armature', 'ARMATURE').object = arm
    return ob
def extract(name, classes, col, more=None):
    """more: loose chunk that goes along (nails): points, normals and faces."""
    mapping, pts, faces, uvs = {}, [], [], []
    for k in classes:
        for vs, uv in FACES[k]:
            for v in vs:
                if v not in mapping: mapping[v] = len(pts); pts.append(POS[v])
            faces.append(([mapping[v] for v in vs], k.split('_')[0])); uvs.append(uv)
    inv = {i: v for v, i in mapping.items()}
    weights, nor = [WEIGHT[inv[i]] for i in range(len(pts))], {i: NORMAL[inv[i]] for i in range(len(pts))}
    if more:
        n = len(pts); pts += more[0]; weights += [WEIGHT[kd.find(p)[1]] for p in more[0]]; nor.update({n + i: x for i, x in enumerate(more[1])})
        for f, m in more[2]: faces.append(([n + i for i in f], m)); uvs.append([(.5, .5)] * len(f))
    return object_(name, pts, faces, None, weights, nor, col, uvs), mapping

body, body_map = extract('Body', [k for k in FACES if k not in SLOTS], C_BODY)
def ring(slot):
    """Vertices of the socket border, in order, in the direction of the piece's faces."""
    cont = defaultdict(int)
    for vs, _ in FACES[slot]:
        for a, b in zip(vs, vs[1:] + vs[:1]): cont[(a, b)] += 1
    # only a border touching another part counts (the Tripo mesh has tiny holes in the thumbs)
    outside = {(a, b) for k, fs in FACES.items() if k != slot for vs, _ in fs for a, b in zip(vs, vs[1:] + vs[:1])}
    prox = {a: b for (a, b) in cont if (b, a) not in cont and (b, a) in outside}
    start = next(iter(prox)); r = [start]
    while prox[r[-1]] != start:
        r.append(prox[r[-1]]); assert len(r) < 500, slot
    assert len(r) == len(prox), f'{slot}: border with more than one ring ({len(r)}/{len(prox)})'
    return r
RING = {s: ring(s) for s in SLOTS}
print('RINGS', {s: (len(r), round(min(POS[v].z for v in r), 3), round(max(POS[v].z for v in r), 3)) for s, r in RING.items()})

def registrar(ob, slot, variant, default):
    ob['slot'] = slot; ob['variant'] = variant; ob['active'] = default
    ob.hide_viewport = ob.hide_render = not default
def col_slot(slot):
    b = slot.split('_')[0]
    if b not in C_SLOT: C_SLOT[b] = collection('Pieces ' + b, C_PIECES)
    return C_SLOT[b]
def sup(c, rx, ry, n, M, ux, uy):
    """M points of a superellipse (n=2 ellipse, high n = rectangle)."""
    e = 2 / n
    return [c + ux * (copysign(abs(cos(t)) ** e, cos(t)) * rx) + uy * (copysign(abs(sin(t)) ** e, sin(t)) * ry) for t in (2 * pi * i / M for i in range(M))]

def loft(slot, variant, ring_list, ux, uy, bone, extra=None, center=None, grade=None, strips=None, keys=None, free=None):
    """free: (points, faces, uvs) of any mesh that goes along. keys: {name: (rings, extra, strips[, points of the free mesh])} with the same points in another position (they become shape keys)."""
    """rings: [(points, material)] from the socket to the tip. Ring 0 is the body's REAL border."""
    b = RING[slot]; base = slot.split('_')[0]
    c = center or sum((POS[v] for v in b), Vector()) / len(b)
    ang = lambda p, o: atan2((p - o).dot(uy), (p - o).dot(ux)) % (2 * pi)
    def area(vs): return sum((POS[x] - c).dot(ux) * (POS[y] - c).dot(uy) - (POS[y] - c).dot(ux) * (POS[x] - c).dot(uy) for x, y in zip(vs, vs[1:] + vs[:1]))
    seq = b if area(b) > 0 else b[::-1]
    zero = lambda a: abs((a + pi) % (2 * pi) - pi)
    i0 = min(range(len(seq)), key=lambda i: zero(ang(POS[seq[i]], c)) if grade else ang(POS[seq[i]], c)); seq = seq[i0:] + seq[:i0]
    pts = [POS[v].copy() for v in seq]; weights = [WEIGHT[v] for v in seq]; fixed = {i: NORMAL[v] for i, v in enumerate(seq)}
    ant = [(ang(POS[v], c), i) for i, v in enumerate(seq)]
    if grade: ant = [(a - 2 * pi if a > pi and i == 0 else a, i) for a, i in ant]
    if any(y[0] <= x[0] for x, y in zip(ant, ant[1:])):   # irregular outline: uses the length travelled
        cs = [0]
        for x, y in zip(seq, seq[1:] + seq[:1]): cs.append(cs[-1] + (POS[y] - POS[x]).length)
        ant = [(ant[0][0] + 2 * pi * cs[i] / cs[-1], i) for i in range(len(seq))]
    uvv = [(a / (2 * pi), 0) for a, _ in ant]
    faces = []
    nan = len(ring_list)
    for k, (ps, mat, *nfix) in enumerate(ring_list):
        o = sum(ps, Vector()) / len(ps); new_one = []
        for j, p in enumerate(ps):
            i = len(pts); pts.append(p)
            if nfix: fixed[i] = nfix[0][j]
            w = {G[bone]: 1.0} if bone else WEIGHT[kd.find(p)[1]]
            weights.append(w); a = 2 * pi * j / len(ps); new_one.append((a, i)); uvv.append((a / (2 * pi), (k + 1) / (nan + 1)))
        mat = mat or base
        # zipper between two rings with different point counts
        if len(ant) == len(new_one) and (k > 0 or grade):
            n = len(ant)
            for j in range(n):
                faces.append(([ant[j][1], ant[(j + 1) % n][1], new_one[(j + 1) % n][1], new_one[j][1]], mat))
        else:
            if center is not None and bone is None:
                real = sorted((ang(pts[i], c), i) for _, i in new_one); ids = [i for _, i in real]; q = ids.index(new_one[0][1])
                if ids[q:] + ids[:q] == [i for _, i in new_one]: new_z = real
                else: new_z = new_one; print('WARNING angle', slot, variant)
            else: new_z = new_one
            A = ant + [(ant[0][0] + 2 * pi, ant[0][1])]; B = new_z
            s0 = min(range(len(B)), key=lambda j: abs((B[j][0] - A[0][0] + pi) % (2 * pi) - pi))
            B = [(B[(s0 + j) % len(B)][0] + (2 * pi if s0 + j >= len(B) else 0), B[(s0 + j) % len(B)][1]) for j in range(len(B) + 1)]
            if B[0][0] - A[0][0] > pi: B = [(a - 2 * pi, i) for a, i in B]
            ia = ib = 0
            while ia < len(A) - 1 or ib < len(B) - 1:
                if ib == len(B) - 1 or (ia < len(A) - 1 and A[ia + 1][0] <= B[ib + 1][0]):
                    faces.append(([A[ia][1], A[ia + 1][1], B[ib][1]], mat)); ia += 1
                else:
                    faces.append(([A[ia][1], B[ib + 1][1], B[ib][1]], mat)); ib += 1
        ant = new_one
    # cap
    if grade:      # grid of quads: no single point in the middle
        m_ = len(ant) // 4; assert len(ant) == 4 * m_; ids = [i for _, i in ant]; d_ = m_ // 2; ids = ids[-d_:] + ids[:-d_]
        Q = {}
        for q in range(m_): Q[q, 0] = ids[q]; Q[m_, q] = ids[m_ + q]; Q[m_ - q, m_] = ids[2 * m_ + q]; Q[0, m_ - q] = ids[3 * m_ + q]
        middle = [(x, y) for x in range(1, m_) for y in range(1, m_)]; border_q = dict(Q)
        def grade_pts(pos):
            val = {k_: pos[i].copy() for k_, i in border_q.items()}
            o = sum(val.values(), Vector()) / len(val)
            for k_ in middle: val[k_] = o.copy()
            for _ in range(300):
                for x, y in middle: val[x, y] = (val[x-1, y] + val[x+1, y] + val[x, y-1] + val[x, y+1]) / 4
            return [grade(val[k_]) for k_ in middle]
        for k_, (q, nq) in zip(middle, grade_pts(pts)):
            i = len(pts); Q[k_] = i; pts.append(q); weights.append({G[bone]: 1.0} if bone else WEIGHT[kd.find(q)[1]]); uvv.append((k_[0] / m_, k_[1] / m_))
            if nq is not None: fixed[i] = nq
        for x in range(m_):
            for y in range(m_): faces.append(([Q[x, y], Q[x+1, y], Q[x+1, y+1], Q[x, y+1]], ring_list[-1][1] or base))
        ant = []
    else:
        o = sum((pts[i] for _, i in ant), Vector()) / len(ant); ci = len(pts); pts.append(o)
        weights.append({G[bone]: 1.0} if bone else WEIGHT[kd.find(o)[1]]); uvv.append((.5, 1))
    mat = ring_list[-1][1] or base
    for (_, i), (_, j) in zip(ant, ant[1:] + ant[:1]): faces.append(([i, j, ci], mat))
    for rings, mat, *uvf in (extra or []):     # loose discs (iris, pupil), in rings to follow the curve; uvf: place of each point in the painted area, from 0 to 1
        start = len(pts); nr, nm = len(rings), len(rings[0])
        for ps in rings:
            for p in ps: pts.append(p); weights.append(WEIGHT[kd.find(p)[1]]); uvv.append(uvf[0](p) if uvf else (.5, .5))
        ci = len(pts); o = sum(rings[-1], Vector()) / nm; pts.append(o); weights.append(WEIGHT[kd.find(o)[1]]); uvv.append(uvf[0](o) if uvf else (.5, .5))
        for a in range(nr - 1):
            for j in range(nm): faces.append(([start + a * nm + j, start + a * nm + (j + 1) % nm, start + (a + 1) * nm + (j + 1) % nm, start + (a + 1) * nm + j], mat))
        for j in range(nm): faces.append(([start + (nr - 1) * nm + j, start + (nr - 1) * nm + (j + 1) % nm, ci], mat))
    n_base = len(faces) - sum(len(r_) * len(r_[0]) for r_, *_ in (extra or []))
    for rows, mat in (strips or []):      # open bands (eyelash, teeth)
        start = len(pts); nc_ = len(rows[0])
        for ps in rows:
            for p in ps: pts.append(p); weights.append(WEIGHT[kd.find(p)[1]]); uvv.append((.5, .5))
        for a in range(len(rows) - 1):
            for j in range(nc_ - 1): faces.append(([start + a * nc_ + j, start + a * nc_ + j + 1, start + (a + 1) * nc_ + j + 1, start + (a + 1) * nc_ + j], mat))
    n_free, start = len(faces), len(pts)
    if free:
        for p in free[0]: pts.append(p); weights.append(WEIGHT[kd.find(p)[1]]); uvv.append((.5, .5))
    # face direction: the piece's border must follow the same direction as the socket
    pos = {v: i for i, v in enumerate(seq)}
    dirs = {(x, y) for f, _ in faces for x, y in zip(f, f[1:] + f[:1])}
    if (pos[b[0]], pos[b[1]]) not in dirs: faces = [(f[::-1], m) for f, m in faces]
    for k in range(n_base, n_free):      # loose parts always face the front
        f, m = faces[k]; n_ = sum(((pts[f[q]] - pts[f[0]]).cross(pts[f[q + 1]] - pts[f[0]]) for q in range(1, len(f) - 1)), Vector())
        if n_.y > 0: faces[k] = (f[::-1], m)
    uvs = []
    for f, _ in faces:
        us = [uvv[i] for i in f]
        if max(u for u, _ in us) - min(u for u, _ in us) > .5: us = [(u + 1 if u < .5 else u, v) for u, v in us]
        uvs.append(us)
    if free: faces += [([start + i for i in f], m) for f, m in free[1]]; uvs += free[2]
    ob = object_(f'{slot}__{variant}', pts, faces, None, weights, fixed, col_slot(slot), uvs)
    for name, (an2, ex2, ti2, *fr2) in (keys or {}).items():
        alt = [POS[v].copy() for v in seq] + [p for ps, *_ in an2 for p in ps]
        if grade: alt += [q for q, _ in grade_pts(alt)]
        else: alt.append(sum(an2[-1][0], Vector()) / len(an2[-1][0]))
        for rings, *_ in (ex2 or []): alt += [p for ps in rings for p in ps] + [sum(rings[-1], Vector()) / len(rings[-1])]
        for rows, _ in (ti2 or []): alt += [p for ps in rows for p in ps]
        if fr2: alt += fr2[0]
        assert len(alt) == len(pts), (slot, variant, name, len(alt), len(pts))
        if not me_keys(ob): ob.shape_key_add(name='Basis', from_mix=False)
        kb = ob.shape_key_add(name=name, from_mix=False); kb.data.foreach_set('co', [x for p in alt for x in p])
    registrar(ob, slot, variant, False); return ob
def me_keys(ob): return ob.data.shape_keys

def deformed(slot, variant, fn):
    """Variant with the SAME mesh, pushed; the border stays put (it could be a shape key)."""
    ob, mapping = extract(f'{slot}__{variant}', [slot], col_slot(slot), NAILS.get(slot))
    bset = {mapping[v] for v in RING[slot]}; me = ob.data
    for v in me.vertices:
        if v.index not in bset: v.co = fn(v.co.copy())
    me.update(); inv = {i: v for v, i in mapping.items()}
    me.normals_split_custom_set_from_vertices([(0, 0, 0)] * len(me.vertices))
    ns = [v.normal.copy() for v in me.vertices]
    for i in bset: ns[i] = NORMAL[inv[i]]
    me.normals_split_custom_set_from_vertices(ns)
    registrar(ob, slot, variant, False)

def nails(L, s, sx):
    """A smooth little plate resting on the back of each fingertip. The bones say where the finger is; the weights, which skin is its own."""
    fs = [vs for vs, _ in FACES['hand_' + L]]; pts, nor, faces = [], [], []; N_, AN = 20, (.35, .65, .88, 1)
    owner = {v: max(WEIGHT[v], key=WEIGHT[v].get) for vs in fs for v in vs}
    for finger in ('Thumb', 'Index', 'Middle', 'Ring', 'Pinky'):
        p2, p3 = head(f'{s}Hand{finger}3'), head(f'{s}Hand{finger}4'); gs = {G[f'{s}Hand{finger}{k}'] for k in (1, 2, 3, 4) if f'{s}Hand{finger}{k}' in G}
        mine = [vs for vs in fs if sum(owner[v] in gs for v in vs) * 2 >= len(vs)]; ids = sorted({v for vs in mine for v in vs})
        if len(ids) < 8: print('NAIL without finger', L, finger); continue
        ix = {v: i for i, v in enumerate(ids)}; bv = BVHTree.FromPolygons([POS[v] for v in ids], [[ix[v] for v in vs] for vs in mine])
        a = (p3 - p2).normalized(); tip = max((POS[v] - p2).dot(a) for v in ids); end = [POS[v] for v in ids if (POS[v] - p2).dot(a) > tip - .016]; middle = sum(end, Vector()) / len(end)
        back = Vector((sx * .75, -.66, 0)) if finger == 'Thumb' else Vector((sx, 0, 0)); d = (back - a * back.dot(a)).normalized(); w = a.cross(d)
        width = min(max((max((q - middle).dot(w) for q in end) - min((q - middle).dot(w) for q in end)) * .5, .005), .0085) * .70; len_ = width * 1.22; c = middle + a * (tip - len_ - .0030 - (middle - p2).dot(a))
        xy = [(0, 0)] + [(copysign(abs(cos(t_)) ** .75, cos(t_)) * width * e, copysign(abs(sin(t_)) ** .75, sin(t_)) * len_ * e) for e in AN for t_ in (2 * pi * k / N_ for k in range(N_))]
        hs = [bv.ray_cast(c + w * x + a * y + d * .03, -d, .06)[0] for x, y in xy]; h0 = [(h - c).dot(d) if h else None for h in hs]; ref = h0[0] if h0[0] is not None else max(h for h in h0 if h is not None)
        good = [(x, y, h) for (x, y), h in zip(xy, h0) if h is not None and abs(h - ref) < width * .9]      # the finger skin becomes a smooth curve
        M_ = lambda x, y: [1, x / width, y / len_, (x / width) ** 2, x * y / width / len_, (y / len_) ** 2]
        q_, *_ = np.linalg.lstsq(np.array([M_(x, y) for x, y, _ in good]), np.array([h for _, _, h in good]), rcond=None); alt = lambda x, y: float(np.dot(M_(x, y), q_))
        skin_ = [((POS[v] - c).dot(w), (POS[v] - c).dot(a), (POS[v] - c).dot(d)) for v in ids]      # skin points under the nail: none may poke through
        skin_ = [(x, y, h) for x, y, h in skin_ if (x / width) ** 2 + (y / len_) ** 2 < 1.1 and abs(h - ref) < width * .9]
        rise = max(h - alt(x, y) for x, y, h in good + skin_) + .0004; start = len(pts)
        for k, (x, y) in enumerate(xy):
            pts.append(c + w * x + a * y + d * (alt(x, y) + rise)); gx, gy = (alt(x + 1e-4, y) - alt(x - 1e-4, y)) / 2e-4, (alt(x, y + 1e-4) - alt(x, y - 1e-4)) / 2e-4; nor.append((d - w * gx - a * gy).normalized())
        for x, y in xy[-N_:]: pts.append(c + w * x * 1.03 + a * y * 1.03 + d * (alt(x, y) + rise - .0030)); nor.append((w * x / width + a * y / len_ + d * .6).normalized())      # the edge goes into the skin
        new_list = []
        for k in range(N_):
            q = (k + 1) % N_; new_list.append([start, start + 1 + k, start + 1 + q])
            for r_ in range(len(AN)): x = start + 1 + r_ * N_; new_list.append([x + k, x + N_ + k, x + N_ + q, x + q])
        faces += [f if (pts[new_list[0][1]] - pts[new_list[0][0]]).cross(pts[new_list[0][2]] - pts[new_list[0][0]]).dot(d) > 0 else f[::-1] for f in new_list]
    return pts, nor, [(f, 'fabric+nail') for f in faces]
NAILS = {'hand_L': nails('L', 'Left', 1), 'hand_R': nails('R', 'Right', -1)}
for s in SLOTS:
    name = {'nose': 'smooth', 'eye': 'smooth', 'mouth': 'smooth'}.get(s.split('_')[0], 'default')
    ob, _ = extract(f'{s}__{name}', [s], col_slot(s), NAILS.get(s)); registrar(ob, s, name, True)

X, Y, ZZ = Vector((1, 0, 0)), Vector((0, 1, 0)), Vector((0, 0, 1))
FRONT = Vector((0, -1, 0))
def face(p, depth):
    """Projects (x,z) onto the face surface and moves `depth` forward."""
    h = BVH.ray_cast(Vector((p.x, -1, p.z)), Y)[0]
    return h + FRONT * depth

def skin(ps): return (ps, None, [normal_original(p) for p in ps])          # ring flush with the face, with the face's light
def radius(poly, c, a):
    """Distance from c to polygon (x, z) in direction a."""
    dx, dz = cos(a), sin(a); best = 0
    for (x1, z1), (x2, z2) in zip(poly, poly[1:] + poly[:1]):
        x1 -= c[0]; x2 -= c[0]; z1 -= c[1]; z2 -= c[1]; ex, ez = x2 - x1, z2 - z1; det = dx * ez - dz * ex
        if abs(det) > 1e-12:
            t = (x1 * ez - z1 * ex) / det; u = (x1 * dz - z1 * dx) / det
            if t > 0 and -1e-6 <= u <= 1 + 1e-6: best = max(best, t)
    return best
def to_border(slot, c, ps, ts=(.25, .5, .75)):
    """Rings of skin between the socket border and the outline ps, always over the face."""
    poly = [(POS[v].x, POS[v].z) for v in RING[slot]]; out = []
    for t in ts:
        an_ = []
        for p in ps:
            a = atan2(p.z - c.z, p.x - c.x); d = radius(poly, (c.x, c.z), a); b_ = Vector((c.x + cos(a) * d, 0, c.z + sin(a) * d))
            an_.append(face(b_.lerp(Vector((p.x, 0, p.z)), t), 0))
        out.append(skin(an_))
    return out

# --- nose ---
cn = Vector((EN['nose']['piece'][0], 0, EN['nose']['piece'][1])); M = 32
def an(rx, rz, dz, depth, n=2): return ([face(p, depth) for p in sup(cn + ZZ * dz, rx, rz, n, M, X, ZZ)], None)
def loose(rx, rz, dz, depth, n=2):   # flat ring, off the face
    y = face(cn, 0).y - depth; return ([Vector((p.x, y, p.z)) for p in sup(cn + ZZ * dz, rx, rz, n, M, X, ZZ)], None)
def nose(name, ring_list): loft('nose', name, to_border('nose', cn, ring_list[0][0]) + [skin(ring_list[0][0])] + ring_list[1:], X, ZZ, None, center=cn)
nose('anime', [an(.020, .017, 0, 0), an(.014, .013, -.001, .004), loose(.008, .009, -.004, .013), loose(.004, .005, -.006, .019), loose(.0015, .002, -.0065, .021)])
nose('long_rectangular', [an(.0185, .0185, 0, 0, 5), an(.0150, .0160, 0, .003, 8), loose(.0145, .0155, -.001, .012, 8), loose(.0135, .0145, -.003, .078, 8), loose(.0120, .0130, -.003, .081, 8)])
# ball: starts exactly where the sphere touches the face, with a sharp edge (two normals in the same place)
R = .036; Cb = Vector((cn.x, face(cn, 0).y - .0305, cn.z))
def on_sphere(t, g): return Cb + Vector((R * cos(g) * cos(t), -R * sin(g), R * cos(g) * sin(t)))
def toque(t):
    a, b_ = math.radians(-85), 0.0
    for _ in range(40):
        m = (a + b_) / 2; p = on_sphere(t, m)
        if p.y > face(p, 0).y: a = m
        else: b_ = m
    return b_
TT = [2 * pi * i / M for i in range(M)]; GG = [toque(t) for t in TT]
ball = [([on_sphere(t, g) for t, g in zip(TT, GG)], None)]
for k in range(12):
    ps = [on_sphere(t, g + .0004 + (math.radians(80) - g) * k / 11) for t, g in zip(TT, GG)]
    ball.append((ps, None, [(p - Cb).normalized() for p in ps]))
TP = 'fabric+piece'      # chunk of the piece that accepts its own color
nose('ball', [(x[0], TP, *x[2:]) if k else x for k, x in enumerate(ball)])

# --- expressions (recipe in blender/expressions.json): mouth, eyelids and eyebrow ---
with open(os.path.join(HERE, '..', 'expressions.json'), encoding='utf-8') as f_: EXPR = json.load(f_)
MOUTHS = {**EXPR['speech'], **EXPR['mouth']}
# --- eyes ---
import imported, face_pieces
def imported_face(b):
    r_ = {}
    for v_, rec in PARTS[b]['variants'].items():
        if 'imported' in rec: r_[v_] = d = imported.load(rec['imported']); imported.presets(d, rec); TEXTURES.update(d['images'])
    return r_
IMP = {b: imported_face(b) for b in ('eye', 'mouth')}; LIDS = {(b, v): face_pieces.lids(d) for b, x in IMP.items() for v, d in x.items()}
def shape(kind, t, sx):
    c, s = cos(t), sin(t); cx = c * sx          # cx: + = outer side of the face
    if ('eye', kind) in LIDS: return LIDS['eye', kind].point(t if sx > 0 else pi - t, 1)[0] * sx, LIDS['eye', kind].point(t if sx > 0 else pi - t, 1)[1]
    if kind == 'round': return c * .031, s * .035
    if kind == 'anime': return c * .0325 * (1 - .10 * max(0, -s)), (s * .036 if s > 0 else s * .042)
    if kind == 'almond': return c * .035, (abs(s) ** 1.2) * copysign(.022 if s > 0 else .018, s) + cx * .005
    if kind == 'angry': return c * .033, (s * .032 if s < 0 else s * .014 + cx * .010 * s)
IRIS = {'round': (.021, .023, 0, 0), 'anime': (.023, .031, -.003, 0), 'almond': (.017, .019, .002, 0), 'angry': (.018, .020, -.005, 0), **{v: d['cfg']['face']['iris'] for v, d in IMP['eye'].items()}}      # width, height, up, out
NR = OL['points']      # points per ring: the same as the socket border (rings of quads, as in the study face)
TN = [2 * pi * i / NR for i in range(NR)]
def border_ord(slot, c, rx, rz):
    return sorted((POS[v] for v in RING[slot]), key=lambda p: (atan2((p.z - c.z) / rz, (p.x - c.x) / rx) + .09) % (2 * pi))
def skin_between(bd, xz, ts=(.25, .5, .75), depth=lambda t, j: 0):
    """Rings of skin between the socket border and the outline xz, point by point, over the face."""
    return [skin([face(Vector((b_.x + (x - b_.x) * t, 0, b_.z + (z - b_.z) * t)), depth(t, j)) for j, (b_, (x, z)) in enumerate(zip(bd, xz))]) for t in ts]
def flat(q): return q, None
for L, sx in (('L', 1), ('R', -1)):
    ce = Vector((ox_ * sx + OL['middle'], 0, oz_)); slot = 'eye_' + L; bd = border_ord(slot, ce, *OL['rays'])
    for kind, (rx, rz, dz, dx) in IRIS.items():
        dx *= sx; FREE = face_pieces.mesh(IMP['eye'][kind], imported.mat_name, 'eye', sx) if kind in IMP['eye'] else None
        def pt(x, z, depth): return face(ce + X * x + ZZ * z, depth)
        def target(t):      # where the eyelids meet: near the lower eyelid
            a = abs((t + pi) % (2 * pi) - pi); (xu, zu), (xl, zl) = shape(kind, a, sx), shape(kind, -a, sx)
            zm = shape(kind, -pi / 2, sx)[1] * .86 + shape(kind, pi / 2, sx)[1] * .14; xa = (xu + xl) / 2
            (x0, z0), (x1, z1) = shape(kind, 0, sx), shape(kind, pi, sx); u = (xa - x1) / (x0 - x1) * 2 - 1
            corner_ = (z0 + z1) / 2 + (z0 - z1) / 2 * u      # line between the eye corners
            return xa, corner_ + zm * .62 + (zm * .38) * (1 - u * u)      # soft curve, no tip standing in the corners
        OPENED = {1.07: 0, 1.01: .0012, .97: .0006, .93: -.0060}
        TOP = {1.07: .0014, 1.01: .0026, .97: .0018, .93: -.0030}; BOTTOM = {1.07: 0, 1.01: -.0004, .97: -.0030, .93: -.0050}
        def corner(x):      # height of the line between the eye corners, and where x is on it (-1 inner, 1 outer)
            (x0, z0), (x1, z1) = shape(kind, 0, 1), shape(kind, pi, 1); u = min(max((x * sx - x1) / (x0 - x1) * 2 - 1, -1), 1)
            return (z0 + z1) / 2 + (z0 - z1) / 2 * u, u
        def arc(t, a):      # happy eye: the eyelids meet in an upward arc
            xa = target(t)[0]; zc, u = corner(xa); return xa, zc + shape(kind, pi / 2, sx)[1] * (a[0] + (a[1] - a[0]) * (1 - u * u))
        def xz(scl, close):
            r_ = []
            if isinstance(close, dict) and 'top' not in close and 'arc' not in close: close = False      # only the gaze changes
            if isinstance(close, dict) and 'top' in close:      # lower or higher eyelid, without closing
                for t in TN:
                    x, z = shape(kind, t, sx); zc, u = corner(x); a, b_ = close['top' if sin(t) > 0 else 'bottom']; k_ = a + (b_ - a) * (u + 1) / 2
                    z_ = zc + (z - zc) * k_; r_.append((x * scl, z_ + z * (scl - 1)))
                return r_
            for t in TN:
                x, z = shape(kind, t, sx)
                if close:
                    xa, za = target(t) if close is True else arc(t, close['arc']); s_ = sin(t); r_.append((xa * scl, za + copysign(1, s_) * (scl - 1) * .05 * min(1, abs(s_) * 2)))      # from outside in: the upper one passes in front
                else: r_.append((x * scl, z * scl))
            return r_
        def closed(close): return close is True or bool(close and 'arc' in close)
        def ring_o(scl, close, mat=None):
            def depth(s_):      # at the corners the two eyelids meet gradually
                k_ = min(1, abs(s_) * 1.6); k_ = k_ * k_ * (3 - 2 * k_); m_ = (TOP[scl] + BOTTOM[scl]) / 2
                return m_ + ((TOP if s_ > 0 else BOTTOM)[scl] - m_) * k_
            return ([pt(x, z, depth(sin(t)) if closed(close) else OPENED[scl]) for t, (x, z) in zip(TN, xz(scl, close))], mat)
        def backdrop(scl): return ([pt(x, z, -.0070) for x, z in xz(scl, False)], 'white')
        lim = [(x * .925, z * .925) for x, z in (shape(kind, t, sx) for t in TN)]
        def disc(rx, rz, depth, ox=0, oz=0):      # the eyelid cuts the iris
            an_ = []
            for e in (1, .75, .5, .25):
                ps = []
                for a in (2 * pi * i / 40 for i in range(40)):
                    d = min(1 / math.sqrt((cos(a) / rx) ** 2 + (sin(a) / rz) ** 2), radius(lim, (ox, oz), a)) * e
                    ps.append(pt(ox + cos(a) * d, oz + sin(a) * d, depth))
                an_.append(ps)
            return an_
        def eyelash(close):      # its own band on top of the eyelid; on the closed eye it becomes the line. Starts inside the eye: no gap from the side
            K = 26; rows = [[], [], [], []]
            if isinstance(close, dict) and 'arc' in close:      # follows the arc and touches the skin on both sides: seen from the side it is still a single line
                ar = [arc(pi * (.015 + .97 * k / K), close['arc']) for k in range(K + 1)]; ar = [(x * (1 + .05 * abs(1 - 2 * k / K) ** 3), z) for k, (x, z) in enumerate(ar)]
                for k in range(K + 1):
                    (xa, za), (x0, z0), (x1, z1) = ar[k], ar[max(k - 1, 0)], ar[min(k + 1, K)]; d_ = math.hypot(x1 - x0, z1 - z0); nx, nz = (z1 - z0) / d_, -(x1 - x0) / d_
                    if nz < 0: nx, nz = -nx, -nz
                    g = .5 + .5 * max(0, sin(pi * k / K)) ** .6
                    for r_, (h, p_) in enumerate(((-.0037, 0), (-.0036, .0006), (-.0002, .0046), (.0030, .0012))): rows[r_].append(pt(xa + nx * h * g, za + nz * h * g, p_))
                return [(rows, 'eyelash')]
            for k in range(K + 1):
                t = pi * (.004 + .992 * k / K); g = sin(t) ** .5; c_ = cos(t) * sx; x, z = shape(kind, t, sx); xa, za = target(t)
                down = 0
                if isinstance(close, dict) and 'top' in close: zc, u = corner(x); a, b_ = close['top']; down = (z - zc) * (a + (b_ - a) * (u + 1) / 2 - 1)      # the eyelash thickness does not change
                thin = sin(t) ** .75; wing = math.exp(-((math.acos(max(-1, min(1, c_))) / pi - .13) / .075) ** 2)      # thin tips and a little wing in the outer corner
                for r_, (e0, dz_, p0, p1, w_) in enumerate(((1 - .07 * min(1, thin * 2.5), -.0018, -.0052, .0012, 0), (1 - .045 * min(1, thin * 2), -.0016, .0024, .0034, 0), (1.012 + .028 * thin, .0002, .0044, .0052, .4), (1.02 + (.10 + .05 * max(0, c_)) * thin, .0024 + .0010 * max(0, c_), .0016, .0026, 1))):
                    rows[r_].append(pt(xa * (1 + .035 * abs(cos(t)) ** 3), za + dz_ * (.35 + .65 * g), p1) if closed(close) else pt(x * e0 + sx * .0036 * wing * w_, z * e0 + down + .0014 * wing * w_, .0010 + (p0 - .0010) * min(1, thin * 1.6)))      # the tips rest on the skin
            return [(rows, 'eyelash')]
        def form(close):      # the imported mesh: each point goes with the eyelid it is closer to
            r_ = []
            for p_ in FREE[0]:
                q_ = LIDS['eye', kind]; xc = min(max(p_.x * sx, q_.x0), q_.x1); a = math.acos(min(max((xc - q_.c) / q_.h, -1), 1)); zu, zl = q_.edges(xc); f_ = min(max((p_.z - zl) / max(zu - zl, 1e-4), 0), 1); du = dl = 0; y_ = p_.y
                if closed(close): za = (target(a if sx > 0 else pi - a) if close is True else arc(a if sx > 0 else pi - a, close['arc']))[1]; du, dl = za - zu, za - zl - min(p_.z - zl, 0) * .6; y_ = max(y_, .0012) + .0022 * f_      # the lower eyelash gets thinner
                elif isinstance(close, dict) and 'top' in close: zc, u = corner(p_.x); (a0, a1), (b0, b1) = close['top'], close['bottom']; k_ = (u + 1) / 2; du, dl = (zu - zc) * (a0 + (a1 - a0) * k_ - 1), (zl - zc) * (b0 + (b1 - b0) * k_ - 1)
                r_.append(pt(p_.x, p_.z + dl + (du - dl) * f_, y_))
            return r_
        def shadow(close):      # the eyelid casts a shadow on the eye white
            K = 18; rows = []
            for e0_ in (.93, .80, .66):
                r_ = []
                for k in range(K + 1):
                    t = pi * (.02 + .96 * k / K); x, z = shape(kind, t, sx); down = 0; e_ = .93 - (.93 - e0_) * min(1, sin(t) * 1.15) ** 1.5      # thin tips
                    if isinstance(close, dict) and 'top' in close: zc, u = corner(x); a, b_ = close['top']; down = (z - zc) * (a + (b_ - a) * (u + 1) / 2 - 1)
                    r_.append(pt(x * e_, z * e_ + down, -.0055 - .0010 * min(1, (.93 - e_) / .13)))      # follows the white background, just in front
                rows.append(r_)
            return [(rows, 'eye_shadow')]
        def fold(close):      # little eyelid line, above the eyelash
            K = 14; rows = [[], []]
            for k in range(K + 1):
                t = pi * (.20 + .60 * k / K); x, z = shape(kind, t, sx); down = 0; f_ = .08 + .92 * max(0, sin(pi * k / K)) ** .7
                if closed(close): xa, za = target(t) if close is True else arc(t, close['arc']); down = (za - z) * (.30 if close is True else .2)
                elif isinstance(close, dict) and 'top' in close: zc, u = corner(x); a, b_ = close['top']; down = (z - zc) * (a + (b_ - a) * (u + 1) / 2 - 1) * .7
                for r_, h in enumerate((-.0005, .0005)): rows[r_].append(pt(x * 1.02, z + .0086 + down + h * f_, .0011))
            return [(rows, 'eyelash')]
        def eye(close):
            xf = [(ce.x + x, ce.z + z) for x, z in xz(1.07, close)]
            ps = skin_between(bd, xf, depth=lambda t, j: (.0014 * t * max(0, sin(TN[j])) if closed(close) else 0))
            ki = close.get('iris', 1) if isinstance(close, dict) else 1
            gx, gz = close.get('gaze', (0, 0)) if isinstance(close, dict) else (0, 0); gx *= shape(kind, 0, 1)[0] - .005 if kind == 'almond' else shape(kind, 0, 1)[0]; gx += dx; gz *= shape(kind, pi / 2, 1)[1]; cz_ = dz + gz; a_, b_ = rx * ki, rz * ki
            def place(q): return min(max((q.x - ce.x - dx + rx) / (2 * rx), 0), 1), min(max((q.z - ce.z - (dz - rz)) / (2 * rz), 0), 1)      # 0 to 1 inside the iris
            return (ps + [skin(ring_o(1.07, close)[0]), ring_o(1.01, close), ring_o(.97, close), ring_o(.93, close, 'eyelash'), backdrop(.80)],
                    [(disc(a_, b_, -.0050, gx, cz_), 'iris', place),
                     (disc(a_ * .30, b_ * .27, -.0034, gx - a_ * .36, cz_ + b_ * .42), 'reflection'), (disc(a_ * .14, b_ * .12, -.0034, gx + a_ * .40, cz_ - b_ * .44), 'reflection')], (eyelash(close) if not (FREE and FREE[1]) else []) + shadow(close) + fold(close), *([form(close)] if FREE and FREE[1] else []))
        an_a, ex_a, ti_a, *fr_a = eye(False)
        end_o = lambda q: (pt(q.x - ce.x, q.z - ce.z, -.0070), None)
        loft(slot, kind, an_a, X, ZZ, None, center=ce, extra=ex_a, strips=ti_a, grade=end_o, free=(fr_a[0], FREE[1], FREE[2]) if fr_a else None, keys={'blink_' + L: eye(True), **{f'{n_}_{L}': eye(x_) for n_, x_ in EXPR['eye'].items()}, **{n_: eye(x_) for n_, x_ in EXPR['gaze'].items()}})

# --- mouth ---
KB = EN['mouth']; cb = Vector((KB['piece'][0], 0, KB['piece'][1])); bdb = border_ord('mouth', Vector((KB['cut'][0], 0, KB['cut'][1])), *KB['rays'])
def f_mouth(kind, t):
    c, s = cos(t), sin(t)
    if ('mouth', kind) in LIDS: return LIDS['mouth', kind].point(t)
    return {'neutral': (c * .024, s * .0022), 'smile': (c * .040, s * (.0030 if s > 0 else .0150) + c * c * .0035), 'open_O': (c * .0135, s * .0145)}[kind]
for kind in ('neutral', 'smile', 'open_O', *IMP['mouth']):
    FREE = face_pieces.mesh(IMP['mouth'][kind], imported.mat_name, 'mouth', 1) if kind in IMP['mouth'] else None; LIPS = face_pieces.follow(lambda t: f_mouth(kind, t), FREE[0]) if FREE and FREE[1] else None
    HD = {'neutral': -.002, 'smile': .0048, 'open_O': .0035}.get(kind) or (.0042 if max(u - d for _, u, d in IMP['mouth'][kind]['cfg']['face']['outline']) > .008 else -.002)
    def outline_at(key, t):
        if key is None: return f_mouth(kind, t)
        b_ = MOUTHS[key]; w_, up_, dn_ = b_['wide'], b_['rise'], b_['down']; high = .0025 if kind == 'smile' and 'curve' not in b_ else 0
        return cos(t) * w_, sin(t) * (up_ if sin(t) > 0 else dn_) + cos(t) ** 2 * (high + b_.get('curve', 0)) + b_.get('height', 0)
    def outline(key): return [outline_at(key, t) for t in TN]
    def pb(x, z, depth): return face(cb + X * x + ZZ * z, depth)
    def mouth(key):
        ct = outline(key)
        outside_ = [(x * 1.08, z + sin(t) * .0030) for t, (x, z) in zip(TN, ct)]
        ps = skin_between(bdb, [(cb.x + x, cb.z + z) for x, z in outside_])
        hd = HD if key is None else MOUTHS[key]['teeth']; b_ = MOUTHS.get(key, {}); al_, cv_ = b_.get('height', 0), b_.get('curve', 0)
        def inside(x, z, e, t): return x * e, (z - al_) * e + al_ + cv_ * cos(t) ** 2 * (e * e - e)      # shrinks following the mouth curve
        wd = max(x for x, _ in ct) * .93; top_ = sorted((x, z) for tt_, (x, z) in zip(TN, ct) if sin(tt_) > -1e-6)
        def lip(x): return float(np.interp(x, [q for q, _ in top_], [q for _, q in top_]))
        # on the inner side of the upper lip; the three lines never cross, even when hidden
        teeth = [[pb(wd * u, lip(wd * u) + .0060 - (.0060 + (hd + .0015) * (1 - u * u) ** .6 - .0015) * k_, -.0062 - .0012 * u * u) for u in (-1 + k / 6 for k in range(13))] for k_ in (0, .5, 1)]
        tongue = [[pb(cos(a) * .0150 * e, -.0145 + sin(a) * .0070 * e, -.0098 + .0030 * (1 - e * e)) for a in (2 * pi * i / 20 for i in range(20))] for e in (1, .75, .5, .25)]
        return (ps + [skin([pb(x, z, 0) for x, z in outside_]), ([pb(x, z, .0010) for x, z in ct], None), ([pb(*inside(x, z, .95, t), -.0040) for t, (x, z) in zip(TN, ct)], 'mouth_inside'), ([pb(*inside(x, z, .90, t), -.0120) for t, (x, z) in zip(TN, ct)], 'mouth_inside')],
                [(tongue, 'tongue')], [(teeth, 'tooth')], *([[pb(x, z, p_.y) for (x, z), p_ in zip(LIPS(lambda t: outline_at(key, t)), FREE[0])]] if LIPS else []))
    an_a, ex_a, ti_a, *fr_a = mouth(None)
    loft('mouth', kind, an_a, X, ZZ, None, center=cb, extra=ex_a, strips=ti_a, grade=flat, free=(fr_a[0], FREE[1], FREE[2]) if fr_a else None, keys={k: mouth(k) for k in MOUTHS})

# --- ears ---
for L, sx, s in (('L', 1, 'Left'), ('R', -1, 'Right')):
    b = RING['ear_' + L]; c = sum((POS[v] for v in b), Vector()) / len(b); n = EAR[s][1]
    up = (ZZ - n * ZZ.dot(n)).normalized(); fr = n.cross(up).normalized()
    ru = max(abs((POS[v] - c).dot(up)) for v in b); rf = max(abs((POS[v] - c).dot(fr)) for v in b)
    rear = (Y - n * Y.dot(n)).normalized()
    # rings one to one with the border; the angles become equal going in
    a_ = lambda p: (atan2((p - c).dot(up), (p - c).dot(fr)) + .12) % (2 * pi) - .12
    sq = sorted((POS[v] for v in b), key=a_); NB = len(sq); assert abs(a_(sq[0])) < .12
    tt = [(atan2((q - c).dot(up) / ru, (q - c).dot(fr) / rf) + .12) % (2 * pi) - .12 for q in sq]
    phase = sum(x - 2 * pi * i_ / NB for i_, x in enumerate(tt)) / NB
    def angs(e): return [x + (phase + 2 * pi * i_ / NB - x) * e for i_, x in enumerate(tt)]
    # no ear: thin plate that passes through the border and continues the head's curve around it
    el_ = lambda p: math.hypot((p - c).dot(fr) / rf, (p - c).dot(up) / ru)
    back_to = [p for p in POS.values() if 1.02 < el_(p) < 1.7 and p.x * sx > .05 and abs((p - c).dot(n)) < .05]
    D_ = sq + back_to; yz = np.array([[q.y, q.z] for q in D_]); nd = len(D_)
    phi = lambda r2: np.where(r2 > 1e-16, r2 * np.log(np.maximum(r2, 1e-16)), 0) / 2
    A_ = np.zeros((nd + 3, nd + 3)); A_[:nd, :nd] = phi(((yz[:, None] - yz[None]) ** 2).sum(-1))
    A_[range(len(sq), nd), range(len(sq), nd)] += 2e-4      # around it only guides; on the border it is exact
    A_[:nd, nd] = A_[nd, :nd] = 1; A_[:nd, nd + 1:] = yz; A_[nd + 1:, :nd] = yz.T
    W_ = np.linalg.solve(A_, np.array([q.x * sx for q in D_] + [0, 0, 0]))
    def smooth_f_(y, z): return float(phi(((yz - [y, z]) ** 2).sum(-1)) @ W_[:nd] + W_[nd] + W_[nd + 1] * y + W_[nd + 2] * z)
    print('PLATE', L, 'points around', len(back_to), 'error on the border', max(abs(smooth_f_(q.y, q.z) - q.x * sx) for q in sq))
    def smooth_p(q):
        h_ = 1e-4
        return Vector((smooth_f_(q.y, q.z) * sx, q.y, q.z)), Vector((sx, -(smooth_f_(q.y + h_, q.z) - smooth_f_(q.y - h_, q.z)) / (2 * h_), -(smooth_f_(q.y, q.z + h_) - smooth_f_(q.y, q.z - h_)) / (2 * h_))).normalized()
    def smooth_(e):
        pn = [smooth_p(c + (fr * cos(x) * rf + up * sin(x) * ru) * e) for x in angs(1)]
        return ([x for x, _ in pn], None, [y for _, y in pn])
    loft('ear_' + L, 'no_ear', [smooth_(.84), smooth_(.68)], fr, up, None, center=c, grade=smooth_p)
    # default ear: the points on the head (not on the flap) get the light of the smooth head
    op = bpy.data.objects[f'ear_{L}__default']; mo = op.data; key = {tuple(POS[v]) for v in b}
    ns = {}
    for l_, c_n in zip(mo.loops, mo.corner_normals): ns[l_.vertex_index] = c_n.vector.copy()
    change = 0
    for v in mo.vertices:
        if tuple(v.co) in key: continue
        q_, nl = smooth_p(v.co); dist_ = abs(v.co.x - q_.x); k_ = max(0, 1 - dist_ / .006)
        if k_ > 0 and el_(v.co) > .45: ns[v.index] = ns[v.index].lerp(nl, k_).normalized(); change += 1
    mo.normals_split_custom_set_from_vertices([ns[i] for i in range(len(mo.vertices))]); print('EAR LIGHT', L, 'points adjusted', change)
    def an_e(d, rise, behind, eu, ef): return ([c + n * d + up * (rise + sin(x) * ru * eu) + rear * behind + fr * (cos(x) * rf * ef) for x in angs(1)], None)
    def dome(ult, axis, alt):      # rounded cap
        o_ = sum(ult[0], Vector()) / NB; rm = max((x - o_).length for x in ult[0])
        return lambda q: (q + axis.normalized() * alt * max(0, 1 - ((q - o_).length / rm) ** 2), None)
    ae = [an_e(.010, .002, .004, .92, .80), an_e(.030, .012, .014, .68, .55), an_e(.055, .026, .028, .42, .35), an_e(.078, .040, .040, .16, .16)]
    loft('ear_' + L, 'elf', ae, fr, up, None, center=c, grade=dome(ae[-1], n * .023 + up * .014 + rear * .012, .009))
    ar_ = [an_e(.004, 0, 0, .75, 1.0), an_e(.012, 0, 0, .75, 1.0), an_e(.013, 0, 0, 1.0, 1.3), an_e(.024, 0, 0, 1.0, 1.3), an_e(.025, 0, 0, .45, .6), an_e(.050, 0, 0, .25, .3)]
    ar_ = [(ps_, TP if k else None) for k, (ps_, _) in enumerate(ar_)]
    loft('ear_' + L, 'robot', ar_, fr, up, None, center=c, grade=dome(ar_[-1], n, .009))
    # --- hands ---
    slot = 'hand_' + L; b = RING[slot]; c = sum((POS[v] for v in b), Vector()) / len(b)
    e = PL[s]['wrist'][1]; u = (Y - e * Y.dot(e)).normalized(); w = e.cross(u).normalized(); r = sum((POS[v] - c).length for v in b) / len(b)
    peak = max((POS[v] - c).dot(e) for v in b)
    def an_m(d, rr, off=0): return (sup(c + e * (d + peak) + w * off, rr, rr, 2, 20, u, w), None)
    R = .036; ball = [an_m(.006, r * .95)]
    for g in (-50, -25, 0, 25, 50, 72): ball.append(an_m(.036 + R * sin(math.radians(g)), R * cos(math.radians(g))))
    ball = [(ps_, TP if k else None) for k, (ps_, _) in enumerate(ball)]
    loft(slot, 'ball', ball, u, w, s + 'Hand', center=c)
    hook = [an_m(.005, r * 1.15), an_m(.018, r * 1.15), an_m(.020, r * .45)]
    for i in range(9):                                # hook curve: slightly more than half a turn
        a = math.radians(i * 26); rc = .022; axis = -w if (-w).dot(X * sx) < 0 else w
        cen = c + e * (.030 + peak + rc * sin(a)) + axis * (rc * (1 - cos(a))); tang = (e * cos(a) + axis * sin(a)).normalized()
        w2 = u.cross(tang).normalized(); w2 = w2 if w2.dot(w * cos(a) - e * 0) > 0 or i > 3 else -w2
        rr = r * .42 * (1 - i / 10)
        ex = (axis * cos(a) - e * sin(a)).normalized() * (1 if axis.dot(w) > 0 else -1)
        hook.append((sup(cen, rr, rr, 2, 20, u, ex), None))
    hook = [(ps_, TP if k > 1 else None) for k, (ps_, _) in enumerate(hook)]
    loft(slot, 'hook', hook, u, w, s + 'Hand', center=c)
    def big(p, c=c, e=e):
        k = min(max((p - c).dot(e) / .03, 0), 1); k = k * k * (3 - 2 * k); return c + (p - c) * (1 + .55 * k)
    deformed(slot, 'big', big)
    # --- pes ---
    slot = 'foot_' + L; b = RING[slot]; c = sum((POS[v] for v in b), Vector()) / len(b)
    zmin = min(POS[v].z for v in b); fz = min(zmin / .075, 1)
    def an_p(z, rx, ry, dy=0, n=2): return (sup(Vector((c.x + .002 * sx, c.y + dy, z * fz)), rx, ry, n, 28, X, Y), None)
    with_color = lambda an_: [(ps_, TP if k else None) for k, (ps_, _) in enumerate(an_)]
    loft(slot, 'hoof', with_color([an_p(.066, .033, .034), an_p(.052, .041, .042), an_p(.045, .036, .037), an_p(.004, .047, .050, -.006), an_p(.0, .044, .047, -.006)]), X, Y, s + 'Foot', center=c)
    loft(slot, 'block', with_color([an_p(.068, .036, .038, 0, 3), an_p(.058, .043, .050, -.012, 5), an_p(.050, .047, .068, -.026, 7), an_p(.006, .049, .072, -.028, 7), an_p(.0, .046, .069, -.028, 7)]), X, Y, s + 'Foot', center=c)
    def bigfoot(p, c=c, zmin=zmin):
        k = min(max((zmin - p.z) / .03, 0), 1); k = k * k * (3 - 2 * k)
        return Vector((c.x + (p.x - c.x) * (1 + .35 * k), c.y + (p.y - c.y) * (1 + .6 * k), p.z))
    deformed(slot, 'big', bigfoot)

# imported pieces that are sewn to the body
import imported
CAB_ = [POS[v] for vs, _ in FACES['head'] for v in vs]
def near(p): h_, n_, *_ = BVH.find_nearest(p); return h_, n_
CTX = dict(bm=bm, head=head, normal=normal_original, push_away=lambda c_: DEFAULTS['layers'][str(c_)], G=G, body=K['name'], near=near, radius=lambda p: BVH.ray_cast(p, Y)[0], textures=TEXTURES, head_box=(Vector([min(p[i] for p in CAB_) for i in range(3)]), Vector([max(p[i] for p in CAB_) for i in range(3)])))
for b_, p_ in PARTS.items():
    if p_.get('kind') == 'clothing' or b_ in ('eye', 'mouth'): continue      # eye and mouth: above, with the factory ones
    for var_, rec in p_['variants'].items():
        if 'imported' not in rec: continue
        for slot_ in ([b_ + '_L', b_ + '_R'] if p_.get('sides') else [b_]):
            an_ = RING[slot_]; pts_, faces_, uvs_, weights_, nor_ = imported.socket(CTX, slot_, rec, an_, POS, [WEIGHT[v] for v in an_], lambda p: WEIGHT[kd.find(p)[1]], [NORMAL[v] for v in an_])
            ob = object_(f'{slot_}__{var_}', pts_, faces_, None, weights_, nor_, col_slot(slot_), uvs_); registrar(ob, slot_, var_, False); print('IMPORTED', ob.name, 'v', len(pts_))

# ---------- 3b. clothes, hair and eyebrow (recipes in blender/parts) ----------
import clothes, hairs, eyebrows
CLOTHES_P = {b: p for b, p in PARTS.items() if p.get('kind') == 'clothing'}; SB = dict(EXPR['eyebrow'], **{k: PARTS['eyebrow'][k] for k in ('height', 'variants')})
with open(os.path.join(HERE, '..', 'hairstyles.json'), encoding='utf-8') as f_: bpy.context.scene['hairstyles'] = f_.read()
def of_sides(n): return [n + '_L', n + '_R']
CONTROLS = ['blink_L', 'blink_R'] + list(EXPR['speech']) + list(EXPR['mouth']) + list(EXPR['gaze']) + [x for n in list(EXPR['eye']) + list(SB['keys']) for x in of_sides(n)]
PRESETS = {}      # in the preset recipes, "eye_happy" applies to both sides
for n_, x_ in EXPR['presets'].items():
    PRESETS[n_] = {}
    for k, v in x_.items():
        for c_ in ([k] if k in CONTROLS else of_sides(k)):
            assert c_ in CONTROLS, (n_, k)
            if v: PRESETS[n_][c_] = v
bpy.context.scene['expressions'] = json.dumps(dict(controls=CONTROLS, speech=list(EXPR['speech']), presets=PRESETS))
CLS = sorted(set(cl.values())); layer_cl = bm.faces.layers.int.new('class_')
for i_, f in enumerate(bm.faces): f[layer_cl] = CLS.index(FINAL_CLASS[i_])
SPRINGS, COVERED = {}, {}; C_CLOTHES = collection('Clothes'); CTX['names'] = CLS
BVH_T = BVHTree.FromPolygons([v.co.copy() for v in bm.verts], [[v.index for v in f.verts] for f in bm.faces if not CLS[f[layer_cl]].startswith(('arm_', 'forearm_', 'hand_'))])
def near_without_arms(p): h_, n_, *_ = BVH_T.find_nearest(p); return h_, n_
CTX['near_without_arms'] = near_without_arms
TORSO_G = {i for n, i in G.items() if n.startswith('Spine')}; SOFT_G = {i for n, i in G.items() if soft.is_soft(n)}
def soft_at(p):      # how much of the torso's weight goes to the soft bones in the skin near here; nothing far from the skin
    near_ = kd.find_n(p, 4) if SOFT_G else []; t = sum(1 / (d + 1e-6) for _, _, d in near_); r = {}
    for _, i, d in near_:
        w = WEIGHT[i]; has = sum(x for g, x in w.items() if g in TORSO_G or g in SOFT_G)
        for g, x in w.items():
            if g in SOFT_G: r[g] = r.get(g, 0) + x / has / (d + 1e-6) / t * max(0, 1 - max(d - .02, 0) / .03)
    return r
CTX['soft_at'] = soft_at
def one_side_only(sx, pts, faces, weights, uvs, keys):
    """Half of the piece: the faces on the left side (sx 1) or right (-1). A key that does not move that side is left out."""
    fs = [(f, u) for f, u in zip(faces, uvs) if sum(pts[i].x for i in f[0]) * sx > 0]; ids = sorted({i for (f, _), _ in fs for i in f}); ix = {i: k for k, i in enumerate(ids)}
    ch = {n: [ps[i] for i in ids] for n, ps in keys.items() if any((ps[i] - pts[i]).length > 1e-7 for i in ids)}
    return [pts[i] for i in ids], [([ix[i] for i in f], m) for (f, m), _ in fs], [weights[i] for i in ids], [u for _, u in fs], ch
for b_, R_ in CLOTHES_P.items():
    for var_, rec in R_['variants'].items():
        ch_sb = {}
        if b_ == 'eyebrow' and 'imported' in rec: pts_, faces_, weights_, uvs_, ch_sb = imported.eyebrow(CTX, rec, face, {L: imported.middle([POS[v] for v in RING['eye_' + L]]) for L in 'LR'}, SB['keys']); spring_, cob_ = None, set()
        elif b_ == 'eyebrow': pts_, faces_, weights_, uvs_, ch_sb = eyebrows.make(face, lambda p: WEIGHT[kd.find(p)[1]], {'L': (ox_ + OL['middle'], oz_), 'R': (-ox_ + OL['middle'], oz_)}, SB, rec); spring_, cob_ = None, set()
        else: pts_, faces_, weights_, uvs_, spring_, cob_ = (imported if 'imported' in rec else hairs if b_.startswith('hair-') else clothes).make(CTX, b_, var_, rec); COVERED[f'{b_}__{var_}'] = cob_
        assert not (R_.get('sides') and (spring_ or cob_ or rec.get('covers'))), f'{b_}: a piece with sides cannot have springs nor hide skin'
        # a piece may have groups with different sway: each becomes an entry
        ms_ = spring_ if isinstance(spring_, list) else [spring_] if spring_ else []
        for i_, m_ in enumerate(ms_): SPRINGS[f'{b_}__{var_}' + (f'#{i_}' if i_ else '')] = m_
        if ms_: USED[b_, var_].add('*spring')
        for slot_, sx_ in (((b_ + '_L', 1), (b_ + '_R', -1)) if R_.get('sides') else ((b_, 0),)):
            data = one_side_only(sx_, pts_, faces_, weights_, uvs_, ch_sb) if sx_ else (pts_, faces_, weights_, uvs_, ch_sb)
            ob = object_(f'{slot_}__{var_}', data[0], data[1], None, data[2], {}, C_CLOTHES, data[3])
            for n_, ps_ in data[4].items():
                if not me_keys(ob): ob.shape_key_add(name='Basis', from_mix=False)
                ob.shape_key_add(name=n_, from_mix=False).data.foreach_set('co', [x for p in ps_ for x in p])
            ob['slot'] = slot_; ob['clothing'] = b_; ob['variant'] = var_; ob['active'] = var_ == R_['default']; ob['covers'] = ','.join(rec.get('covers', [])); ob.hide_viewport = ob.hide_render = not ob['active']
            print('CLOTHING', ob.name, 'v', len(data[0]), 'f', len(data[1]))
# what each piece lets you change: only the fields it can use
def uses(b, v): return lambda d: '*spring' in USED[b, v] if d['channel'] == 'motion' else bool((set(parts.materials(d)) | {m for m, x in parts.paint(PARTS[b]).items() if d['id'] in x and not (m == 'fabric' and 'imported' in PARTS[b]['variants'][v])}) & USED[b, v])      # an imported piece has no place for the fabric's pattern
INFO = {}
for b_, p_ in PARTS.items():
    INFO[b_] = {k: p_.get(k, x) for k, x in (('name', b_), ('tab', ''), ('order', 0), ('sides', False), ('default', ''))} | dict(clothing=p_.get('kind') == 'clothing', optional=p_.get('optional', False), variants={})
    for v_, r_ in p_['variants'].items():
        cs_ = parts.fields(DEFAULTS, p_, v_, uses(b_, v_))
        for d in cs_: d['targets'] = [m for m in parts.materials(d) if m in USED[b_, v_]]; d.pop('material', None); d.update(channel='paint', targets=[m for m, x in parts.paint(p_).items() if d['id'] in x]) if not d['targets'] and d['channel'] == 'color' else None; d['palette'] = bool(d['targets']) and d['targets'][0] in CELLS[b_]
        leftover_ = USED[b_, v_] - {m for d in cs_ for m in d['targets']} - {'*spring'}; assert not leftover_, f'{b_} {v_}: no field to paint {leftover_}'
        INFO[b_]['variants'][v_] = dict(name=r_.get('name', ''), covers=r_.get('covers', []), fields=cs_, **({'fits': r_['fits']} if 'fits' in r_ else {}))
    objs = {(o['slot'], o['variant']) for o in bpy.data.objects if 'slot' in o and o['slot'].split('_')[0] == b_}; slots_ = [b_ + '_L', b_ + '_R'] if p_.get('sides') else [b_]
    assert objs == {(s, v) for s in slots_ for v in p_['variants']}, (b_, objs ^ {(s, v) for s in slots_ for v in p_['variants']})
bpy.context.scene['parts'] = json.dumps(INFO, ensure_ascii=False); bpy.context.scene['palettes'] = json.dumps({b: dict(side=SIDE_P[b], cells=c, paints=PARTS[b].get('paints', {})) for b, c in CELLS.items()})
for b_, p_ in PARTS.items():
    for m_, x_ in parts.paint(p_).items(): assert x_ <= {d['id'] for v_ in p_['variants'] for d in parts.fields(DEFAULTS, p_, v_)}, (b_, m_, 'painting uses a field that does not exist')
for x_, ns_ in DEFAULTS['drawings'].items():
    for n_ in ns_: im_ = bpy.data.images.load(os.path.join(HERE, '..', 'drawings', x_, n_ + '.png')); im_.name = f'drawing_{x_}_{n_}'; im_.pack(); im_.use_fake_user = True
print('PALETTES', {b: len(c) for b, c in CELLS.items()}, 'FIELDS', {b: max(len(v['fields']) for v in i['variants'].values()) for b, i in INFO.items()})

# "covers" map on the body mesh: each face stores, as a number, which clothes hide it (1 = the first in the list, 2 = the second, 4 = the third...)
MASK = [n for n in COVERED if COVERED[n]]; uv_c = body.data.uv_layers.new(name='covers', do_init=False); ch_ = [clothes.key(v.co) for v in body.data.vertices]
for p_ in body.data.polygons:
    k_ = sum(1 << i for i, n in enumerate(MASK) if all(ch_[v] in COVERED[n] for v in p_.vertices))
    for l_ in p_.loop_indices: uv_c.data[l_].uv = (k_, 1 + body.data.loops[l_].vertex_index)      # the second number is the point (from 1 up): standalone pieces use it to say what they hide
for n_ in MASK: bpy.data.objects[n_]['skin'] = [p_.index for p_ in body.data.polygons if all(ch_[v] in COVERED[n_] for v in p_.vertices)]
body.data.uv_layers.active_index = 0
assert len(MASK) <= 24, 'the covers map only holds 24 clothes'
print('MASK', {n: sum(1 for p_ in body.data.polygons if int(uv_c.data[p_.loop_start].uv[0]) >> i & 1) for i, n in enumerate(MASK)}, 'from', len(body.data.polygons))
bpy.context.scene['mask'] = ','.join(MASK)

# ---------- 4. test animation ----------
bpy.context.scene.render.fps = 24; sc = bpy.context.scene; sc.frame_start, sc.frame_end = 1, 60
def rotate(bone, axis, degrees, frame):
    pb = arm.pose.bones['mixamorig:' + bone]; pb.rotation_mode = 'QUATERNION'
    Rm = (arm.matrix_world @ pb.bone.matrix_local).to_quaternion()
    pb.rotation_quaternion = Rm.inverted() @ Quaternion(axis, math.radians(degrees)) @ Rm
    pb.keyframe_insert('rotation_quaternion', frame=frame)
for q, a in ((1, 0), (16, 1), (31, 0), (46, -1), (60, 0)):
    for s, sx in SIDES.items():
        k = a * sx
        rotate(s + 'UpLeg', X, 30 * k, q); rotate(s + 'Leg', X, 45 * max(0, -k), q); rotate(s + 'Foot', X, 30 * k, q)
        rotate(s + 'Arm', Y, -35 * sx * abs(a), q); rotate(s + 'ForeArm', X, -45 * abs(a), q); rotate(s + 'Hand', Y, -45 * sx * a, q)
    rotate('Head', ZZ, 25 * a, q); rotate('Spine1', ZZ, -12 * a, q)
if arm.animation_data and arm.animation_data.action: arm.animation_data.action.name = 'joints_test'

# face: the controls live on an empty object; any piece's shape keys follow by driver
face_ob = bpy.data.objects.new('Face', None); bpy.context.scene.collection.objects.link(face_ob); face_ob.empty_display_size = .05; face_ob.hide_viewport = True
CTRL = CONTROLS
for k in CTRL:
    face_ob[k] = 0.0; face_ob.id_properties_ui(k).update(min=0, max=1, soft_min=0, soft_max=1)
def face_pose(q, **v):
    for k in CTRL:
        if k in v: face_ob[k] = float(v[k]); face_ob.keyframe_insert(f'["{k}"]', frame=q)
for q, v in ((1, 0), (6, 0), (8, 1), (9, 1), (12, 0), (38, 0), (40, 1), (41, 1), (44, 0), (60, 0)): face_pose(q, blink_L=v, blink_R=v)
for q, f_ in ((1, None), (14, 'mouth_closed'), (18, 'mouth_A'), (23, 'mouth_E'), (28, 'mouth_I'), (33, 'mouth_O'), (38, 'mouth_U'), (43, 'mouth_A'), (47, 'mouth_closed'), (51, 'mouth_O'), (56, None), (60, None)):
    face_pose(q, **{k: (1 if k == f_ else 0) for k in EXPR['speech']})
face_ob.animation_data.action.name = 'face_test'; face_ob.animation_data.action.use_fake_user = True
for q in (16, 46):     # the knee must point forward (-Y) and the elbow back (+Y)
    sc.frame_set(q)
    for s in SIDES:
        h = lambda n: arm.matrix_world @ arm.pose.bones['mixamorig:' + s + n].head
        j = h('Leg') - (h('UpLeg') + h('Foot')) / 2; c_ = h('ForeArm') - (h('Arm') + h('Hand')) / 2
        print('FOLD', q, s, f'knee_y={j.y:.4f} elbow_y={c_.y:.4f}')
# ---------- 5. check the seams on every frame and every piece ----------
pieces = [o for o in bpy.data.objects if 'slot' in o and 'clothing' not in o]; state = {o: o.hide_viewport for o in pieces}
for o in pieces: o.hide_viewport = False
worst = defaultdict(float); dn = defaultdict(float)
nref = [c.vector.copy() for c in body.data.corner_normals]
n_body = {}
for l, n in zip(body.data.loops, nref): n_body.setdefault(l.vertex_index, n)
for o in pieces:
    for l, cn_ in zip(o.data.loops, o.data.corner_normals):
        p = o.data.vertices[l.vertex_index].co
        for v in RING[o['slot']]:
            if (POS[v] - p).length < 1e-6:
                dn[o.name] = max(dn[o.name], math.degrees(cn_.vector.angle(n_body[body_map[v]], 0)))
for q in range(1, 61):
    sc.frame_set(q); dg = bpy.context.evaluated_depsgraph_get()
    ce_ = body.evaluated_get(dg).data.vertices
    for o in pieces:
        ev = o.evaluated_get(dg).data.vertices
        if o.name not in n_body:
            n_body[o.name] = [(body_map[v], min(o.data.vertices, key=lambda t: (t.co - POS[v]).length).index) for v in RING[o['slot']]]
        for a, b_ in n_body[o.name]: worst[o.name] = max(worst[o.name], (ce_[a].co - ev[b_].co).length)
for o, h in state.items(): o.hide_viewport = h
sc.frame_set(1)
print(f'SEAMS pieces={len(pieces)} largest_slit={max(worst.values()):.8f} largest_normal_diff={max(dn.values()):.3f} degrees')
for n in sorted(worst): print('  PIECE', n, f'slit={worst[n]:.8f}', f'normal={dn[n]:.3f}', 'v', len(bpy.data.objects[n].data.vertices))

# ---------- 6. mark the borders on the mesh, by name, and save ----------
# border_<socket>: whoever makes a new piece knows which vertices must match. No vertex numbers in any file.
for o in [body] + pieces:
    for s in SLOTS: o.vertex_groups.new(name='border_' + s)       # same order on all: merging uses the group's position
for s in SLOTS: body.vertex_groups['border_' + s].add([body_map[v] for v in RING[s]], 1.0, 'REPLACE')
for o in pieces:
    kdp = KDTree(len(o.data.vertices)); [kdp.insert(v.co, v.index) for v in o.data.vertices]; kdp.balance()
    for v in RING[o['slot']]:
        _, i_, d_ = kdp.find(POS[v]); assert d_ < 1e-6, (o.name, d_)
        o.vertex_groups['border_' + o['slot']].add([i_], 1.0, 'REPLACE')
bpy.context.scene['body'] = K['name']
bpy.data.objects.remove(orig)
sys.path.insert(0, HERE); import pieces_panel, measures
measures.prepare(arm, [o for o in bpy.data.objects if o.type == 'MESH'])   # body controls
# spring bones and the thighs, which push the cloth (radius: 9 out of 10 skin points are inside)
import springs
COL = []
for s, (nl, _) in {'L': ('Left', 1), 'R': ('Right', -1)}.items():
    a_, b_ = head(nl + 'UpLeg'), head(nl + 'Leg'); ds = []
    for v in {v for k in FACES if k == 'thigh_' + s for vs, _ in FACES[k] for v in vs}:
        t_ = min(max((POS[v] - a_).dot(b_ - a_) / (b_ - a_).length_squared, 0), 1); ds.append((POS[v] - a_.lerp(b_, t_)).length)
    COL.append(dict({'from': f'mixamorig:{nl}UpLeg'}, until=f'mixamorig:{nl}Leg', scale=f'mixamorig:{nl}UpLeg_shape', radius=round(sorted(ds)[len(ds) * 9 // 10], 4)))
a_, b_ = head('Spine1'), head('Neck'); ds = []      # back: holds up long hair
for v in {v for k in FACES if k.startswith('torso') for vs, _ in FACES[k] for v in vs}:
    t_ = (POS[v] - a_).dot(b_ - a_) / (b_ - a_).length_squared
    if 0 < t_ < 1 and POS[v].y > 0: ds.append((POS[v] - a_.lerp(b_, t_)).length)
COL.append(dict({'from': 'mixamorig:Spine1'}, until='mixamorig:Neck', scale='mixamorig:Spine2_shape', radius=round(sorted(ds)[len(ds) // 2], 4)))
# arms and hands: they move, so they push even when entering the rest place of the hair or skirt ("arm")
def radius_of(class_, a_, b_):
    ds = []
    for v in {v for k in FACES if k == class_ for vs, _ in FACES[k] for v in vs}:
        t_ = (POS[v] - a_).dot(b_ - a_) / (b_ - a_).length_squared
        if 0 <= t_ <= 1: ds.append((POS[v] - a_.lerp(b_, t_)).length)
    return round(sorted(ds)[len(ds) * 3 // 4], 4)
for s, nl in {'L': 'Left', 'R': 'Right'}.items():
    for from_, until_, class_, scl_ in (('Arm', 'ForeArm', 'arm_', 'Arm_shape'), ('ForeArm', 'Hand', 'forearm_', 'ForeArm_shape'), ('Hand', 'HandMiddle2', 'hand_', 'Hand')):
        COL.append(dict({'from': f'mixamorig:{nl}{from_}'}, until=f'mixamorig:{nl}{until_}', scale=f'mixamorig:{nl}{scl_}', radius=radius_of(class_ + s, head(nl + from_), head(nl + until_)), arm=True))
# the legs push the same way as the arms, but only the cloth that asks ("legs"): imported capes, dresses, tails. 12 mm more, because of the pants
for s, nl in {'L': 'Left', 'R': 'Right'}.items():
    for from_, until_, class_ in (('UpLeg', 'Leg', 'thigh_'), ('Leg', 'Foot', 'shin_')):
        COL.append(dict({'from': f'mixamorig:{nl}{from_}'}, until=f'mixamorig:{nl}{until_}', scale=f'mixamorig:{nl}{from_}_shape', radius=round(radius_of(class_ + s, head(nl + from_), head(nl + until_)) + .012, 4), arm=True, leg=True))
SPRINGS.update(soft.springs(SOFT, FOLLOWS)); print('COLLIDERS', COL); springs.prepare(arm, SPRINGS, COL, FOLLOWS); soft.finish(arm, SOFT); bpy.context.scene['soft'] = json.dumps(SOFT); bpy.context.scene['soft_follows'] = json.dumps({n.split(':')[-1]: f for n, f in FOLLOWS.items()})
pieces_panel.register(); pieces_panel.factory()
for scr in bpy.data.screens:
    for ar in scr.areas:
        if ar.type == 'VIEW_3D':
            sp = ar.spaces.active; sp.shading.type = 'SOLID'; sp.shading.color_type = 'TEXTURE'; sp.show_region_ui = True; sp.shading.show_object_outline = False
            sp.overlay.show_bones = False; sp.overlay.show_relationship_lines = False
            sp.region_3d.view_perspective = 'ORTHO'; sp.region_3d.view_rotation = Quaternion((.7071, .7071, 0, 0)); sp.region_3d.view_location = (0, 0, .5); sp.region_3d.view_distance = 1.6
bpy.ops.wm.save_as_mainfile(filepath=OUT, compress=True)
