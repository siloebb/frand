"""Sway of imported pieces. Two steps:
  who_is_loose   when storing (import_piece.py): says which points of the mesh are loose
  chains         when building (imported.py): puts spring bones on the loose points (see springs.py)

The chain goes down from the attached part to the tip, following the mesh. A thin lock gets one; skirts and capes get several, side by side.
"sways" vertex group on the mesh overrides everything: only its points come loose."""
import heapq, math
import numpy as np
from collections import defaultdict
from mathutils import Vector

GROUP = 'sways'
SHORT = .06          # a loose part smaller than this (the body measures 1) does not sway
WIDTH = .075       # distance between neighboring chains
MAXIMUM = 14          # chains per piece
TRINKET = .06        # a separate chunk smaller than this (button, bow) sticks to the nearest cloth
def soft(x): x = min(max(x, 0), 1); return x * x * (3 - 2 * x)

def neighbors(n, faces):
    v = [set() for _ in range(n)]
    for f in faces:
        for a, b in zip(f, f[1:] + f[:1]): v[a].add(b); v[b].add(a)
    return v
def chunks(ids, viz):
    """Groups of points linked together."""
    missing, r = set(ids), []
    while missing:
        p = [missing.pop()]; g = set(p)
        while p:
            for j in viz[p.pop()]:
                if j in missing: missing.discard(j); g.add(j); p.append(j)
        r.append(sorted(g))
    return sorted(r)
def down(P, viz, g):
    """Distance of each loose point to the attached part, walking along the mesh, and each one's upper neighbors (with weight)."""
    s = set(g); source = {j for i in g for j in viz[i] if j not in s}; d = {j: 0.0 for j in source}; row = [(0.0, j) for j in source]; heapq.heapify(row); order = []
    while row:
        x, i = heapq.heappop(row)
        if x > d[i]: continue
        if i in s: order.append(i)
        for j in viz[i]:
            if j in s and (y := x + (P[i] - P[j]).length) < d.get(j, 1e9): d[j] = y; heapq.heappush(row, (y, j))
    top = {}
    for i in order:
        w = [(j, ((d[i] - d[j]) / max((P[i] - P[j]).length, 1e-9)) ** 2) for j in viz[i] if j in d and d[j] < d[i]]; t = sum(x for _, x in w) or 1; top[i] = [(j, x / t) for j, x in w]
    return d, order, top, source
def far_from(P, viz, a):
    """Distance of each point to `a`, walking along the mesh."""
    d, row = {a: 0.0}, [(0.0, a)]
    while row:
        x, i = heapq.heappop(row)
        if x > d[i]: continue
        for j in viz[i]:
            if (y := x + (P[i] - P[j]).length) < d.get(j, 1e9): d[j] = y; heapq.heappush(row, (y, j))
    return d
def straight_cut(P, viz, g, source, tip):
    """Lock: the inner side touches the head and the outer does not. Cuts both at the same distance from the root."""
    d = far_from(P, viz, tip); root = max(d, key=lambda i: d[i]); d = far_from(P, viz, root); cut = sorted(d[i] for i in source)[len(source) // 2]
    slice_ = sorted(d, key=lambda i: abs(d[i] - cut))[:max(8, len(d) // 12)]; c = sum((P[i] for i in slice_), Vector()) / len(slice_)
    if max((P[i] - c).length for i in slice_) > .09: return g      # too wide to be a lock
    return next(p for p in chunks([i for i, x in d.items() if x > cut], viz) if tip in p)
def truly_loose(P, viz, sun, hangs):
    """Removes loose chunks that are too short and, if it hangs, the ones that do not go down (spiky hair)."""
    stays = set()
    for g in chunks([i for i, x in enumerate(sun) if x], viz):
        d, order, _, source = down(P, viz, g)
        if not source: stays |= set(g); continue      # separate chunk: decided when building
        tip = max(order, key=lambda i: d[i]); z = sum(P[i].z for i in source) / len(source)
        if d[tip] >= SHORT and (not hangs or min(P[i].z for i in g) < z - .03): stays |= set(straight_cut(P, viz, g, source, tip) if hangs else g)
    return [i in stays for i in range(len(P))]

def with_trinkets(P, viz, sun):
    """Button, bow: comes loose together with the nearest cloth."""
    gs = chunks(range(len(P)), viz); tam = lambda g: max((P[i] - P[g[0]]).length for i in g); peq = [g for g in gs if tam(g) < TRINKET]; rest = [i for g in gs if tam(g) >= TRINKET for i in g]
    for g in peq if rest else []:
        c = sum((P[i] for i in g), Vector()) / len(g); x = sun[min(rest, key=lambda i: (P[i] - c).length)]
        for i in g: sun[i] = x
    return sun
def who_is_loose(P, faces, gap, head, way, wanted, mark, bones):
    """head: points whose closest skin is the head's. way: hair, clothing or other. wanted: None (decides automatically), False (nothing) or from 0 to 1 (how much of the height, from the bottom up). mark: points of the "sways" group or None."""
    n = len(P); viz = neighbors(n, faces); nothing = [False] * n
    return nothing if wanted is False else with_trinkets(P, viz, decide(P, viz, gap, head, way, wanted, mark, bones, nothing))
def decide(P, viz, gap, head, way, wanted, mark, bones, nothing):
    n = len(P)
    if mark is not None: return truly_loose(P, viz, mark, False)
    if wanted is not None: z0, z1 = min(p.z for p in P), max(p.z for p in P); return truly_loose(P, viz, [p.z < z0 + (z1 - z0) * wanted for p in P], False)
    if way == 'hair': return truly_loose(P, viz, [not c or f > .035 for c, f in zip(head, gap)], True)
    if way != 'clothing': return nothing
    # clothing: cloth that, between the legs, stays as far forward (or back) as over them is a skirt; the cloth of pants goes back in
    h, u = Vector(bones['Hips']), Vector(bones['LeftUpLeg']); z0 = h.z + (u.z - h.z) * .3; sun = list(nothing)
    for g in chunks(range(n), viz):
        bottom = [i for i in g if P[i].z < u.z - .05]
        if not bottom or max((P[i] - P[g[0]]).length for i in g) < TRINKET: continue
        if any((P[i].x - h.x) * (P[j].x - h.x) <= 0 and abs((P[i].y + P[j].y) / 2 - h.y) > .65 * max(abs(P[q].y - h.y) for q in bottom if abs(P[q].z - P[i].z) < .02) for i in bottom for j in viz[i] if P[j].z < u.z - .05):
            for i in g: sun[i] = P[i].z < z0
    return truly_loose(P, viz, sun, True)
def clothing_weights(P, faces, W, sun, bones):
    """Loose cloth does not copy the closest skin (it would tear between the legs): it inherits from the attached part and, below the hips, follows the legs a little."""
    viz = neighbors(len(P), faces); W = [dict(w) for w in W]; h, u, k = (Vector(bones[x]) for x in ('Hips', 'LeftUpLeg', 'LeftLeg'))
    for g in chunks([i for i, x in enumerate(sun) if x], viz):
        _, order, top, source = down(P, viz, g)
        if not source: continue
        rx = max(max(abs(P[i].x - h.x) for i in g), .02)
        for i in order:
            w = defaultdict(float)
            for j, x in top[i]:
                for b, y in W[j].items(): w[b] += x * y
            W[i] = dict(w)
        for i in order:
            t = (h.z - P[i].z) / (h.z - k.z)
            if t <= 0: continue
            m, wl, x = soft(t * 2), .8 * soft(t * 2), soft((P[i].x - h.x) / (2 * rx) + .5); w = defaultdict(float)
            for b, y in W[i].items(): w[b] += y * (1 - m)
            for b, y in (('Hips', 1 - wl), ('LeftUpLeg', wl * x), ('RightUpLeg', wl * (1 - x))): w[b] += y * m
            W[i] = dict(w)
    for i, w in enumerate(W): q = sorted(((b, x) for b, x in w.items() if x > 1e-4), key=lambda x: -x[1])[:4]; t = sum(x for _, x in q); W[i] = {b: x / t for b, x in q}
    return W

def spread(pts, step, maximum, long):
    """Picks points spread out, with a distance of about `step` between them."""
    c = pts.mean(0); r = np.linalg.norm(pts - c, axis=1).max()
    if r < max(step * .6, min(long * .25, .075)): return c[None]
    s = [pts[np.linalg.norm(pts - c, axis=1).argmax()]]; d = np.linalg.norm(pts - s[0], axis=1)
    while len(s) < maximum and d.max() > step * .75: s.append(pts[d.argmax()]); d = np.minimum(d, np.linalg.norm(pts - s[-1], axis=1))
    s = np.array(s)
    for _ in range(12):      # adjusts: each goes to the middle of its own, like a well divided board
        q = np.linalg.norm(pts[:, None] - s[None], axis=2).argmin(1); s = np.array([pts[q == k].mean(0) if (q == k).any() else s[k] for k in range(len(s))])
    return s
def in_place(x, d, w, d0):
    """Average of the points around distance d0, corrected so the tip does not shrink."""
    W = w / w.sum(); dx = d - d0; md = (W * dx).sum(); mx = (W[:, None] * x).sum(0); v = (W * (dx - md) ** 2).sum()
    if v < 1e-10: return mx, x - mx
    b = (W[:, None] * (dx - md)[:, None] * (x - mx)).sum(0) / v; return mx - b * md, x - (mx + (dx - md)[:, None] * b)
def chains(name, P, faces, base, sun, cfg):
    """base: weights by bone name. Returns the new weights (spring bone by name) and the spring.
    cfg: freq, damping, cone (optional; without them, by the length), body (how much the hair tip follows the back)."""
    n = len(P); viz = neighbors(n, faces); A = np.array([tuple(p) for p in P]); sun = list(sun); trinkets = []
    for g in chunks(range(n), viz):      # fully loose chunk: a trinket, or a lock attached by its upper part
        if not all(sun[i] for i in g): continue
        z = [P[i].z for i in g]
        if max((P[i] - P[g[0]]).length for i in g) < TRINKET: trinkets.append(g); continue
        for i in g: sun[i] = P[i].z < max(z) - .12 * (max(z) - min(z))
    for g in trinkets:
        for i in g: sun[i] = False
    cs = []      # (points, d, S, joints)
    for g in chunks([i for i in range(n) if sun[i]], viz):
        d, order, top, source = down(P, viz, g)
        if not source or max(d[i] for i in order) < SHORT * .6: continue
        S = {j: A[j] for j in source}
        for i in order: S[i] = sum(S[j] * x for j, x in top[i])
        g = np.array(order); dg = np.array([d[i] for i in order]); Sg = np.array([S[i] for i in order]); s = spread(Sg, WIDTH, MAXIMUM, dg.max()); q = np.linalg.norm(Sg[:, None] - s[None], axis=2).argmin(1)
        L = np.array([np.percentile(dg[q == k], 97) if (q == k).sum() > 2 else 0 for k in range(len(s))]); valid = L >= SHORT * .6      # with slack: on the other body the same lock may be shorter
        if valid.any(): cs.append(dict(g=g, d=dg, S=Sg, s=s[valid], L=L[valid]))
    if not cs: return base, None
    Lm = max(c['L'].max() for c in cs); J = int(min(max(round(Lm / .075) + 1, 3), 5)); T0 = .18; T = [T0 + (1 - T0) * k / (J - 1) for k in range(J)]
    for c in cs:
        dist = np.linalg.norm(c['S'][:, None] - c['s'][None], axis=2); c['dist'] = dist; width = max(np.median(np.sort(dist, 1)[:, 0]) * 2.2, .006); K = len(c['s']); c['pos'] = np.zeros((K, J, 3)); c['radius'] = np.zeros((K, J)); c['base'] = [[None] * J for _ in range(K)]
        for k in range(K):
            h = max(c['L'][k] / (J - 1) * .4, .008)
            for j, t in enumerate(T):
                w = np.exp(-(dist[:, k] / width) ** 2) * np.exp(-((c['d'] - c['L'][k] * t) / h) ** 2) + 1e-30; c['pos'][k, j], leftover = in_place(A[c['g']], c['d'], w, c['L'][k] * t); W = w / w.sum()
                e = np.sort(np.linalg.eigvalsh((leftover * W[:, None]).T @ leftover)); c['radius'][k, j] = min(max(math.sqrt(max(2 * e[1], 0)), .002), .045); b = defaultdict(float)
                for i, x in zip(c['g'], W):
                    if x > 1e-4:
                        for o, y in base[i].items(): b[o] += x * y
                c['base'][k][j] = dict(b)
    # locks that start and end together sway together; if there are too many chains, merges the closest ones
    all_items = [(ci, k) for ci, c in enumerate(cs) for k in range(len(c['s']))]; key = np.array([np.concatenate([cs[ci]['pos'][k, 0], cs[ci]['pos'][k, -1]]) for ci, k in all_items]); group = list(range(len(all_items)))
    while True:
        ids = sorted(set(group)); m = {a: key[[i for i, x in enumerate(group) if x == a]].mean(0) for a in ids}; pairs = [(np.linalg.norm(m[a] - m[b]), a, b) for x, a in enumerate(ids) for b in ids[x + 1:]]
        if not pairs or (min(pairs)[0] > .03 and len(ids) <= MAXIMUM): break
        _, a, b = min(pairs); group = [a if x == b else x for x in group]
    ids = sorted(set(group)); new_one = {a: i for i, a in enumerate(ids)}; num = {x: new_one[g] for x, g in zip(all_items, group)}; corr = []; L = float(np.average(np.concatenate([c['L'] for c in cs]), weights=np.concatenate([c['L'] for c in cs])))      # the whole piece at the same pace
    for a, i in new_one.items():
        mine = [(cs[ci], k) for (ci, k), x in zip(all_items, group) if x == a]; pesa = np.array([c['L'][k] for c, k in mine]); pesa = pesa / pesa.sum(); c_ = []
        for j in range(J):
            b = defaultdict(float)
            for p, (c, k) in zip(pesa, mine):
                for o, y in c['base'][k][j].items(): b[o] += y * p
            pos = sum(p * c['pos'][k, j] for p, (c, k) in zip(pesa, mine)); wide = max(np.linalg.norm(c['pos'][k, j] - pos) for c, k in mine); b4 = sorted(b.items(), key=lambda x: -x[1])[:4]; tt = sum(y for _, y in b4)
            c_.append(dict(bone=f'spring_{name}_{i:02d}_{j}', pos=Vector(pos), radius=float(min(wide + max(c['radius'][k, j] for c, k in mine), .045)), follows={'mixamorig:' + o: y / tt for o, y in b4}))
        corr.append(c_)
    leaf = []      # neighboring chain and gap size: there is cloth between the two, the leg does not pass
    for k, c in enumerate(corr):
        v = sorted((max((a_['pos'] - b_['pos']).length for a_, b_ in zip(c, o)), q) for q, o in enumerate(corr) if q != k)[:2]; v = [x for x in v if x[0] < WIDTH * 3]; leaf.append([v[0][1], round(v[-1][0] * .7, 4)] if v else None)
    spring = dict(freq=cfg.get('freq') or round(min(max(.85 / math.sqrt(L), 1.3), 2.8), 1), damping=cfg.get('damping', .38), cone=cfg.get('cone') or round(min(max(12 + L * 75, 16), 36)), leaf=leaf, chains=corr)
    # weights: top to bottom between the joints, sideways between the two nearest chains
    weights = [dict(w) for w in base]
    for ci, c in enumerate(cs):
        K = len(c['s'])
        for x, i in enumerate(c['g']):
            o = np.argsort(c['dist'][x])[:3]; D = c['dist'][x][o]
            if K == 1: sides = [(0, 1.0)]
            else: end = D[2] if K > 2 else D[0] + D[1] + 1e-9; a, b = max(end - D[0], 0), max(end - D[1], 0); s = a + b or 1; sides = [(int(o[0]), a / s), (int(o[1]), b / s)] if a + b else [(int(o[0]), 1.0)]
            w = defaultdict(float)
            for k, y in sides:
                t = min(c['d'][x] / c['L'][k], 1); m = soft(t / T0); j = min(int(max(t - T0, 0) / (1 - T0) * (J - 1)), J - 2); f = min(max(t - T[j], 0) / (T[j + 1] - T[j]), 1); q = corr[num[ci, k]]
                for b, z in base[i].items(): w[b] += z * (1 - m) * y
                w[q[j]['bone']] += (1 - f) * m * y; w[q[j + 1]['bone']] += f * m * y
            w4 = sorted(((b, y) for b, y in w.items() if y > 1e-4), key=lambda y: -y[1])[:4]; tt = sum(y for _, y in w4); weights[i] = {b: y / tt for b, y in w4}
    if trinkets:      # each trinket as a whole copies the cloth point nearest to it
        rest = np.array(sorted(set(range(n)) - {i for g in trinkets for i in g}))
        for g in trinkets:
            i = int(rest[np.linalg.norm(A[rest] - A[g].mean(0), axis=1).argmin()]) if len(rest) else g[0]
            for v in g: weights[v] = dict(weights[i])
    return weights, spring
