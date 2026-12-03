"""Roupas feitas da superficie do proprio corpo, pela receita em blender/partes/*.json (serve para qualquer corpo).

Cada roupa: pega as partes do corpo, corta reto com planos medidos por ossos, afasta da pele (camada), alisa e faz a barra.
Os pesos sao os da pele embaixo: a roupa acompanha a animacao e os controles de corpo sozinha.
"cobre": partes da pele que somem enquanto a roupa esta vestida (so as que ficam 100% por baixo)."""
import bpy, bmesh, math
from collections import defaultdict
from mathutils import Vector, Matrix
from mathutils.kdtree import KDTree

LADOS = {'E': ('Left', 1), 'D': ('Right', -1)}
FOLGA = .03      # a pele so some a partir de 3 cm para dentro da barra
def chave(c): return tuple(round(x, 5) for x in c)
def suave(x): x = min(max(x, 0), 1); return x * x * (3 - 2 * x)

def fazer(ctx, slot, variante, r):
    """ctx: bm (malha base com a camada inteira 'classe'), nomes das classes, cabeca(osso), normal(co), afasta(camada)"""
    bm = ctx['bm'].copy(); CL = bm.faces.layers.int['classe']; nomes = ctx['nomes']; dl = bm.verts.layers.deform.verify(); uvl = bm.loops.layers.uv.active
    parte = lambda f: nomes[f[CL]].split('_')[0]; lado = lambda f: (nomes[f[CL]].split('_') + [''])[1]
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if parte(f) not in r['partes']], context='FACES')
    osso = lambda n, s: ctx['cabeca'](n if n.startswith(('Left', 'Right')) or n in ('Hips', 'Spine', 'Spine1', 'Spine2', 'Neck', 'Head') else LADOS[s][0] + n)
    planos = []
    for c in r['cortes']:
        com_lado = any(p in ('braco', 'antebraco', 'mao', 'coxa', 'canela', 'pe') for p in c['em'])
        for s in (LADOS if com_lado else ('',)):
            a, b = osso(c['de'], s), osso(c['para'], s); p = a.lerp(b, c['t'])
            n = (b - a).normalized()      # 'antes' = do lado do osso 'de'; 'depois' = do lado do osso 'para'
            if c.get('normal') == 'z': n = Vector((0, 0, 1 if n.z > 0 else -1))
            if c.get('inclina'): n = Matrix.Rotation(math.radians(c['inclina']), 3, 'X') @ n      # decote: mais baixo na frente
            fica = {'antes': -1, 'depois': 1}[c['fica']]
            do_corte = lambda f: parte(f) in c['em'] and (not s or lado(f) == s)
            geom = list({x for f in bm.faces if do_corte(f) for x in (*f.verts, *f.edges, f)})
            bmesh.ops.bisect_plane(bm, geom=geom, plane_co=p, plane_no=n, dist=1.5e-3)
            fora = [f for f in bm.faces if do_corte(f) and (f.calc_center_median() - p).dot(n) * fica < 0]
            bmesh.ops.delete(bm, geom=fora, context='FACES')
            planos.append((c, s, p, n))
    # pedacinhos soltos
    falta = set(bm.faces); lixo = []
    while falta:
        pilha = [falta.pop()]; ilha = list(pilha)
        while pilha:
            for e in pilha.pop().edges:
                for g in e.link_faces:
                    if g in falta: falta.remove(g); pilha.append(g); ilha.append(g)
        if len(ilha) < 12: lixo += ilha
    bmesh.ops.delete(bm, geom=lixo, context='FACES')
    bmesh.ops.holes_fill(bm, edges=[e for e in bm.edges if e.is_boundary], sides=6)      # furinhos da malha original
    bm.verts.index_update(); bm.verts.ensure_lookup_table()
    base = [v.co.copy() for v in bm.verts]; nor = [ctx['normal'](c) for c in base]; d = ctx['afasta'](r['camada'])
    quanto = [d] * len(base)
    for c, s, p, n in planos:
        if not c.get('abre'): continue
        for v in bm.verts:
            fs = [f for f in v.link_faces if parte(f) in c['em'] or parte(f) in ('torso', 'quadril')]
            if not fs or (s and not any(lado(f) == s for f in v.link_faces)): continue
            quanto[v.index] += c['abre'] * suave(1 - abs((v.co - p).dot(n)) / c['faixa'])
    P = [c + n * q for c, n, q in zip(base, nor, quanto)]
    # pele que pode sumir: a que tem roupa por cima e esta longe da barra. Saia nao conta: da para ver por baixo.
    beira = [v.co for v in bm.verts if any(e.is_boundary for e in v.link_edges)]
    kb = KDTree(len(beira)); [kb.insert(c, i) for i, c in enumerate(beira)]; kb.balance()
    coberta = set() if r.get('saia') else {chave(c) for c in base if kb.find(c)[2] > FOLGA}
    viz = [[e.other_vert(v).index for e in v.link_edges] for v in bm.verts]; barra = {v.index for e in bm.edges if e.is_boundary for v in e.verts}
    viz_b = defaultdict(list)
    for e in bm.edges:
        if e.is_boundary: a, b = (v.index for v in e.verts); viz_b[a].append(b); viz_b[b].append(a)
    # a barra fica sempre reta: cada ponto dela volta para o plano do corte
    reta = {}
    for i in barra:
        for c, s, p, n in planos:
            if abs((base[i] - p).dot(n)) < 2e-3 and (not s or any(lado(f) == s for f in bm.verts[i].link_faces)): reta[i] = (p, n)
    def endireita(P):
        for i, (p, n) in reta.items():      # desliza rente a pele (senao, onde a pele e paralela ao corte, a barra afunda nela)
            t = n - nor[i] * n.dot(nor[i]); k = t.length_squared
            if k > .2: m_ = t * ((P[i] - p).dot(n) / k); P[i] = P[i] - (m_ if m_.length < .008 else m_.normalized() * .008)
    endireita(P)
    for _ in range(r.get('alisa', 0)):      # tecido nao marca cada dobra da pele; mas nunca entra nela
        Q = []
        for i, p in enumerate(P):
            vs = viz_b[i] if i in barra else viz[i]
            q = p.lerp(sum((P[j] for j in vs), Vector()) / len(vs), .5)
            falta_ = quanto[i] * .85 - (q - base[i]).dot(nor[i])
            Q.append(q + nor[i] * falta_ if falta_ > 0 else q)
        P = Q; endireita(P)
    for p in P:
        if p.z < 0: p.z = 0      # sola no chao
    pts = list(P); pesos = []
    for v in bm.verts:
        w = sorted(v[dl].items(), key=lambda x: -x[1])[:4]; t = sum(x for _, x in w) or 1; pesos.append({g: x / t for g, x in w})
    mat = 'tecido_' + slot; faces, uvs = [], []
    for f in bm.faces: faces.append(([v.index for v in f.verts], mat)); uvs.append([l[uvl].uv.copy() for l in f.loops])
    borda = [(l.vert.index, l.link_loop_next.vert.index) for e in bm.edges if e.is_boundary for l in e.link_loops]
    sk, molas = r.get('saia'), None
    if sk:      # continua a barra de baixo em aneis, para fora
        zm = sum(P[a].z for a, _ in borda) / len(borda); baixo = [(a, b) for a, b in borda if P[a].z < zm]
        ids = {a for a, _ in baixo}; aneis = [dict((i, i) for i in ids)]; alvo = (osso(sk['de'], 'E').lerp(osso(sk['para'], 'E'), sk['t'])).z; cen = sum((P[i] for i in ids), Vector()) / len(ids)
        gE, gD, gH = ctx['G']['LeftUpLeg'], ctx['G']['RightUpLeg'], ctx['G']['Hips']; ant = {i: i for i in ids}
        zt = sum(P[i].z for i in ids) / len(ids); rx = max(abs(P[i].x - cen.x) for i in ids); ry = max(abs(P[i].y - cen.y) for i in ids)
        for k in range(1, sk['aneis'] + 1):
            t = k / sk['aneis']; novo = {}
            for i in ids:
                fora = Vector((P[i].x - cen.x, P[i].y - cen.y, 0)); u = Vector((fora.x / rx, fora.y / ry, 0)); u.normalize()
                redondo = Vector((cen.x + u.x * rx, cen.y + u.y * ry, 0)); q = Vector((P[i].x, P[i].y, 0)).lerp(redondo, suave(t * 2)) + u * (sk['abre'] * t ** sk.get('curva', .8))
                q.z = P[i].z + (alvo - zt) * t
                novo[i] = len(pts); pts.append(q); x = suave((q.x - cen.x) / (2 * rx) + .5); wl = sk['perna'] * suave(t * sk.get('segue', 1.3))
                m_ = suave(t * 2); w = defaultdict(float)      # comeca igual a pele e vai virando quadril + pernas
                for g, y in pesos[i].items(): w[g] += y * (1 - m_)
                for g, y in ((gH, 1 - wl), (gE, wl * x), (gD, wl * (1 - x))): w[g] += y * m_
                w4 = sorted(w.items(), key=lambda y: -y[1])[:4]; tt = sum(y for _, y in w4); pesos.append({g: y / tt for g, y in w4})
            for a, b in baixo:
                faces.append(([ant[b], ant[a], novo[a], novo[b]], mat)); uvs.append([(0, 1 - t), (1, 1 - t), (1, 1), (0, 1)])
            ant = novo; aneis.append(novo)
        if sk.get('mola'): molas = correntes(sk['mola'], f'{slot}_{variante}', aneis, pts, pesos, cen, ctx['G'])
        borda = [(a, b) for a, b in borda if not (a in ids and b in ids)] + [(ant[a], ant[b]) for a, b in baixo]
    # barra: vira para dentro, ate quase a pele
    dentro = {}
    cen_s = sum((pts[a] for a, _ in borda), Vector()) / max(len(borda), 1)
    for a, b in borda:
        for i in (a, b):
            if i in dentro: continue
            if i < len(base): q = base[i] + nor[i] * .0012
            else: u = Vector((pts[i].x - cen_s.x, pts[i].y - cen_s.y, 0)).normalized(); q = pts[i] - u * .004 + Vector((0, 0, .002))
            dentro[i] = len(pts); pts.append(q); pesos.append(dict(pesos[i]))
        faces.append(([b, a, dentro[a], dentro[b]], mat)); uvs.append([(0, 0), (1, 0), (1, 1), (0, 1)])
    bm.free(); return pts, faces, pesos, uvs, molas, coberta


def correntes(m, nome, aneis, pts, pesos, cen, G):
    """Poe ossos de mola nos aneis do pano e passa os pesos para eles. m: correntes, juntas (altura de 0 a 1), freq, amortece, cone."""
    nomes = {i: n for n, i in G.items()}; N, T, K = m['correntes'], m['juntas'], len(aneis) - 1; volta = 2 * math.pi
    ang = lambda i: math.atan2(pts[i].y - cen.y, pts[i].x - cen.x) % volta
    ordem = sorted(aneis[0], key=lambda i: ang(aneis[K][i]))
    def ponto(a, t):      # lugar e pesos num ponto qualquer do pano
        ang_ = [ang(aneis[K][i]) for i in ordem]; k = next((x for x, y in enumerate(ang_) if y > a), 0); i0, i1 = ordem[k - 1], ordem[k]
        vao = (ang_[k] - ang_[k - 1]) % volta or 1; f = ((a - ang_[k - 1]) % volta) / vao; c = min(int(t * K), K - 1); g = t * K - c
        p, w = Vector(), defaultdict(float)
        for x, i in ((1 - f, i0), (f, i1)):
            for y, l in ((1 - g, c), (g, c + 1)):
                v = aneis[l][i]; p += pts[v] * (x * y)
                for b, z in pesos[v].items(): w[b] += z * x * y
        w4 = sorted(w.items(), key=lambda y: -y[1])[:4]; tt = sum(y for _, y in w4)
        return p, {nomes[b]: y / tt for b, y in w4}
    cs = []
    for k in range(N):
        c = []
        for j, t in enumerate(T):
            p, w = ponto(volta * k / N, t); c.append(dict(osso=f'mola_{nome}_{k:02d}_{j}', pos=p, segue={'mixamorig:' + n: y for n, y in w.items()}))
        cs.append(c)
    for l in range(1, K + 1):
        t = l / K; m_ = suave(t / T[0])      # em cima segue o corpo; dali para baixo, so as molas
        j = max([x for x in range(len(T)) if T[x] <= t + 1e-6], default=0); prox = min(j + 1, len(T) - 1)
        f = 0 if t <= T[0] or prox == j else (t - T[j]) / (T[prox] - T[j])
        for i, v in aneis[l].items():
            a = ang(v) / volta * N; k0 = int(a) % N; fa = a - int(a); w = defaultdict(float)
            for b, z in pesos[v].items(): w[b] += z * (1 - m_)
            for x, k in ((1 - fa, k0), (fa, (k0 + 1) % N)):
                for y, q in ((1 - f, j), (f, prox)): w[cs[k][q]['osso']] += x * y * m_
            w4 = sorted(((b, y) for b, y in w.items() if y > 1e-4), key=lambda y: -y[1])[:4]; tt = sum(y for _, y in w4); pesos[v] = {b: y / tt for b, y in w4}
    return dict(freq=m['freq'], amortece=m['amortece'], cone=m['cone'], correntes=cs)
