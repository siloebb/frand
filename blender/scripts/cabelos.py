"""Cabelos feitos por receita (blender/partes/cabelo-*.json), para qualquer corpo. Quatro partes que se misturam: base, frente, lados e tras.
A base veste a cabeca ("linha" = ate onde desce em cada lado); as outras sao mechas grossas por cima. As combinacoes com nome moram em blender/penteados.json.

Tudo e medido por angulos em volta da cabeca: az = para que lado (0 = frente, 90 = lado esquerdo dele, 180 = atras), e = altura (90 = topo, 0 = meio).
Cada grupo de mechas: n, az [de, ate], junta (< 1: nascem mais juntas no alto), e [raiz, ponta], gira e varia (graus), h [distancia da pele na raiz, na ponta],
larg, esp (largura e grossura), ponta (maior = mais cheia ate o fim), raiz (grossura no comeco).
"lados" no lugar de "az": mechas em pares, uma de cada lado (n = 2 x quantos angulos).
"cai": depois da ponta, desce solta ate um lugar entre a cabeca (0) e o quadril (1). "corpo": quanto o fim acompanha o tronco em vez da cabeca.
"sobe": antes de cair, a mecha sobe um pouco. "passos": em quantos pedacos a queda e dividida.
"mola": a parte que cai balanca (ver molas.py).
"elastico": grossura do anel que prende a mecha, na raiz da parte que cai."""
import math
from mathutils import Vector
from mathutils.bvhtree import BVHTree

NA, NE = 72, 37      # grade de medidas da cabeca: 5 em 5 graus
def suave(x): x = min(max(x, 0), 1); return x * x * (3 - 2 * x)

class Cabeca:
    """Distancia do centro ate a pele, em qualquer direcao. As orelhas ficam de fora."""
    def __init__(s, ctx):
        bm, CL = ctx['bm'], ctx['bm'].faces.layers.int['classe']; parte = lambda f: ctx['nomes'][f[CL]].split('_')[0]
        fs = [f for f in bm.faces if parte(f) in ('cabeca', 'olho', 'nariz', 'boca', 'pescoco')]; vs = [v.co.copy() for v in bm.verts]
        bvh = BVHTree.FromPolygons(vs, [[v.index for v in f.verts] for f in fs]); topo = max(v.co.z for f in fs for v in f.verts)
        z = ctx['cabeca']('Head').z; s.c = Vector((0, .003, z + (topo - z) * .5)); s.R = [[None] * NE for _ in range(NA)]
        for i in range(NA):
            for j in range(NE):
                h = bvh.ray_cast(s.c, s.direcao(i * 360 / NA, j * 5 - 90)); s.R[i][j] = h[3] if h[0] is not None and h[3] < .22 else None
        falta = [(i, j) for i in range(NA) for j in range(NE) if s.R[i][j] is None]; media = sum(x for l in s.R for x in l if x) / sum(1 for l in s.R for x in l if x)
        for i, j in falta: s.R[i][j] = media
        for _ in range(300):      # onde nao ha pele (orelha), emenda com a vizinhanca
            for i, j in falta:
                v = [s.R[(i + 1) % NA][j], s.R[i - 1][j]] + [s.R[i][k] for k in (j - 1, j + 1) if 0 <= k < NE]; s.R[i][j] = sum(v) / len(v)
    def direcao(s, az, e): a, b = math.radians(az), math.radians(e); return Vector((math.sin(a) * math.cos(b), -math.cos(a) * math.cos(b), math.sin(b)))
    def ponto(s, az, e, h=0):
        if e > 90: az, e = az + 180, 180 - e
        x, y = (az % 360) * NA / 360, (max(e, -90) + 90) / 5; i, j = int(x) % NA, min(int(y), NE - 2); fx, fy = x - int(x), y - j; k = (i + 1) % NA
        r = (s.R[i][j] * (1 - fx) + s.R[k][j] * fx) * (1 - fy) + (s.R[i][j + 1] * (1 - fx) + s.R[k][j + 1] * fx) * fy
        return s.c + s.direcao(az, e) * (r + h)

def fazer(ctx, slot, variante, r):
    if 'cabeca_medida' not in ctx: ctx['cabeca_medida'] = Cabeca(ctx)
    cb, G, mat = ctx['cabeca_medida'], ctx['G'], 'tecido_' + slot; pts, faces, uvs, pesos = [], [], [], []; cab = {G['Head']: 1.0}
    def face(f, u): faces.append((f, mat)); uvs.append(u)
    # ---- base ----
    if r.get('linha'):
        L, M, T, esp = r['linha'], 48, 10, r['espessura']
        def linha(az):
            a = abs((az + 180) % 360 - 180); k = next(i for i in range(1, len(L)) if a <= L[i][0]); (x0, y0), (x1, y1) = L[k - 1], L[k]
            return y0 + (y1 - y0) * suave((a - x0) / (x1 - x0))
        pts.append(cb.ponto(0, 90, esp)); aneis = []
        for t in list(range(1, T + 1)) + [T + 1]:
            aneis.append([]); f = min(t, T) / T
            for m in range(M):
                az = 360 * m / M; e = 90 + (linha(az) - 90) * f; aneis[-1].append(len(pts)); pts.append(cb.ponto(az, e, .001 if t > T else esp * (1 - .4 * f ** 6)))
        for m in range(M):
            q = (m + 1) % M; face([0, aneis[0][m], aneis[0][q]], [(.5, .5)] * 3)
            for l_, (a, b) in enumerate(zip(aneis, aneis[1:])): face([a[m], b[m], b[q], a[q]], [(m / M, l_ / T), (m / M, (l_ + 1) / T), ((m + 1) / M, (l_ + 1) / T), ((m + 1) / M, l_ / T)])
        pesos += [dict(cab) for _ in pts]
    # ---- mechas ----
    zc, zq = ctx['cabeca']('Head').z, ctx['cabeca']('Hips').z; molas, num, S = {}, 0, 8
    for g in r['mechas']:
        n = g['n']
        for i in range(n):
            f = i / (n - 1) if n > 1 else 0; az = (g['lados'][i // 2] * (1 if i % 2 else -1)) if 'lados' in g else g['az'][0] + (g['az'][1] - g['az'][0]) * f
            meio = 0 if 'lados' in g or max(map(abs, g['az'])) <= 100 else 180; sobe = g.get('varia', 0) * (1 if i % 2 else -1); vira = az + g.get('gira', 0)
            az0 = meio + (az - meio) * g.get('junta', 1); e0, e1 = g['e'][0], g['e'][1] + sobe; h0, h1 = g['h']; K = 9
            P = [cb.ponto(az0 + (vira - az0) * k / K, e0 + (e1 - e0) * k / K, h0 + (h1 - h0) * (k / K) ** 1.3) for k in range(K + 1)]
            cai, ini = g.get('cai'), None
            if cai:      # desce solta, sem chegar mais perto do eixo do corpo do que ja esta
                ini = len(P) - 1; fim = zc + (zq - zc) * cai['ate']; fora = Vector((P[-1].x - cb.c.x, P[-1].y - cb.c.y, 0)).normalized(); p0 = P[-1].copy(); N = cai.get('passos', 8)
                for k in range(1, N + 1):
                    t = k / N; P.append(p0 + fora * (cai['abre'] * math.sin(t * math.pi * .5)) + Vector((0, 0, (fim - sobe * .0015 - p0.z) * t + cai.get('sobe', 0) * 6.75 * t * (1 - t) ** 2)))
                for _ in range(3): P = [P[0]] + [(P[k - 1] + P[k] * 2 + P[k + 1]) / 4 for k in range(1, len(P) - 1)] + [P[-1]]
            comp = [0]
            for a, b in zip(P, P[1:]): comp.append(comp[-1] + (b - a).length)
            U = [c / comp[-1] for c in comp]; js = []
            if g.get('mola'):
                chv = f'{num:02d}'; num += 1
                for k, t in enumerate(g['mola']['juntas']):
                    u = U[ini] + (1 - U[ini]) * t; x = next(y for y in range(1, len(U)) if U[y] >= u - 1e-9); ff = (u - U[x - 1]) / (U[x] - U[x - 1]); w = cai['corpo'] * t
                    gro = min(1, g.get('raiz', .55) + u * 1.6) * max(0, 1 - max(0, (u - .4) / .6) ** g.get('ponta', 1.8))
                    js.append((u, dict(raio=min(g['larg'], g['esp']) * .5 * gro, osso=f'mola_{slot}_{variante}_{chv}_{k}', pos=P[x - 1].lerp(P[x], ff), segue={'mixamorig:Head': 1 - w, **({'mixamorig:Spine2': w} if w else {})})))
                m = {k: v for k, v in g['mola'].items() if k != 'juntas'}; molas.setdefault(str(m), dict(**m, correntes=[]))['correntes'].append([j for _, j in js])
            def peso(u):
                if not js or u <= js[0][0]: return dict(cab)
                k = max(x for x in range(len(js)) if js[x][0] <= u + 1e-9)
                if k == len(js) - 1: return {js[k][1]['osso']: 1.0}
                q = (u - js[k][0]) / (js[k + 1][0] - js[k][0]); return {js[k][1]['osso']: 1 - q, js[k + 1][1]['osso']: q}
            ant = None
            for k in range(len(P)):
                tg = (P[min(k + 1, len(P) - 1)] - P[max(k - 1, 0)]).normalized(); rad = P[k] - cb.c
                if cai and k > ini: rad = Vector((rad.x, rad.y, 0))
                nn = (rad - tg * rad.dot(tg)).normalized(); bb = tg.cross(nn); u = U[k]
                gros = min(1, g.get('raiz', .55) + u * 1.6) * max(0, 1 - max(0, (u - .4) / .6) ** g.get('ponta', 1.8))
                if k == len(P) - 1:
                    pts.append(P[k]); pesos.append(peso(1)); x = len(pts) - 1
                    for s_ in range(S): face([ant[s_], x, ant[(s_ + 1) % S]], [(s_ / S, U[k - 1]), (s_ / S, 1), ((s_ + 1) / S, U[k - 1])])
                    break
                an = []
                for s_ in range(S):
                    q = 2 * math.pi * s_ / S; an.append(len(pts)); pts.append(P[k] + bb * (math.cos(q) * g['larg'] * .5 * gros) + nn * (math.sin(q) * g['esp'] * .5 * gros)); pesos.append(peso(u))
                if ant is None: face(list(reversed(an)), [(0, 0)] * S)
                else:
                    for s_ in range(S): t_ = (s_ + 1) % S; face([ant[s_], an[s_], an[t_], ant[t_]], [(s_ / S, U[k - 1]), (s_ / S, u), ((s_ + 1) / S, u), ((s_ + 1) / S, U[k - 1])])
                ant = an
                if g.get('elastico') and k == ini:      # anel gordinho em volta da mecha
                    tb, R_, r_ = [], 24, g['elastico']
                    for a_ in range(R_):
                        q = 2 * math.pi * a_ / R_; dr = bb * math.cos(q) + nn * math.sin(q); m_ = P[k] + bb * (math.cos(q) * (g['larg'] * .5 * gros + r_ * .3)) + nn * (math.sin(q) * (g['esp'] * .5 * gros + r_ * .3)); tb.append([])
                        for c_ in range(6):
                            w = 2 * math.pi * c_ / 6; tb[-1].append(len(pts)); pts.append(m_ + dr * (math.cos(w) * r_) + tg * (math.sin(w) * r_ * 1.5)); pesos.append(peso(u))
                    for a_ in range(R_):
                        for c_ in range(6):
                            x, y = (a_ + 1) % R_, (c_ + 1) % 6; faces.append(([tb[a_][c_], tb[x][c_], tb[x][y], tb[a_][y]], 'tecido+elastico')); uvs.append([(a_ / R_, c_ / 6), ((a_ + 1) / R_, c_ / 6), ((a_ + 1) / R_, (c_ + 1) / 6), (a_ / R_, (c_ + 1) / 6)])
    return pts, faces, pesos, uvs, list(molas.values()), set()
