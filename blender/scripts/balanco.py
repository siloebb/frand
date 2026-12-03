"""Balanco das pecas importadas. Duas etapas:
  quem_solta   ao guardar (importar_peca.py): diz quais pontos da malha ficam soltos
  correntes    ao montar (importadas.py): poe ossos de mola nos pontos soltos (ver molas.py)

A corrente desce da parte presa ate a ponta, seguindo a malha. Mecha fina ganha uma; saia e capa ganham varias, uma ao lado da outra.
Grupo de vertices "balanca" na malha manda em tudo: so os pontos dele soltam."""
import heapq, math
import numpy as np
from collections import defaultdict
from mathutils import Vector

GRUPO = 'balanca'
CURTA = .06          # parte solta menor que isso (o corpo mede 1) nao balanca
LARGURA = .075       # distancia entre correntes vizinhas
MAXIMO = 14          # correntes por peca
ENFEITE = .06        # pedaco separado menor que isso (botao, laco) vai grudado no pano mais perto
def suave(x): x = min(max(x, 0), 1); return x * x * (3 - 2 * x)

def vizinhos(n, faces):
    v = [set() for _ in range(n)]
    for f in faces:
        for a, b in zip(f, f[1:] + f[:1]): v[a].add(b); v[b].add(a)
    return v
def pedacos(ids, viz):
    """Grupos de pontos ligados entre si."""
    falta, r = set(ids), []
    while falta:
        p = [falta.pop()]; g = set(p)
        while p:
            for j in viz[p.pop()]:
                if j in falta: falta.discard(j); g.add(j); p.append(j)
        r.append(sorted(g))
    return sorted(r)
def desce(P, viz, g):
    """Distancia de cada ponto solto ate a parte presa, andando pela malha, e os vizinhos de cima de cada um (com peso)."""
    s = set(g); fonte = {j for i in g for j in viz[i] if j not in s}; d = {j: 0.0 for j in fonte}; fila = [(0.0, j) for j in fonte]; heapq.heapify(fila); ordem = []
    while fila:
        x, i = heapq.heappop(fila)
        if x > d[i]: continue
        if i in s: ordem.append(i)
        for j in viz[i]:
            if j in s and (y := x + (P[i] - P[j]).length) < d.get(j, 1e9): d[j] = y; heapq.heappush(fila, (y, j))
    cima = {}
    for i in ordem:
        w = [(j, ((d[i] - d[j]) / max((P[i] - P[j]).length, 1e-9)) ** 2) for j in viz[i] if j in d and d[j] < d[i]]; t = sum(x for _, x in w) or 1; cima[i] = [(j, x / t) for j, x in w]
    return d, ordem, cima, fonte
def longe_de(P, viz, a):
    """Distancia de cada ponto ate `a`, andando pela malha."""
    d, fila = {a: 0.0}, [(0.0, a)]
    while fila:
        x, i = heapq.heappop(fila)
        if x > d[i]: continue
        for j in viz[i]:
            if (y := x + (P[i] - P[j]).length) < d.get(j, 1e9): d[j] = y; heapq.heappush(fila, (y, j))
    return d
def corte_reto(P, viz, g, fonte, ponta):
    """Mecha: o lado de dentro encosta na cabeca e o de fora nao. Corta as duas na mesma distancia da raiz."""
    d = longe_de(P, viz, ponta); raiz = max(d, key=lambda i: d[i]); d = longe_de(P, viz, raiz); corte = sorted(d[i] for i in fonte)[len(fonte) // 2]
    fatia = sorted(d, key=lambda i: abs(d[i] - corte))[:max(8, len(d) // 12)]; c = sum((P[i] for i in fatia), Vector()) / len(fatia)
    if max((P[i] - c).length for i in fatia) > .09: return g      # larga demais para ser mecha
    return next(p for p in pedacos([i for i, x in d.items() if x > corte], viz) if ponta in p)
def solta_de_verdade(P, viz, sol, cai):
    """Tira os pedacos soltos curtos demais e, se cai, os que nao descem (cabelo espetado)."""
    fica = set()
    for g in pedacos([i for i, x in enumerate(sol) if x], viz):
        d, ordem, _, fonte = desce(P, viz, g)
        if not fonte: fica |= set(g); continue      # pedaco separado: decidido ao montar
        ponta = max(ordem, key=lambda i: d[i]); z = sum(P[i].z for i in fonte) / len(fonte)
        if d[ponta] >= CURTA and (not cai or min(P[i].z for i in g) < z - .03): fica |= set(corte_reto(P, viz, g, fonte, ponta) if cai else g)
    return [i in fica for i in range(len(P))]

def com_enfeites(P, viz, sol):
    """Botao, laco: solta junto com o pano mais perto."""
    gs = pedacos(range(len(P)), viz); tam = lambda g: max((P[i] - P[g[0]]).length for i in g); peq = [g for g in gs if tam(g) < ENFEITE]; resto = [i for g in gs if tam(g) >= ENFEITE for i in g]
    for g in peq if resto else []:
        c = sum((P[i] for i in g), Vector()) / len(g); x = sol[min(resto, key=lambda i: (P[i] - c).length)]
        for i in g: sol[i] = x
    return sol
def quem_solta(P, faces, folga, cabeca, jeito, quer, marca, ossos):
    """cabeca: pontos cuja pele mais perto e a da cabeca. jeito: cabelo, roupa ou outro. quer: None (decide sozinho), False (nada) ou de 0 a 1 (quanto da altura, de baixo para cima). marca: pontos do grupo "balanca" ou None."""
    n = len(P); viz = vizinhos(n, faces); nada = [False] * n
    return nada if quer is False else com_enfeites(P, viz, decide(P, viz, folga, cabeca, jeito, quer, marca, ossos, nada))
def decide(P, viz, folga, cabeca, jeito, quer, marca, ossos, nada):
    n = len(P)
    if marca is not None: return solta_de_verdade(P, viz, marca, False)
    if quer is not None: z0, z1 = min(p.z for p in P), max(p.z for p in P); return solta_de_verdade(P, viz, [p.z < z0 + (z1 - z0) * quer for p in P], False)
    if jeito == 'cabelo': return solta_de_verdade(P, viz, [not c or f > .035 for c, f in zip(cabeca, folga)], True)
    if jeito != 'roupa': return nada
    # roupa: o pano que, entre as pernas, continua tao para a frente (ou para tras) quanto nelas e saia; o da calca volta para dentro
    h, u = Vector(ossos['Hips']), Vector(ossos['LeftUpLeg']); z0 = h.z + (u.z - h.z) * .3; sol = list(nada)
    for g in pedacos(range(n), viz):
        baixo = [i for i in g if P[i].z < u.z - .05]
        if not baixo or max((P[i] - P[g[0]]).length for i in g) < ENFEITE: continue
        if any((P[i].x - h.x) * (P[j].x - h.x) <= 0 and abs((P[i].y + P[j].y) / 2 - h.y) > .65 * max(abs(P[q].y - h.y) for q in baixo if abs(P[q].z - P[i].z) < .02) for i in baixo for j in viz[i] if P[j].z < u.z - .05):
            for i in g: sol[i] = P[i].z < z0
    return solta_de_verdade(P, viz, sol, True)
def pesos_da_roupa(P, faces, W, sol, ossos):
    """Pano solto nao copia a pele mais perto (rasgaria entre as pernas): herda da parte presa e, abaixo do quadril, acompanha um pouco as pernas."""
    viz = vizinhos(len(P), faces); W = [dict(w) for w in W]; h, u, k = (Vector(ossos[x]) for x in ('Hips', 'LeftUpLeg', 'LeftLeg'))
    for g in pedacos([i for i, x in enumerate(sol) if x], viz):
        _, ordem, cima, fonte = desce(P, viz, g)
        if not fonte: continue
        rx = max(max(abs(P[i].x - h.x) for i in g), .02)
        for i in ordem:
            w = defaultdict(float)
            for j, x in cima[i]:
                for b, y in W[j].items(): w[b] += x * y
            W[i] = dict(w)
        for i in ordem:
            t = (h.z - P[i].z) / (h.z - k.z)
            if t <= 0: continue
            m, wl, x = suave(t * 2), .8 * suave(t * 2), suave((P[i].x - h.x) / (2 * rx) + .5); w = defaultdict(float)
            for b, y in W[i].items(): w[b] += y * (1 - m)
            for b, y in (('Hips', 1 - wl), ('LeftUpLeg', wl * x), ('RightUpLeg', wl * (1 - x))): w[b] += y * m
            W[i] = dict(w)
    for i, w in enumerate(W): q = sorted(((b, x) for b, x in w.items() if x > 1e-4), key=lambda x: -x[1])[:4]; t = sum(x for _, x in q); W[i] = {b: x / t for b, x in q}
    return W

def espalha(pts, passo, maximo, comprido):
    """Escolhe pontos espalhados, com uma distancia entre eles de mais ou menos `passo`."""
    c = pts.mean(0); r = np.linalg.norm(pts - c, axis=1).max()
    if r < max(passo * .6, min(comprido * .25, .075)): return c[None]
    s = [pts[np.linalg.norm(pts - c, axis=1).argmax()]]; d = np.linalg.norm(pts - s[0], axis=1)
    while len(s) < maximo and d.max() > passo * .75: s.append(pts[d.argmax()]); d = np.minimum(d, np.linalg.norm(pts - s[-1], axis=1))
    s = np.array(s)
    for _ in range(12):      # acerta: cada um vai para o meio dos seus, como um tabuleiro bem dividido
        q = np.linalg.norm(pts[:, None] - s[None], axis=2).argmin(1); s = np.array([pts[q == k].mean(0) if (q == k).any() else s[k] for k in range(len(s))])
    return s
def no_lugar(x, d, w, d0):
    """Media dos pontos em volta da distancia d0, corrigida para nao encolher na ponta."""
    W = w / w.sum(); dx = d - d0; md = (W * dx).sum(); mx = (W[:, None] * x).sum(0); v = (W * (dx - md) ** 2).sum()
    if v < 1e-10: return mx, x - mx
    b = (W[:, None] * (dx - md)[:, None] * (x - mx)).sum(0) / v; return mx - b * md, x - (mx + (dx - md)[:, None] * b)
def correntes(nome, P, faces, base, sol, cfg):
    """base: pesos por nome de osso. Devolve os pesos novos (osso de mola pelo nome) e a mola.
    cfg: freq, amortece, cone (opcionais; sem eles, pelo comprimento), corpo (quanto a ponta do cabelo acompanha as costas)."""
    n = len(P); viz = vizinhos(n, faces); A = np.array([tuple(p) for p in P]); sol = list(sol); enfeites = []
    for g in pedacos(range(n), viz):      # pedaco todo solto: enfeite, ou mecha presa pela parte de cima
        if not all(sol[i] for i in g): continue
        z = [P[i].z for i in g]
        if max((P[i] - P[g[0]]).length for i in g) < ENFEITE: enfeites.append(g); continue
        for i in g: sol[i] = P[i].z < max(z) - .12 * (max(z) - min(z))
    for g in enfeites:
        for i in g: sol[i] = False
    cs = []      # (pontos, d, S, juntas)
    for g in pedacos([i for i in range(n) if sol[i]], viz):
        d, ordem, cima, fonte = desce(P, viz, g)
        if not fonte or max(d[i] for i in ordem) < CURTA * .6: continue
        S = {j: A[j] for j in fonte}
        for i in ordem: S[i] = sum(S[j] * x for j, x in cima[i])
        g = np.array(ordem); dg = np.array([d[i] for i in ordem]); Sg = np.array([S[i] for i in ordem]); s = espalha(Sg, LARGURA, MAXIMO, dg.max()); q = np.linalg.norm(Sg[:, None] - s[None], axis=2).argmin(1)
        L = np.array([np.percentile(dg[q == k], 97) if (q == k).sum() > 2 else 0 for k in range(len(s))]); vale = L >= CURTA * .6      # folgado: no outro corpo a mesma mecha pode ser mais curta
        if vale.any(): cs.append(dict(g=g, d=dg, S=Sg, s=s[vale], L=L[vale]))
    if not cs: return base, None
    Lm = max(c['L'].max() for c in cs); J = int(min(max(round(Lm / .075) + 1, 3), 5)); T0 = .18; T = [T0 + (1 - T0) * k / (J - 1) for k in range(J)]
    for c in cs:
        dist = np.linalg.norm(c['S'][:, None] - c['s'][None], axis=2); c['dist'] = dist; larg = max(np.median(np.sort(dist, 1)[:, 0]) * 2.2, .006); K = len(c['s']); c['pos'] = np.zeros((K, J, 3)); c['raio'] = np.zeros((K, J)); c['base'] = [[None] * J for _ in range(K)]
        for k in range(K):
            h = max(c['L'][k] / (J - 1) * .4, .008)
            for j, t in enumerate(T):
                w = np.exp(-(dist[:, k] / larg) ** 2) * np.exp(-((c['d'] - c['L'][k] * t) / h) ** 2) + 1e-30; c['pos'][k, j], sobra = no_lugar(A[c['g']], c['d'], w, c['L'][k] * t); W = w / w.sum()
                e = np.sort(np.linalg.eigvalsh((sobra * W[:, None]).T @ sobra)); c['raio'][k, j] = min(max(math.sqrt(max(2 * e[1], 0)), .002), .045); b = defaultdict(float)
                for i, x in zip(c['g'], W):
                    if x > 1e-4:
                        for o, y in base[i].items(): b[o] += x * y
                c['base'][k][j] = dict(b)
    # mechas que saem e terminam juntas balancam juntas; se houver correntes demais, junta as mais proximas
    todas = [(ci, k) for ci, c in enumerate(cs) for k in range(len(c['s']))]; chave = np.array([np.concatenate([cs[ci]['pos'][k, 0], cs[ci]['pos'][k, -1]]) for ci, k in todas]); grupo = list(range(len(todas)))
    while True:
        ids = sorted(set(grupo)); m = {a: chave[[i for i, x in enumerate(grupo) if x == a]].mean(0) for a in ids}; pares = [(np.linalg.norm(m[a] - m[b]), a, b) for x, a in enumerate(ids) for b in ids[x + 1:]]
        if not pares or (min(pares)[0] > .03 and len(ids) <= MAXIMO): break
        _, a, b = min(pares); grupo = [a if x == b else x for x in grupo]
    ids = sorted(set(grupo)); novo = {a: i for i, a in enumerate(ids)}; num = {x: novo[g] for x, g in zip(todas, grupo)}; corr = []; L = float(np.average(np.concatenate([c['L'] for c in cs]), weights=np.concatenate([c['L'] for c in cs])))      # a peca toda no mesmo ritmo
    for a, i in novo.items():
        meus = [(cs[ci], k) for (ci, k), x in zip(todas, grupo) if x == a]; pesa = np.array([c['L'][k] for c, k in meus]); pesa = pesa / pesa.sum(); c_ = []
        for j in range(J):
            b = defaultdict(float)
            for p, (c, k) in zip(pesa, meus):
                for o, y in c['base'][k][j].items(): b[o] += y * p
            pos = sum(p * c['pos'][k, j] for p, (c, k) in zip(pesa, meus)); larga = max(np.linalg.norm(c['pos'][k, j] - pos) for c, k in meus); b4 = sorted(b.items(), key=lambda x: -x[1])[:4]; tt = sum(y for _, y in b4)
            c_.append(dict(osso=f'mola_{nome}_{i:02d}_{j}', pos=Vector(pos), raio=float(min(larga + max(c['raio'][k, j] for c, k in meus), .045)), segue={'mixamorig:' + o: y / tt for o, y in b4}))
        corr.append(c_)
    folha = []      # corrente vizinha e tamanho do vao: entre as duas ha pano, a perna nao passa
    for k, c in enumerate(corr):
        v = sorted((max((a_['pos'] - b_['pos']).length for a_, b_ in zip(c, o)), q) for q, o in enumerate(corr) if q != k)[:2]; v = [x for x in v if x[0] < LARGURA * 3]; folha.append([v[0][1], round(v[-1][0] * .7, 4)] if v else None)
    mola = dict(freq=cfg.get('freq') or round(min(max(.85 / math.sqrt(L), 1.3), 2.8), 1), amortece=cfg.get('amortece', .38), cone=cfg.get('cone') or round(min(max(12 + L * 75, 16), 36)), folha=folha, correntes=corr)
    # pesos: de cima para baixo entre as juntas, de lado entre as duas correntes mais perto
    pesos = [dict(w) for w in base]
    for ci, c in enumerate(cs):
        K = len(c['s'])
        for x, i in enumerate(c['g']):
            o = np.argsort(c['dist'][x])[:3]; D = c['dist'][x][o]
            if K == 1: lados = [(0, 1.0)]
            else: fim = D[2] if K > 2 else D[0] + D[1] + 1e-9; a, b = max(fim - D[0], 0), max(fim - D[1], 0); s = a + b or 1; lados = [(int(o[0]), a / s), (int(o[1]), b / s)] if a + b else [(int(o[0]), 1.0)]
            w = defaultdict(float)
            for k, y in lados:
                t = min(c['d'][x] / c['L'][k], 1); m = suave(t / T0); j = min(int(max(t - T0, 0) / (1 - T0) * (J - 1)), J - 2); f = min(max(t - T[j], 0) / (T[j + 1] - T[j]), 1); q = corr[num[ci, k]]
                for b, z in base[i].items(): w[b] += z * (1 - m) * y
                w[q[j]['osso']] += (1 - f) * m * y; w[q[j + 1]['osso']] += f * m * y
            w4 = sorted(((b, y) for b, y in w.items() if y > 1e-4), key=lambda y: -y[1])[:4]; tt = sum(y for _, y in w4); pesos[i] = {b: y / tt for b, y in w4}
    if enfeites:      # cada enfeite inteiro copia o ponto do pano mais perto dele
        resto = np.array(sorted(set(range(n)) - {i for g in enfeites for i in g}))
        for g in enfeites:
            i = int(resto[np.linalg.norm(A[resto] - A[g].mean(0), axis=1).argmin()]) if len(resto) else g[0]
            for v in g: pesos[v] = dict(pesos[i])
    return pesos, mola
