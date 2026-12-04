"""Hair made by recipe (blender/parts/hair-*.json), for any body. Four parts that mix: base, front, sides and back.
The base covers the head ("line" = how far it goes down on each side); the others are thick locks on top. The named combinations live in blender/hairstyles.json.

Everything is measured by angles around the head: az = which way (0 = front, 90 = its left side, 180 = back), e = height (90 = top, 0 = middle).
Each group of locks: n, az [from, to], joint (< 1: born closer together at the top), e [root, tip], spin and varia (degrees), h [distance from the skin at the root, at the tip],
width, thickness, tip (larger = fuller to the end), root (thickness at the start).
"sides" instead of "az": locks in pairs, one on each side (n = 2 x how many angles).
"hangs": after the tip, hangs loose down to a place between the head (0) and the hips (1). "body": how much the end follows the torso instead of the head.
"rise": before hanging, the lock rises a bit. "steps": how many pieces the fall is divided into.
"spring": the hanging part sways (see springs.py).
"elastic": thickness of the ring that holds the lock, at the root of the hanging part."""
import math
from mathutils import Vector
from mathutils.bvhtree import BVHTree

NA, NE = 72, 37      # head measuring grid: 5 by 5 degrees
def soft(x): x = min(max(x, 0), 1); return x * x * (3 - 2 * x)

class Head:
    """Distance from the center to the skin, in any direction. Ears are left out."""
    def __init__(s, ctx):
        bm, CL = ctx['bm'], ctx['bm'].faces.layers.int['class_']; part = lambda f: ctx['names'][f[CL]].split('_')[0]
        fs = [f for f in bm.faces if part(f) in ('head', 'eye', 'nose', 'mouth', 'neck')]; vs = [v.co.copy() for v in bm.verts]
        bvh = BVHTree.FromPolygons(vs, [[v.index for v in f.verts] for f in fs]); peak = max(v.co.z for f in fs for v in f.verts)
        z = ctx['head']('Head').z; s.c = Vector((0, .003, z + (peak - z) * .5)); s.R = [[None] * NE for _ in range(NA)]
        for i in range(NA):
            for j in range(NE):
                h = bvh.ray_cast(s.c, s.direction(i * 360 / NA, j * 5 - 90)); s.R[i][j] = h[3] if h[0] is not None and h[3] < .22 else None
        missing = [(i, j) for i in range(NA) for j in range(NE) if s.R[i][j] is None]; mean = sum(x for l in s.R for x in l if x) / sum(1 for l in s.R for x in l if x)
        for i, j in missing: s.R[i][j] = mean
        for _ in range(300):      # where there is no skin (ear), joins with the neighborhood
            for i, j in missing:
                v = [s.R[(i + 1) % NA][j], s.R[i - 1][j]] + [s.R[i][k] for k in (j - 1, j + 1) if 0 <= k < NE]; s.R[i][j] = sum(v) / len(v)
    def direction(s, az, e): a, b = math.radians(az), math.radians(e); return Vector((math.sin(a) * math.cos(b), -math.cos(a) * math.cos(b), math.sin(b)))
    def point(s, az, e, h=0):
        if e > 90: az, e = az + 180, 180 - e
        x, y = (az % 360) * NA / 360, (max(e, -90) + 90) / 5; i, j = int(x) % NA, min(int(y), NE - 2); fx, fy = x - int(x), y - j; k = (i + 1) % NA
        r = (s.R[i][j] * (1 - fx) + s.R[k][j] * fx) * (1 - fy) + (s.R[i][j + 1] * (1 - fx) + s.R[k][j + 1] * fx) * fy
        return s.c + s.direction(az, e) * (r + h)

def make(ctx, slot, variant, r):
    if 'measured_head' not in ctx: ctx['measured_head'] = Head(ctx)
    cb, G, mat = ctx['measured_head'], ctx['G'], 'fabric_' + slot; pts, faces, uvs, weights = [], [], [], []; cab = {G['Head']: 1.0}
    def face(f, u): faces.append((f, mat)); uvs.append(u)
    # ---- base ----
    if r.get('line'):
        L, M, T, esp = r['line'], 48, 10, r['thickness']
        def line(az):
            a = abs((az + 180) % 360 - 180); k = next(i for i in range(1, len(L)) if a <= L[i][0]); (x0, y0), (x1, y1) = L[k - 1], L[k]
            return y0 + (y1 - y0) * soft((a - x0) / (x1 - x0))
        pts.append(cb.point(0, 90, esp)); rings = []
        for t in list(range(1, T + 1)) + [T + 1]:
            rings.append([]); f = min(t, T) / T
            for m in range(M):
                az = 360 * m / M; e = 90 + (line(az) - 90) * f; rings[-1].append(len(pts)); pts.append(cb.point(az, e, .001 if t > T else esp * (1 - .4 * f ** 6)))
        for m in range(M):
            q = (m + 1) % M; face([0, rings[0][m], rings[0][q]], [(.5, .5)] * 3)
            for l_, (a, b) in enumerate(zip(rings, rings[1:])): face([a[m], b[m], b[q], a[q]], [(m / M, l_ / T), (m / M, (l_ + 1) / T), ((m + 1) / M, (l_ + 1) / T), ((m + 1) / M, l_ / T)])
        weights += [dict(cab) for _ in pts]
    # ---- locks ----
    zc, zq = ctx['head']('Head').z, ctx['head']('Hips').z; springs, num, S = {}, 0, 8
    for g in r['locks']:
        n = g['n']
        for i in range(n):
            f = i / (n - 1) if n > 1 else 0; az = (g['sides'][i // 2] * (1 if i % 2 else -1)) if 'sides' in g else g['az'][0] + (g['az'][1] - g['az'][0]) * f
            middle = 0 if 'sides' in g or max(map(abs, g['az'])) <= 100 else 180; rise = g.get('varies', 0) * (1 if i % 2 else -1); flip = az + g.get('spin', 0)
            az0 = middle + (az - middle) * g.get('joint', 1); e0, e1 = g['e'][0], g['e'][1] + rise; h0, h1 = g['h']; K = 9
            P = [cb.point(az0 + (flip - az0) * k / K, e0 + (e1 - e0) * k / K, h0 + (h1 - h0) * (k / K) ** 1.3) for k in range(K + 1)]
            hangs, start = g.get('hangs'), None
            if hangs:      # hangs loose, without getting closer to the body axis than it already is
                start = len(P) - 1; end = zc + (zq - zc) * hangs['until']; outside = Vector((P[-1].x - cb.c.x, P[-1].y - cb.c.y, 0)).normalized(); p0 = P[-1].copy(); N = hangs.get('steps', 8)
                for k in range(1, N + 1):
                    t = k / N; P.append(p0 + outside * (hangs['opens'] * math.sin(t * math.pi * .5)) + Vector((0, 0, (end - rise * .0015 - p0.z) * t + hangs.get('rise', 0) * 6.75 * t * (1 - t) ** 2)))
                for _ in range(3): P = [P[0]] + [(P[k - 1] + P[k] * 2 + P[k + 1]) / 4 for k in range(1, len(P) - 1)] + [P[-1]]
            len_ = [0]
            for a, b in zip(P, P[1:]): len_.append(len_[-1] + (b - a).length)
            U = [c / len_[-1] for c in len_]; js = []
            if g.get('spring'):
                chv = f'{num:02d}'; num += 1
                for k, t in enumerate(g['spring']['joints']):
                    u = U[start] + (1 - U[start]) * t; x = next(y for y in range(1, len(U)) if U[y] >= u - 1e-9); ff = (u - U[x - 1]) / (U[x] - U[x - 1]); w = hangs['body'] * t
                    gro = min(1, g.get('root', .55) + u * 1.6) * max(0, 1 - max(0, (u - .4) / .6) ** g.get('tip', 1.8))
                    js.append((u, dict(radius=min(g['width'], g['esp']) * .5 * gro, bone=f'spring_{slot}_{variant}_{chv}_{k}', pos=P[x - 1].lerp(P[x], ff), follows={'mixamorig:Head': 1 - w, **({'mixamorig:Spine2': w} if w else {})})))
                m = {k: v for k, v in g['spring'].items() if k != 'joints'}; springs.setdefault(str(m), dict(**m, chains=[]))['chains'].append([j for _, j in js])
            def weight(u):
                if not js or u <= js[0][0]: return dict(cab)
                k = max(x for x in range(len(js)) if js[x][0] <= u + 1e-9)
                if k == len(js) - 1: return {js[k][1]['bone']: 1.0}
                q = (u - js[k][0]) / (js[k + 1][0] - js[k][0]); return {js[k][1]['bone']: 1 - q, js[k + 1][1]['bone']: q}
            ant = None
            for k in range(len(P)):
                tg = (P[min(k + 1, len(P) - 1)] - P[max(k - 1, 0)]).normalized(); rad = P[k] - cb.c
                if hangs and k > start: rad = Vector((rad.x, rad.y, 0))
                nn = (rad - tg * rad.dot(tg)).normalized(); bb = tg.cross(nn); u = U[k]
                gros = min(1, g.get('root', .55) + u * 1.6) * max(0, 1 - max(0, (u - .4) / .6) ** g.get('tip', 1.8))
                if k == len(P) - 1:
                    pts.append(P[k]); weights.append(weight(1)); x = len(pts) - 1
                    for s_ in range(S): face([ant[s_], x, ant[(s_ + 1) % S]], [(s_ / S, U[k - 1]), (s_ / S, 1), ((s_ + 1) / S, U[k - 1])])
                    break
                an = []
                for s_ in range(S):
                    q = 2 * math.pi * s_ / S; an.append(len(pts)); pts.append(P[k] + bb * (math.cos(q) * g['width'] * .5 * gros) + nn * (math.sin(q) * g['esp'] * .5 * gros)); weights.append(weight(u))
                if ant is None: face(list(reversed(an)), [(0, 0)] * S)
                else:
                    for s_ in range(S): t_ = (s_ + 1) % S; face([ant[s_], an[s_], an[t_], ant[t_]], [(s_ / S, U[k - 1]), (s_ / S, u), ((s_ + 1) / S, u), ((s_ + 1) / S, U[k - 1])])
                ant = an
                if g.get('elastic') and k == start:      # plump ring around the lock
                    tb, R_, r_ = [], 24, g['elastic']
                    for a_ in range(R_):
                        q = 2 * math.pi * a_ / R_; dr = bb * math.cos(q) + nn * math.sin(q); m_ = P[k] + bb * (math.cos(q) * (g['width'] * .5 * gros + r_ * .3)) + nn * (math.sin(q) * (g['esp'] * .5 * gros + r_ * .3)); tb.append([])
                        for c_ in range(6):
                            w = 2 * math.pi * c_ / 6; tb[-1].append(len(pts)); pts.append(m_ + dr * (math.cos(w) * r_) + tg * (math.sin(w) * r_ * 1.5)); weights.append(weight(u))
                    for a_ in range(R_):
                        for c_ in range(6):
                            x, y = (a_ + 1) % R_, (c_ + 1) % 6; faces.append(([tb[a_][c_], tb[x][c_], tb[x][y], tb[a_][y]], 'fabric+elastic')); uvs.append([(a_ / R_, c_ / 6), ((a_ + 1) / R_, c_ / 6), ((a_ + 1) / R_, (c_ + 1) / 6), (a_ / R_, (c_ + 1) / 6)])
    return pts, faces, weights, uvs, list(springs.values()), set()
