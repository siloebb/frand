"""Clothes made from the body's own surface, by the recipe in blender/parts/*.json (works for any body).

Each garment: takes the body parts, cuts straight with planes measured by bones, moves away from the skin (layer), smooths and makes the hem.
The weights are the skin's underneath: the garment follows the animation and the body controls by itself.
"covers": parts of the skin that vanish while the garment is worn (only those 100% underneath)."""
import bpy, bmesh, math
from collections import defaultdict
from mathutils import Vector, Matrix
from mathutils.kdtree import KDTree

SIDES = {'L': ('Left', 1), 'R': ('Right', -1)}
GAP = .03      # the skin only vanishes from 3 cm inside the hem
def key(c): return tuple(round(x, 5) for x in c)
def soft(x): x = min(max(x, 0), 1); return x * x * (3 - 2 * x)

TILE = .10      # one repetition of the pattern on the fabric (10 cm)
def pattern_uvs(faces, kinds, pts, bone, skirt):
    """Where the pattern goes. Torso: a front and a back panel, seams at the sides, level with the floor. Sleeves and legs: wrapped around, always a whole
    number of repetitions (no seam shows). Skirt: wrapped around too. It is never mirrored and keeps its size. kinds: (part, side) of each face."""
    Z = Vector((0, 0, 1)); of = defaultdict(set)
    group = lambda k: ('torso', '') if k[0] in ('torso', 'hips', 'neck') else (('arm' if k[0] in ('arm', 'forearm', 'hand') else 'foot' if k[0] == 'foot' else 'leg'), k[1])
    for f, k in zip(faces, kinds): of[group(k)] |= set(f)
    def wrap(ids, o, up):      # angle around an axis and place along it
        e1 = (up.cross(Vector((0, 1, 0)) if abs(up.y) < .9 else Vector((1, 0, 0)))).normalized(); e2 = up.cross(e1)
        p = {i: ((pts[i] - o).dot(e1), (pts[i] - o).dot(e2), (pts[i] - o).dot(up)) for i in ids}; n = max(1, round(sum(2 * math.pi * math.hypot(x, y) for x, y, _ in p.values()) / len(p) / TILE))
        return {i: (math.atan2(y, x) / (2 * math.pi) * n, z / TILE) for i, (x, y, z) in p.items()}, n
    maps = {}
    for g, ids in of.items():
        if g[0] == 'torso': continue
        a, b = {'arm': ('Hand', 'Arm'), 'leg': ('Foot', 'UpLeg'), 'foot': ('ToeBase', 'Foot')}[g[0]]; a, b = bone(a, g[1] or 'L'), bone(b, g[1] or 'L'); maps[g] = wrap(ids, a, (b - a).normalized())
    t = sorted(of.get(('torso', ''), ())); slices, step = {}, .01
    if t and skirt: c = sum((pts[i] for i in t), Vector()) / len(t); maps['torso', ''] = wrap(t, Vector((c.x, c.y, 0)), Z)
    elif t:
        cy = sum(pts[i].y for i in t) / len(t)
        for i in t:
            s = slices.setdefault(round(pts[i].z / step), [.01, .01, .01]); p = pts[i]; s[0] = max(s[0], abs(p.x)); s[1] = max(s[1], cy - p.y); s[2] = max(s[2], p.y - cy)
        lo, hi = min(slices), max(slices); mean = {}
        for k in range(lo - 1, hi + 2):      # smoothed width and depths
            w = [slices[q] for q in range(k - 3, k + 4) if q in slices] or [slices[min(slices, key=lambda q: abs(q - k))]]; mean[k] = [sum(x[j] for x in w) / len(w) for j in range(3)]
        def flat(i, front):      # distance along the fabric, from the middle of the panel
            p = pts[i]; z = p.z / step; k = math.floor(z); f = z - k; A, B = mean[min(max(k, lo - 1), hi + 1)], mean[min(max(k + 1, lo - 1), hi + 1)]; W, D = (A[j] + (B[j] - A[j]) * f for j in (0, 1 if front else 2))
            end = math.atan2(abs(p.x) / W, ((cy - p.y) if front else (p.y - cy)) / D); n = 12; x = sum(math.hypot(W * math.cos((q + .5) / n * end), D * math.sin((q + .5) / n * end)) for q in range(n)) * end / n
            return (math.copysign(x, p.x if front else -p.x) / TILE, p.z / TILE)
    r = []
    for f, k in zip(faces, kinds):
        g = group(k)
        if g in maps:
            m, n = maps[g]; u0 = m[f[0]][0]; r.append([(m[i][0] + round((u0 - m[i][0]) / n) * n, m[i][1]) for i in f])
        else: front = sum(pts[i].y for i in f) / len(f) < cy; r.append([flat(i, front) for i in f])
    return r

def make(ctx, slot, variant, r):
    """ctx: bm (base mesh with the integer layer 'class_'), class names, head(bone), normal(co), push_away(layer)"""
    bm = ctx['bm'].copy(); CL = bm.faces.layers.int['class_']; names = ctx['names']; dl = bm.verts.layers.deform.verify(); 
    part = lambda f: names[f[CL]].split('_')[0]; side = lambda f: (names[f[CL]].split('_') + [''])[1]
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if part(f) not in r['parts']], context='FACES')
    bone = lambda n, s: ctx['head'](n if n.startswith(('Left', 'Right')) or n in ('Hips', 'Spine', 'Spine1', 'Spine2', 'Neck', 'Head') else SIDES[s][0] + n)
    planes = []
    for c in r['cuts']:
        with_side = any(p in ('arm', 'forearm', 'hand', 'thigh', 'shin', 'foot') for p in c['at'])
        for s in (SIDES if with_side else ('',)):
            a, b = bone(c['from'], s), bone(c['to'], s); p = a.lerp(b, c['t'])
            n = (b - a).normalized()      # 'before' = on the side of bone 'from'; 'after' = on the side of bone 'to'
            if c.get('normal') == 'z': n = Vector((0, 0, 1 if n.z > 0 else -1))
            if c.get('tilt'): n = Matrix.Rotation(math.radians(c['tilt']), 3, 'X') @ n      # neckline: lower in front
            stays = {'before': -1, 'after': 1}[c['stays']]
            of_cut = lambda f: part(f) in c['at'] and (not s or side(f) == s)
            geom = list({x for f in bm.faces if of_cut(f) for x in (*f.verts, *f.edges, f)})
            bmesh.ops.bisect_plane(bm, geom=geom, plane_co=p, plane_no=n, dist=1.5e-3)
            outside = [f for f in bm.faces if of_cut(f) and (f.calc_center_median() - p).dot(n) * stays < 0]
            bmesh.ops.delete(bm, geom=outside, context='FACES')
            planes.append((c, s, p, n))
    # little loose chunks
    missing = set(bm.faces); junk = []
    while missing:
        stack = [missing.pop()]; island = list(stack)
        while stack:
            for e in stack.pop().edges:
                for g in e.link_faces:
                    if g in missing: missing.remove(g); stack.append(g); island.append(g)
        if len(island) < 12: junk += island
    bmesh.ops.delete(bm, geom=junk, context='FACES')
    bmesh.ops.holes_fill(bm, edges=[e for e in bm.edges if e.is_boundary], sides=6)      # tiny holes in the original mesh
    bm.verts.index_update(); bm.verts.ensure_lookup_table()
    base = [v.co.copy() for v in bm.verts]; nor = [ctx['normal'](c) for c in base]; d = ctx['push_away'](r['layer'])
    amount = [d] * len(base)
    for c, s, p, n in planes:
        if not c.get('opens'): continue
        for v in bm.verts:
            fs = [f for f in v.link_faces if part(f) in c['at'] or part(f) in ('torso', 'hips')]
            if not fs or (s and not any(side(f) == s for f in v.link_faces)): continue
            amount[v.index] += c['opens'] * soft(1 - abs((v.co - p).dot(n)) / c['limits'])
    P = [c + n * q for c, n, q in zip(base, nor, amount)]
    # skin that may vanish: the one with clothing on top and far from the hem. A skirt does not count: you can see under it.
    edge = [v.co for v in bm.verts if any(e.is_boundary for e in v.link_edges)]
    kb = KDTree(len(edge)); [kb.insert(c, i) for i, c in enumerate(edge)]; kb.balance()
    covered = set() if r.get('skirt') else {key(c) for c in base if kb.find(c)[2] > GAP}
    viz = [[e.other_vert(v).index for e in v.link_edges] for v in bm.verts]; hem = {v.index for e in bm.edges if e.is_boundary for v in e.verts}
    viz_b = defaultdict(list)
    for e in bm.edges:
        if e.is_boundary: a, b = (v.index for v in e.verts); viz_b[a].append(b); viz_b[b].append(a)
    # the hem always stays straight: each of its points goes back to the cut plane
    straight = {}
    for i in hem:
        for c, s, p, n in planes:
            if abs((base[i] - p).dot(n)) < 2e-3 and (not s or any(side(f) == s for f in bm.verts[i].link_faces)): straight[i] = (p, n)
    def straighten(P):
        for i, (p, n) in straight.items():      # slides flush with the skin (otherwise, where the skin is parallel to the cut, the hem sinks into it)
            t = n - nor[i] * n.dot(nor[i]); k = t.length_squared
            if k > .2: m_ = t * ((P[i] - p).dot(n) / k); P[i] = P[i] - (m_ if m_.length < .008 else m_.normalized() * .008)
    straighten(P)
    for _ in range(r.get('smoothing', 0)):      # fabric does not follow every fold of the skin; but never goes into it
        Q = []
        for i, p in enumerate(P):
            vs = viz_b[i] if i in hem else viz[i]
            q = p.lerp(sum((P[j] for j in vs), Vector()) / len(vs), .5)
            missing_ = amount[i] * .85 - (q - base[i]).dot(nor[i])
            Q.append(q + nor[i] * missing_ if missing_ > 0 else q)
        P = Q; straighten(P)
    for p in P:
        if p.z < 0: p.z = 0      # sole on the ground
    pts = list(P); weights = []
    for v in bm.verts:
        w = sorted(v[dl].items(), key=lambda x: -x[1])[:4]; t = sum(x for _, x in w) or 1; weights.append({g: x / t for g, x in w})
    mat = 'fabric_' + slot; faces, kinds = [], []
    for f in bm.faces: faces.append(([v.index for v in f.verts], mat)); kinds.append((part(f), side(f)))
    border = [(l.vert.index, l.link_loop_next.vert.index) for e in bm.edges if e.is_boundary for l in e.link_loops]
    sk, springs = r.get('skirt'), None
    if sk:      # continues the lower hem in rings, outwards
        zm = sum(P[a].z for a, _ in border) / len(border); bottom = [(a, b) for a, b in border if P[a].z < zm]
        ids = {a for a, _ in bottom}; rings = [dict((i, i) for i in ids)]; target = (bone(sk['from'], 'L').lerp(bone(sk['to'], 'L'), sk['t'])).z; cen = sum((P[i] for i in ids), Vector()) / len(ids)
        gE, gD, gH = ctx['G']['LeftUpLeg'], ctx['G']['RightUpLeg'], ctx['G']['Hips']; ant = {i: i for i in ids}
        zt = sum(P[i].z for i in ids) / len(ids); rx = max(abs(P[i].x - cen.x) for i in ids); ry = max(abs(P[i].y - cen.y) for i in ids)
        for k in range(1, sk['rings'] + 1):
            t = k / sk['rings']; new_one = {}
            for i in ids:
                outside = Vector((P[i].x - cen.x, P[i].y - cen.y, 0)); u = Vector((outside.x / rx, outside.y / ry, 0)); u.normalize()
                round_ = Vector((cen.x + u.x * rx, cen.y + u.y * ry, 0)); q = Vector((P[i].x, P[i].y, 0)).lerp(round_, soft(t * 2)) + u * (sk['opens'] * t ** sk.get('curve', .8))
                q.z = P[i].z + (target - zt) * t
                new_one[i] = len(pts); pts.append(q); x = soft((q.x - cen.x) / (2 * rx) + .5); wl = sk['leg'] * soft(t * sk.get('follows', 1.3))
                m_ = soft(t * 2); w = defaultdict(float)      # starts like the skin and turns into hips + legs
                for g, y in weights[i].items(): w[g] += y * (1 - m_)
                for g, y in ((gH, 1 - wl), (gE, wl * x), (gD, wl * (1 - x))): w[g] += y * m_
                w4 = sorted(w.items(), key=lambda y: -y[1])[:4]; tt = sum(y for _, y in w4); weights.append({g: y / tt for g, y in w4})
            for a, b in bottom:
                faces.append(([ant[b], ant[a], new_one[a], new_one[b]], mat)); kinds.append(('hips', ''))
            ant = new_one; rings.append(new_one)
        if sk.get('spring'): springs = chains(sk['spring'], f'{slot}_{variant}', rings, pts, weights, cen, ctx['G'])
        border = [(a, b) for a, b in border if not (a in ids and b in ids)] + [(ant[a], ant[b]) for a, b in bottom]
    # hem: turns inwards, almost to the skin
    uvs = pattern_uvs([f for f, _ in faces], kinds, pts, bone, bool(sk)); at = {i: u for (f, _), us in zip(faces, uvs) for i, u in zip(f, us)}
    inside = {}
    cen_s = sum((pts[a] for a, _ in border), Vector()) / max(len(border), 1)
    for a, b in border:
        for i in (a, b):
            if i in inside: continue
            if i < len(base): q = base[i] + nor[i] * .0012
            else: u = Vector((pts[i].x - cen_s.x, pts[i].y - cen_s.y, 0)).normalized(); q = pts[i] - u * .004 + Vector((0, 0, .002))
            inside[i] = len(pts); pts.append(q); weights.append(dict(weights[i]))
        faces.append(([b, a, inside[a], inside[b]], mat)); uvs.append([at[b], at[a], at[a], at[b]])
    bm.free(); return pts, faces, weights, uvs, springs, covered


def chains(m, name, rings, pts, weights, cen, G):
    """Puts spring bones in the cloth rings and hands them the weights. m: chains, joints (height from 0 to 1), freq, damping, cone."""
    names = {i: n for n, i in G.items()}; N, T, K = m['chains'], m['joints'], len(rings) - 1; back_to = 2 * math.pi
    ang = lambda i: math.atan2(pts[i].y - cen.y, pts[i].x - cen.x) % back_to
    order = sorted(rings[0], key=lambda i: ang(rings[K][i]))
    def point(a, t):      # place and weights at any point of the cloth
        ang_ = [ang(rings[K][i]) for i in order]; k = next((x for x, y in enumerate(ang_) if y > a), 0); i0, i1 = order[k - 1], order[k]
        goes = (ang_[k] - ang_[k - 1]) % back_to or 1; f = ((a - ang_[k - 1]) % back_to) / goes; c = min(int(t * K), K - 1); g = t * K - c
        p, w = Vector(), defaultdict(float)
        for x, i in ((1 - f, i0), (f, i1)):
            for y, l in ((1 - g, c), (g, c + 1)):
                v = rings[l][i]; p += pts[v] * (x * y)
                for b, z in weights[v].items(): w[b] += z * x * y
        w4 = sorted(w.items(), key=lambda y: -y[1])[:4]; tt = sum(y for _, y in w4)
        return p, {names[b]: y / tt for b, y in w4}
    cs = []
    for k in range(N):
        c = []
        for j, t in enumerate(T):
            p, w = point(back_to * k / N, t); c.append(dict(bone=f'spring_{name}_{k:02d}_{j}', pos=p, follows={'mixamorig:' + n: y for n, y in w.items()}))
        cs.append(c)
    for l in range(1, K + 1):
        t = l / K; m_ = soft(t / T[0])      # on top it follows the body; from there down, only the springs
        j = max([x for x in range(len(T)) if T[x] <= t + 1e-6], default=0); prox = min(j + 1, len(T) - 1)
        f = 0 if t <= T[0] or prox == j else (t - T[j]) / (T[prox] - T[j])
        for i, v in rings[l].items():
            a = ang(v) / back_to * N; k0 = int(a) % N; fa = a - int(a); w = defaultdict(float)
            for b, z in weights[v].items(): w[b] += z * (1 - m_)
            for x, k in ((1 - fa, k0), (fa, (k0 + 1) % N)):
                for y, q in ((1 - f, j), (f, prox)): w[cs[k][q]['bone']] += x * y * m_
            w4 = sorted(((b, y) for b, y in w.items() if y > 1e-4), key=lambda y: -y[1])[:4]; tt = sum(y for _, y in w4); weights[v] = {b: y / tt for b, y in w4}
    return dict(freq=m['freq'], damping=m['damping'], cone=m['cone'], chains=cs)
