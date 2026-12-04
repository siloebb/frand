"""Puts on the body the pieces stored by import_piece.py (blender/pieces). The piece is made over one body; on the others it is adjusted automatically."""
import bpy, functools, json
from collections import defaultdict
from mathutils import Vector, Quaternion
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree
import re, clothes, sway
ARM = re.compile(r'(Left|Right)(Arm|ForeArm|Hand)')

@functools.lru_cache(maxsize=None)      # the sided piece is read only once: so is the image
def load(src_file):
    """Points, faces (with material number), uvs, weights by bone name and distance from the skin."""
    with open(src_file + '.json', encoding='utf-8') as f: cfg = json.load(f)
    with bpy.data.libraries.load(src_file + '.blend') as (src, to): to.objects = ['piece']; to.images = [m['texture'] for m in cfg['materials'] if 'texture' in m]
    ob = to.objects[0]; me = ob.data; names = {g.index: g.name for g in ob.vertex_groups}; uv = me.uv_layers.active
    r = dict(cfg=cfg, pts=[v.co.copy() for v in me.vertices], faces=[(list(p.vertices), p.material_index) for p in me.polygons], uvs=[[uv.data[i].uv.copy() for i in p.loop_indices] for p in me.polygons],
        weights=[{names[g.group]: g.weight for g in v.groups if g.weight > 0} for v in me.vertices], gap=[x.value for x in me.attributes['gap'].data], loose=[x.value > .5 for x in me.attributes['loose'].data] if 'loose' in me.attributes else [False] * len(me.vertices), images={},
        front=[x.value for x in me.attributes['front'].data] if 'front' in me.attributes else None, keys={a.name[4:]: [Vector(x.vector) for x in a.data] for a in me.attributes if a.name.startswith('key_')}, down={a.name[5:]: [x.value for x in a.data] for a in me.attributes if a.name.startswith('down_')})
    for m, i in zip([m for m in cfg['materials'] if 'texture' in m], to.images): assert i, (src_file, m['texture']); r['images'][m['texture']] = i
    bpy.data.objects.remove(ob); bpy.data.meshes.remove(me); return r
def adjust(ctx, d):
    """Takes the piece from the body it was made on to this one."""
    cfg, P = d['cfg'], d['pts']; near = ctx['near_without_arms'] if cfg.get('without_arms') else ctx['near']
    if cfg['body'] == ctx['body'] or 'fits' in cfg: return P      # only fits its own body: here it never shows
    A = {k: Vector(a) for k, a in cfg['bones'].items()}; cab = ctx['head']
    CHILD = {'Hips': 'Spine', 'Spine': 'Spine1', 'Spine1': 'Spine2', 'Spine2': 'Neck', 'Neck': 'Head', **{s + x: s + y for s in ('Left', 'Right') for x, y in (('Shoulder', 'Arm'), ('Arm', 'ForeArm'), ('ForeArm', 'Hand'), ('Hand', 'HandMiddle1'), ('UpLeg', 'Leg'), ('Leg', 'Foot'), ('Foot', 'ToeBase'))}}
    def mapping(k):      # turns and stretches like the bone; the head, by its size
        if k == 'Head':
            (a0, a1), (b0, b1) = (map(Vector, cfg['head'])), ctx['head_box']; ca, cb = (a0 + a1) / 2, (b0 + b1) / 2; e = [(b1[i] - b0[i]) / (a1[i] - a0[i]) for i in range(3)]
            return lambda p: cb + Vector([(p[i] - ca[i]) * e[i] for i in range(3)])
        a, b = A[k], cab(k); f = CHILD.get(k)
        if not f or f not in A: return lambda p: p - a + b
        of, db = A[f] - a, cab(f) - b; q = of.rotation_difference(db); ea = db.length / of.length; ua = of.normalized()
        def carry(p):      # length: like the bone. Thickness: the same
            v = p - a; l = ua * v.dot(ua); return b + q @ (l * ea + (v - l))
        return carry
    M = {k: mapping(k) for k in {k for w in d['weights'] for k in w}}
    Q = [sum((M[k](p) * x for k, x in w.items()), Vector()) / sum(w.values()) for p, w in zip(P, d['weights'])]
    viz = defaultdict(set)
    for f, _ in d['faces']:
        for a, b in zip(f, f[1:] + f[:1]): viz[a].add(b); viz[b].add(a)
    nor = [Vector() for _ in Q]
    for f, _ in d['faces']:
        x = sum(((Q[b] - Q[f[0]]).cross(Q[c] - Q[f[0]]) for b, c in zip(f[1:], f[2:])), Vector())
        for i in f: nor[i] += x
    nor = [x.normalized() for x in nor]; target, valid = [], []      # only skin facing the same way counts: near the armpit the closest one may be wrong
    for q, fo, x in zip(Q, d['gap'], nor): h, n = near(q); target.append(h + n * fo); valid.append(n.dot(x) > .3)
    if cfg['attach'] != 'body':      # stiff: moves as a whole, to touch the same way
        near = sorted(range(len(Q)), key=lambda i: abs(d['gap'][i]))[:max(8, len(Q) // 10)]; m = sum((target[i] - Q[i] for i in near), Vector()) / len(near); return [q + m for q in Q]
    moves = [(a - q) * max(0, 1 - abs(fo) / .06) if v and not s else None for a, q, fo, v, s in zip(target, Q, d['gap'], valid, d['loose'])]      # near the skin: same distance as before (loose cloth goes with its neighbors)
    for _ in range(40):      # the others go with their neighbors
        if None not in moves: break
        moves = [m if m is not None else (sum(b, Vector()) / len(b) if (b := [moves[j] for j in viz[i] if moves[j] is not None]) else None) for i, m in enumerate(moves)]
    moves = [m or Vector() for m in moves]
    for _ in range(6): moves = [m * .4 + sum((moves[j] for j in viz[i]), Vector()) * (.6 / max(len(viz[i]), 1)) if viz[i] else m for i, m in enumerate(moves)]
    R = []
    for q, m, fo, v in zip(Q, moves, d['gap'], valid):
        p = q + m; h, n = near(p); s = (p - h).dot(n); minimum = min(fo, .003)      # never further in than it was
        R.append(h + n * minimum if v and s < minimum and (p - h).length < .03 else p)
    return without_holes(ctx, R, [f for f, _ in d['faces']], viz, [*d['cfg'].get('pierces', ()), *([k for k in ctx['G'] if ARM.search(k)] if cfg.get('without_arms') else [])])
def holes(proof, bv, leftover=.0025):
    """Where the skin pokes through the cloth: no cloth above, and cloth right below. [(point number, cloth face, distance)]"""
    r = []
    for i, (p, n) in enumerate(proof):
        if bv.ray_cast(p + n * (leftover * .4), n, .03)[0] is not None: continue
        h, _, fi, dist = bv.ray_cast(p + n * (leftover * .4), -n, .03)
        if h is not None: r.append((i, fi, dist))
    return r
def already_pierces(proof, owners, pts, faces):
    """Bones whose skin already pokes through the cloth on the body the piece was made on (the arm coming out of a dress): on the other body, the cloth is not pushed there."""
    c = defaultdict(int)
    for i, _, _ in holes(proof, BVHTree.FromPolygons(pts, faces)): c[owners[i]] += 1
    return sorted(b for b, n in c.items() if n > 2)
def without_holes(ctx, R, faces, viz, pierces=(), leftover=.0025):
    """Pushes the cloth out where the skin pokes through."""
    bm = ctx['bm']; dl = bm.verts.layers.deform.verify(); name = {i: k for k, i in ctx['G'].items()}; owner = lambda v: name[max(v[dl].items(), key=lambda x: x[1])[0]]; before = None
    proof = [(v.co.copy(), ctx['normal'](v.co)) for v in bm.verts if owner(v) not in pierces] + [(c, ctx['normal'](c)) for c in (f.calc_center_median() for f in bm.faces if not pierces or owner(f.verts[0]) not in pierces)]
    for back_to in range(12):
        found = holes(proof, BVHTree.FromPolygons(R, faces), leftover); wanted = defaultdict(list); n_holes = len(found)
        for k, fi, dist in found:
            for i in faces[fi]: wanted[i].append(proof[k][1] * (dist + leftover * .6))
        if before is None: before = n_holes
        if not n_holes: break
        moves = [max(wanted[i], key=lambda v: v.length) if i in wanted else Vector() for i in range(len(R))]
        viz_m = [sum((moves[j] for j in viz[i]), Vector()) / max(len(viz[i]), 1) for i in range(len(R))]      # takes the neighbors along, so there is no spike
        R = [p + (m if m.length >= v.length * .6 else v * .6) for p, m, v in zip(R, moves, viz_m)]
    print('HOLES', before, '->', n_holes); return R
def covered(ctx, pts, faces):
    """Skin that vanishes: the one with cloth right above (2 cm) and far from the cloth's edge."""
    bm = ctx['bm']; bv = BVHTree.FromPolygons(pts, [f for f, _ in faces]); sim, not_ = [], []
    for v in bm.verts:
        n = ctx['normal'](v.co); h = bv.ray_cast(v.co + n * 1e-4, n, .02); (sim if h[0] is not None else not_).append(v.co)
    if not sim or not not_: return set()
    kd = KDTree(len(not_)); [kd.insert(c, i) for i, c in enumerate(not_)]; kd.balance()
    return {clothes.key(c) for c in sim if kd.find(c)[2] > clothes.GAP}
def mat_name(d, i, base):
    m = d['cfg']['materials'][i]
    if m.get('skin'): return base
    if 'paints' in m: return m['target']
    if 'texture' in m: return 'fabric+' + m['texture']
    return 'fabric' if m.get('principal') else f"fabric+{m['target']}"
def presets(d, rec):      # names parts.py gave each material
    for m, x in zip(d['cfg']['materials'], rec['targets']): m.update(x)
def make(ctx, slot, variant, rec):
    """Clothing, hair, accessory. Same answer as clothes.make."""
    d = load(rec['imported']); presets(d, rec); ctx['textures'].update(d['images']); pts = adjust(ctx, d); G = ctx['G']
    faces = [(f, mat_name(d, i, slot)) for f, i in d['faces']]; weights, spring, presas = d['weights'], None, d['faces']
    if 'sways' in d['cfg']:
        weights, spring, pts = do_sway(ctx, f'{slot}_{variant}', d, pts, slot.startswith('hair-')); presas = [f for f in presas if not any(d['loose'][i] for i in f[0])]      # skin under loose cloth does not vanish
    weights = [{G.get(k, k): x for k, x in w.items() if k in G or k.startswith('spring_')} for w in weights]
    if d['cfg']['attach'] == 'body' and not slot.startswith('hair-'):      # worn on the body: the soft parts take it along
        torso = [i for n, i in G.items() if n.startswith('Spine')]
        for p, w in zip(pts, weights):
            s = ctx['soft_at'](p); has = sum(w.get(i, 0) for i in torso)
            if not s or not has: continue
            for i in torso:
                if i in w: w[i] *= 1 - sum(s.values())
            for i, x in s.items(): w[i] = has * x
    return pts, faces, weights, d['uvs'], spring, covered(ctx, pts, presas) if d['cfg'].get('hide') and presas else set()
def middle(ps):
    """The middle of the box around the points."""
    return Vector([(min(p[i] for p in ps) + max(p[i] for p in ps)) / 2 for i in range(3)])
def eyebrow(ctx, rec, face, eyes, recipes):
    """Eyebrow, made only on its left side: moves with the eye, touches this body's forehead and comes out mirrored on the other side.
    eyes: {'L': point, 'R': point} of the middle of each eye. recipes: the keys of expressions.json, for those the model did not bring. Same answer as eyebrows.make."""
    d = load(rec['imported']); presets(d, rec); ctx['textures'].update(d['images']); cfg, P0 = d['cfg'], d['pts']; oe, od, a = eyes['L'], eyes['R'], Vector(cfg['eye']); walk = Vector((oe.x - a.x, 0, oe.z - a.z))
    def skin(p):      # where the face is in front of that point
        h = ctx['radius'](Vector((p.x, -1, p.z))); return h.y if h else None
    E = [p + walk for p in P0]
    if cfg['body'] != ctx['body']:
        for i, (p, f) in enumerate(zip(P0, d['front'])): y = skin(E[i]); E[i].y = (y + p.y - f) if y is not None else p.y + oe.y - a.y
    x0, x1 = min(p.x for p in E), max(p.x for p in E); n = len(E)
    def flip(p): return Vector((od.x - (p.x - oe.x), p.y, p.z))
    def down(p, q):      # how far back (or forward) the face goes from one place to the other
        y, w = skin(p), skin(q); return min(max(w - y, -.05), .05) if y is not None and w is not None else 0
    def other(p): q = flip(p); q.y += down(p, q); return q      # the head is not the same on both sides
    sides = {'L': E, 'R': [other(p) for p in E]}
    def moves(i, name, c):      # how much the point moves with the key on, on the left side and not counting the face
        if name in d['keys']: m = d['keys'][name][i]; y = m.y - (down(E[i], E[i] + m) if cfg['body'] == ctx['body'] else d['down'][name][i]); return Vector((m.x, min(y, 0), m.z))      # no expression sinks the eyebrow into the forehead
        k = (E[i].x - x0) / (x1 - x0); z, x = c.get('z', (0, 0)), c.get('x', (0, 0)); u = 2 * k - 1
        return Vector((x[0] + (x[1] - x[0]) * k, 0, z[0] + (z[1] - z[0]) * k + c.get('curve', 0) * (1 - u * u)))
    keys = {}
    for name, c in recipes.items():
        for L, ps in sides.items():
            sx = 1 if L == 'L' else -1; r = []
            for i, p in enumerate(ps): m = moves(i, name, c); q = p + Vector((m.x * sx, m.y, m.z)); q.y += down(p, q); r.append(q)
            keys[f'{name}_{L}'] = r + sides['R'] if L == 'L' else E + r
    faces = [(f, mat_name(d, i, 'eyebrow')) for f, i in d['faces']]; faces += [([n + v for v in f[::-1]], m) for f, m in faces]
    return E + sides['R'], faces, [{ctx['G']['Head']: 1.0}] * (2 * n), d['uvs'] + [u[::-1] for u in d['uvs']], keys
def do_sway(ctx, name, d, pts, hair):
    cfg, base, fs = d['cfg']['sways'], d['weights'], [f for f, _ in d['faces']]; cab = ctx['head']; z0, z1 = cab('Head').z, cab('Hips').z
    if hair: base = [({'Head': 1 - x, 'Spine2': x} if (x := min(max((z0 - p.z) / (z0 - z1), 0) * cfg.get('body', .55), .7)) > .001 else {'Head': 1.0}) if s and 'Head' in w else w for p, w, s in zip(pts, base, d['loose'])]      # the lower it is, the more it follows the back
    weights, spring = sway.chains(name, pts, fs, base, d['loose'], cfg)
    if spring and d['cfg']['body'] != ctx['body'] and d['cfg']['attach'] != 'body':      # on the other body, the loose part comes out of the skin: each joint takes its slice
        joints = {j['bone']: j for c in spring['chains'] for j in c}; leaves = {k: Vector() for k in joints}
        for p, w, fo in zip(pts, weights, d['gap']):
            h, n = ctx['near'](p); missing = min(fo, .003) - (p - h).dot(n)
            if missing <= 0 or (p - h).length > .06: continue
            for k, x in w.items():
                if k in leaves and x > .25 and missing > leaves[k].length: leaves[k] = n * missing
        pts = [p + sum((leaves[k] * x for k, x in w.items() if k in leaves), Vector()) for p, w in zip(pts, weights)]
        weights, spring = sway.chains(name, pts, fs, base, d['loose'], cfg)
    if spring: spring['legs'] = any(j['pos'].z < z1 for c in spring['chains'] for j in c)      # goes below the hips: the legs push
    if spring: print('SWAY', name, 'chains', len(spring['chains']), 'joints', len(spring['chains'][0]), 'freq', spring['freq'], 'cone', spring['cone'])
    return weights, spring, pts
def rings(faces):
    """The mesh's holes: lists of points in order, in the direction of the faces. The ones that cross are left out."""
    middle = {(x, y) for f in faces for x, y in zip(f, f[1:] + f[:1])}; prox, bad = {}, set()
    for x, y in middle:
        if (y, x) not in middle: bad.add(x) if x in prox else prox.setdefault(x, y)
    r = []
    while prox:
        start = next(iter(prox)); an, v = [start], prox.pop(start)
        while v != start and v in prox: an.append(v); v = prox.pop(v)
        if v == start and len(an) > 2 and not bad & set(an): r.append(an)
    return r
def the_ring(an, P, cen, radius):
    """The hole that matches the socket: near and with a similar size."""
    good = []
    for k, a in enumerate(an):
        c = sum((P[i] for i in a), Vector()) / len(a); r = sum((P[i] - c).length for i in a) / len(a)
        if (c - cen).length < radius * 1.5 and .3 < r / radius < 2.5: good.append(((c - cen).length + abs(r - radius), k))
    return min(good)[1] if good else None
def spin(r, d):      # the ring starting at the point furthest towards d
    i = max(range(len(r)), key=lambda i: r[i].dot(d)); return r[i:] + r[:i]
def segments(r): return [(a, b, (b - a).length) for a, b in zip(r, r[1:] + r[:1])]
def on_ring(r, p):
    """Where, on the ring (0 to 1), the point closest to p is."""
    ts = segments(r); tot, walk, best = sum(x[2] for x in ts), 0, None
    for a, b, c in ts:
        u = min(max((p - a).dot(b - a) / max(c * c, 1e-12), 0), 1); h = a.lerp(b, u); d = (p - h).length
        if best is None or d < best[0]: best = (d, (walk + u * c) / tot, h)
        walk += c
    return best[1], best[2]
def in_place(r, t):
    ts = segments(r); x = t * sum(q[2] for q in ts)
    for a, b, c in ts:
        if x <= c: return a.lerp(b, x / max(c, 1e-9))
        x -= c
    return r[0].copy()
def socket(ctx, slot, rec, ring, pos, ring_weights, weight_at, normals_):
    """Nose, ear, hand, foot: takes it to the body's border and sews it. ring: border points, in the direction of the piece's faces.
    Returns points, faces, uvs, weights and the normals that must equal the body's; the first len(ring) points are the border."""
    d = load(rec['imported']); presets(d, rec); ctx['textures'].update(d['images']); cfg, sx = d['cfg'], -1 if slot.endswith('_R') else 1
    P, faces, uvs = d['pts'], d['faces'], d['uvs']; c0 = Vector(cfg['ring']['center']); r0 = [Vector(p) for p in cfg['ring']['points']]
    if sx < 0: P = [Vector((-p.x, p.y, p.z)) for p in P]; faces = [(f[::-1], i) for f, i in faces]; uvs = [u[::-1] for u in uvs]; c0.x = -c0.x; r0 = [Vector((-p.x, p.y, p.z)) for p in reversed(r0)]
    b = [pos[v] for v in ring]; cen = sum(b, Vector()) / len(b); radius = sum((p - cen).length for p in b) / len(b); k = radius / cfg['ring']['radius']
    if cfg['body'] != ctx['body']:
        q = Quaternion(); both = {'hand': ('Hand', 'HandMiddle1'), 'foot': ('Foot', 'ToeBase')}.get(slot.split('_')[0])
        if both:      # turns like the bone
            s = 'Right' if sx < 0 else 'Left'; of = Vector(cfg['bones'][s + both[1]]) - Vector(cfg['bones'][s + both[0]]); q = of.rotation_difference(ctx['head'](s + both[1]) - ctx['head'](s + both[0]))
        an = rings([f for f, _ in faces]); an = an[the_ring(an, P, c0, cfg['ring']['radius'])]; N = [cen + q @ ((p - c0) * k) for p in P]
        # the edge follows this body's border, with the same gap it had on the other's; from there on, less and less
        front_ = Vector((0, -1, 0)) if both else Vector((0, 0, 1)); A, B = (spin(r, front_) for r in (r0, b)); change = []
        for i in an: t, h = on_ring(A, P[i]); change.append(in_place(B, t) + q @ ((P[i] - h) * k) - N[i])
        kd = KDTree(len(an)); [kd.insert(N[i], j) for j, i in enumerate(an)]; kd.balance(); P = []
        for p in N:
            v = kd.find_n(p, 4); w = [1 / (x[2] + 1e-6) for x in v]; m = sum((change[x[1]] * y for x, y in zip(v, w)), Vector()) / sum(w); P.append(p + m * (1 - clothes.soft(v[0][2] / (radius * 1.6))))
    elif sx < 0: P = [p + (cen - c0) for p in P]
    # the piece's border, in order
    all_items = rings([f for f, _ in faces]); an = all_items[the_ring(all_items, P, cen, radius)]
    area = lambda q: sum((x.cross(y) for x, y in zip(q, q[1:] + q[:1])), Vector())
    if area([p - cen for p in b]).dot(area([P[i] - cen for i in an])) < 0: faces = [(f[::-1], i) for f, i in faces]; uvs = [u[::-1] for u in uvs]; an.reverse()      # inside-out piece
    nb = len(b); pts = b + P; weights = list(ring_weights) + [weight_at(p) for p in P]; fs, us = [], []; mat = mat_name(d, max(set(i for f, i in faces if set(f) & set(an)), key=lambda q: sum(i == q for f, i in faces if set(f) & set(an))), slot.split('_')[0])
    for (f, i), u in zip(faces, uvs): fs.append(([nb + x for x in f], mat_name(d, i, slot.split('_')[0]))); us.append(u)
    uv_of = {}
    for (f, _), u in zip(faces, uvs):
        for x, y in zip(f, u): uv_of.setdefault(x, y)
    # hole equal to the body's: welds point to point
    pair = {x: min(range(nb), key=lambda q: (b[q] - P[x]).length) for x in an}
    if len(an) == nb and len(set(pair.values())) == nb and max((b[q] - P[x]).length for x, q in pair.items()) < 1e-3:
        rest = [x for x in range(len(P)) if x not in pair]; new_one = {nb + x: nb + i for i, x in enumerate(rest)} | {nb + x: q for x, q in pair.items()}
        return b + [P[x] for x in rest], [([new_one[x] for x in f], m) for f, m in fs], us, list(ring_weights) + [weights[nb + x] for x in rest], dict(enumerate(normals_))
    # sewing: walks along both borders together, always by the shortest diagonal
    j0 = min(range(len(an)), key=lambda j: (P[an[j]] - b[0]).length); an = an[j0:] + an[:j0]; i = j = 0; na = len(an)
    while i < nb or j < na:
        pi, pj, qi, qj = b[i % nb], P[an[j % na]], b[(i + 1) % nb], P[an[(j + 1) % na]]
        if j == na or (i < nb and (qi - pj).length * (1 + .5 * ((i + 1) / nb - j / na)) <= (qj - pi).length * (1 + .5 * ((j + 1) / na - i / nb))): f = [i % nb, (i + 1) % nb, nb + an[j % na]]; i += 1
        else: f = [i % nb, nb + an[(j + 1) % na], nb + an[j % na]]; j += 1
        fs.append((f, mat)); us.append([uv_of[an[j % na]]] * 3)
    # edge touching the border: the light (and outline) follow the body's, with no line at the seam
    nor = dict(enumerate(normals_)); ts = segments(b); tot = sum(x[2] for x in ts)
    for x in an:
        t, h = on_ring(b, P[x]); walk = t * tot; d = (P[x] - h).length
        if d > .002: continue
        for q, (_, _, c) in enumerate(ts):
            if walk <= c + 1e-9: nor[nb + x] = normals_[q].lerp(normals_[(q + 1) % nb], walk / max(c, 1e-9)).normalized(); break
            walk -= c
    return pts, fs, us, weights, nor
