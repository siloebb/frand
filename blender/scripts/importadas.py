"""Poe no corpo as pecas guardadas por importar_peca.py (blender/pecas). A peca e feita em cima de um corpo; nos outros ela e ajustada sozinha."""
import bpy, functools, json
from collections import defaultdict
from mathutils import Vector, Quaternion
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree
import re, roupas, balanco
BRACO = re.compile(r'(Left|Right)(Arm|ForeArm|Hand)')

@functools.lru_cache(maxsize=None)      # a peca de lado e lida uma vez so: a imagem tambem
def ler(arq):
    """Pontos, faces (com numero do material), uvs, pesos por nome de osso e distancia da pele."""
    with open(arq + '.json', encoding='utf-8') as f: cfg = json.load(f)
    with bpy.data.libraries.load(arq + '.blend') as (de, para): para.objects = ['peca']; para.images = [m['textura'] for m in cfg['materiais'] if 'textura' in m]
    ob = para.objects[0]; me = ob.data; nomes = {g.index: g.name for g in ob.vertex_groups}; uv = me.uv_layers.active
    r = dict(cfg=cfg, pts=[v.co.copy() for v in me.vertices], faces=[(list(p.vertices), p.material_index) for p in me.polygons], uvs=[[uv.data[i].uv.copy() for i in p.loop_indices] for p in me.polygons],
        pesos=[{nomes[g.group]: g.weight for g in v.groups if g.weight > 0} for v in me.vertices], folga=[x.value for x in me.attributes['folga'].data], solto=[x.value > .5 for x in me.attributes['solto'].data] if 'solto' in me.attributes else [False] * len(me.vertices), imagens={},
        frente=[x.value for x in me.attributes['frente'].data] if 'frente' in me.attributes else None, chaves={a.name[6:]: [Vector(x.vector) for x in a.data] for a in me.attributes if a.name.startswith('chave_')}, desce={a.name[6:]: [x.value for x in a.data] for a in me.attributes if a.name.startswith('desce_')})
    for m, i in zip([m for m in cfg['materiais'] if 'textura' in m], para.images): assert i, (arq, m['textura']); r['imagens'][m['textura']] = i
    bpy.data.objects.remove(ob); bpy.data.meshes.remove(me); return r
def ajusta(ctx, d):
    """Leva a peca do corpo em que foi feita para este."""
    cfg, P = d['cfg'], d['pts']; perto = ctx['perto_sem_bracos'] if cfg.get('sem_bracos') else ctx['perto']
    if cfg['corpo'] == ctx['corpo'] or 'serve_em' in cfg: return P      # so serve no corpo dela: aqui ela nunca aparece
    A = {k: Vector(a) for k, a in cfg['ossos'].items()}; cab = ctx['cabeca']
    FILHO = {'Hips': 'Spine', 'Spine': 'Spine1', 'Spine1': 'Spine2', 'Spine2': 'Neck', 'Neck': 'Head', **{s + x: s + y for s in ('Left', 'Right') for x, y in (('Shoulder', 'Arm'), ('Arm', 'ForeArm'), ('ForeArm', 'Hand'), ('Hand', 'HandMiddle1'), ('UpLeg', 'Leg'), ('Leg', 'Foot'), ('Foot', 'ToeBase'))}}
    def mapa(k):      # gira e estica como o osso; a cabeca, pelo tamanho dela
        if k == 'Head':
            (a0, a1), (b0, b1) = (map(Vector, cfg['cabeca'])), ctx['caixa_da_cabeca']; ca, cb = (a0 + a1) / 2, (b0 + b1) / 2; e = [(b1[i] - b0[i]) / (a1[i] - a0[i]) for i in range(3)]
            return lambda p: cb + Vector([(p[i] - ca[i]) * e[i] for i in range(3)])
        a, b = A[k], cab(k); f = FILHO.get(k)
        if not f or f not in A: return lambda p: p - a + b
        da, db = A[f] - a, cab(f) - b; q = da.rotation_difference(db); ea = db.length / da.length; ua = da.normalized()
        def leva(p):      # comprimento: como o osso. Grossura: igual
            v = p - a; l = ua * v.dot(ua); return b + q @ (l * ea + (v - l))
        return leva
    M = {k: mapa(k) for k in {k for w in d['pesos'] for k in w}}
    Q = [sum((M[k](p) * x for k, x in w.items()), Vector()) / sum(w.values()) for p, w in zip(P, d['pesos'])]
    viz = defaultdict(set)
    for f, _ in d['faces']:
        for a, b in zip(f, f[1:] + f[:1]): viz[a].add(b); viz[b].add(a)
    nor = [Vector() for _ in Q]
    for f, _ in d['faces']:
        x = sum(((Q[b] - Q[f[0]]).cross(Q[c] - Q[f[0]]) for b, c in zip(f[1:], f[2:])), Vector())
        for i in f: nor[i] += x
    nor = [x.normalized() for x in nor]; alvo, vale = [], []      # so vale a pele virada para o mesmo lado: perto da axila a mais proxima pode ser a errada
    for q, fo, x in zip(Q, d['folga'], nor): h, n = perto(q); alvo.append(h + n * fo); vale.append(n.dot(x) > .3)
    if cfg['prende'] != 'corpo':      # dura: muda de lugar inteira, para encostar do mesmo jeito
        perto = sorted(range(len(Q)), key=lambda i: abs(d['folga'][i]))[:max(8, len(Q) // 10)]; m = sum((alvo[i] - Q[i] for i in perto), Vector()) / len(perto); return [q + m for q in Q]
    mexe = [(a - q) * max(0, 1 - abs(fo) / .06) if v and not s else None for a, q, fo, v, s in zip(alvo, Q, d['folga'], vale, d['solto'])]      # perto da pele: mesma distancia de antes (pano solto vai com os vizinhos)
    for _ in range(40):      # os outros vao com os vizinhos
        if None not in mexe: break
        mexe = [m if m is not None else (sum(b, Vector()) / len(b) if (b := [mexe[j] for j in viz[i] if mexe[j] is not None]) else None) for i, m in enumerate(mexe)]
    mexe = [m or Vector() for m in mexe]
    for _ in range(6): mexe = [m * .4 + sum((mexe[j] for j in viz[i]), Vector()) * (.6 / max(len(viz[i]), 1)) if viz[i] else m for i, m in enumerate(mexe)]
    R = []
    for q, m, fo, v in zip(Q, mexe, d['folga'], vale):
        p = q + m; h, n = perto(p); s = (p - h).dot(n); minimo = min(fo, .003)      # nunca mais para dentro do que era
        R.append(h + n * minimo if v and s < minimo and (p - h).length < .03 else p)
    return sem_furos(ctx, R, [f for f, _ in d['faces']], viz, [*d['cfg'].get('fura', ()), *([k for k in ctx['G'] if BRACO.search(k)] if cfg.get('sem_bracos') else [])])
def furos(prova, bv, sobra=.0025):
    """Onde a pele passa do pano: nenhum pano por cima, e pano logo por baixo. [(numero do ponto, face do pano, distancia)]"""
    r = []
    for i, (p, n) in enumerate(prova):
        if bv.ray_cast(p + n * (sobra * .4), n, .03)[0] is not None: continue
        h, _, fi, dist = bv.ray_cast(p + n * (sobra * .4), -n, .03)
        if h is not None: r.append((i, fi, dist))
    return r
def ja_fura(prova, donos, pts, faces):
    """Ossos cuja pele ja passa do pano no corpo em que a peca foi feita (o braco que sai do vestido): no outro corpo, ali o pano nao e empurrado."""
    c = defaultdict(int)
    for i, _, _ in furos(prova, BVHTree.FromPolygons(pts, faces)): c[donos[i]] += 1
    return sorted(b for b, n in c.items() if n > 2)
def sem_furos(ctx, R, faces, viz, fura=(), sobra=.0025):
    """Empurra o pano para fora onde a pele passa dele."""
    bm = ctx['bm']; dl = bm.verts.layers.deform.verify(); nome = {i: k for k, i in ctx['G'].items()}; dono = lambda v: nome[max(v[dl].items(), key=lambda x: x[1])[0]]; antes = None
    prova = [(v.co.copy(), ctx['normal'](v.co)) for v in bm.verts if dono(v) not in fura] + [(c, ctx['normal'](c)) for c in (f.calc_center_median() for f in bm.faces if not fura or dono(f.verts[0]) not in fura)]
    for volta in range(12):
        achou = furos(prova, BVHTree.FromPolygons(R, faces), sobra); quer = defaultdict(list); n_furos = len(achou)
        for k, fi, dist in achou:
            for i in faces[fi]: quer[i].append(prova[k][1] * (dist + sobra * .6))
        if antes is None: antes = n_furos
        if not n_furos: break
        mexe = [max(quer[i], key=lambda v: v.length) if i in quer else Vector() for i in range(len(R))]
        viz_m = [sum((mexe[j] for j in viz[i]), Vector()) / max(len(viz[i]), 1) for i in range(len(R))]      # leva os vizinhos junto, para nao fazer bico
        R = [p + (m if m.length >= v.length * .6 else v * .6) for p, m, v in zip(R, mexe, viz_m)]
    print('FUROS', antes, '->', n_furos); return R
def coberta(ctx, pts, faces):
    """Pele que some: a que tem pano logo por cima (2 cm) e esta longe da beirada do pano."""
    bm = ctx['bm']; bv = BVHTree.FromPolygons(pts, [f for f, _ in faces]); sim, nao = [], []
    for v in bm.verts:
        n = ctx['normal'](v.co); h = bv.ray_cast(v.co + n * 1e-4, n, .02); (sim if h[0] is not None else nao).append(v.co)
    if not sim or not nao: return set()
    kd = KDTree(len(nao)); [kd.insert(c, i) for i, c in enumerate(nao)]; kd.balance()
    return {roupas.chave(c) for c in sim if kd.find(c)[2] > roupas.FOLGA}
def nome_mat(d, i, base):
    m = d['cfg']['materiais'][i]
    if m.get('pele'): return base
    if 'textura' in m: return 'tecido+' + m['textura']
    return 'tecido' if m.get('principal') else f"tecido+{m['alvo']}"
def prontos(d, rec):      # nomes que partes.py deu a cada material
    for m, x in zip(d['cfg']['materiais'], rec['alvos']): m.update(x)
def fazer(ctx, slot, variante, rec):
    """Roupa, cabelo, acessorio. Mesma resposta de roupas.fazer."""
    d = ler(rec['importada']); prontos(d, rec); ctx['texturas'].update(d['imagens']); pts = ajusta(ctx, d); G = ctx['G']
    faces = [(f, nome_mat(d, i, slot)) for f, i in d['faces']]; pesos, mola, presas = d['pesos'], None, d['faces']
    if 'balanca' in d['cfg']:
        pesos, mola, pts = balancar(ctx, f'{slot}_{variante}', d, pts, slot.startswith('cabelo-')); presas = [f for f in presas if not any(d['solto'][i] for i in f[0])]      # pele debaixo de pano solto nao some
    pesos = [{G.get(k, k): x for k, x in w.items() if k in G or k.startswith('mola_')} for w in pesos]
    return pts, faces, pesos, d['uvs'], mola, coberta(ctx, pts, presas) if d['cfg'].get('esconde') and presas else set()
def meio(ps):
    """O meio da caixa em volta dos pontos."""
    return Vector([(min(p[i] for p in ps) + max(p[i] for p in ps)) / 2 for i in range(3)])
def sobrancelha(ctx, rec, rosto, olhos, receitas):
    """Sobrancelha, feita so do lado esquerdo dele: anda junto com o olho, encosta na testa deste corpo e sai espelhada do outro lado.
    olhos: {'E': ponto, 'D': ponto} do meio de cada olho. receitas: as chaves de expressoes.json, para as que o modelo nao trouxe. Mesma resposta de sobrancelhas.fazer."""
    d = ler(rec['importada']); prontos(d, rec); ctx['texturas'].update(d['imagens']); cfg, P0 = d['cfg'], d['pts']; oe, od, a = olhos['E'], olhos['D'], Vector(cfg['olho']); anda = Vector((oe.x - a.x, 0, oe.z - a.z))
    def pele(p):      # onde fica o rosto na frente desse ponto
        h = ctx['raio'](Vector((p.x, -1, p.z))); return h.y if h else None
    E = [p + anda for p in P0]
    if cfg['corpo'] != ctx['corpo']:
        for i, (p, f) in enumerate(zip(P0, d['frente'])): y = pele(E[i]); E[i].y = (y + p.y - f) if y is not None else p.y + oe.y - a.y
    x0, x1 = min(p.x for p in E), max(p.x for p in E); n = len(E)
    def vira(p): return Vector((od.x - (p.x - oe.x), p.y, p.z))
    def desce(p, q):      # quanto o rosto vai para tras (ou para a frente) de um lugar ao outro
        y, w = pele(p), pele(q); return min(max(w - y, -.05), .05) if y is not None and w is not None else 0
    def outro(p): q = vira(p); q.y += desce(p, q); return q      # a cabeca nao e igual dos dois lados
    lados = {'E': E, 'D': [outro(p) for p in E]}
    def mexe(i, nome, c):      # quanto o ponto anda com a chave ligada, do lado esquerdo e sem contar o rosto
        if nome in d['chaves']: m = d['chaves'][nome][i]; y = m.y - (desce(E[i], E[i] + m) if cfg['corpo'] == ctx['corpo'] else d['desce'][nome][i]); return Vector((m.x, min(y, 0), m.z))      # nenhuma expressao afunda a sobrancelha na testa
        k = (E[i].x - x0) / (x1 - x0); z, x = c.get('z', (0, 0)), c.get('x', (0, 0)); u = 2 * k - 1
        return Vector((x[0] + (x[1] - x[0]) * k, 0, z[0] + (z[1] - z[0]) * k + c.get('curva', 0) * (1 - u * u)))
    chaves = {}
    for nome, c in receitas.items():
        for L, ps in lados.items():
            sx = 1 if L == 'E' else -1; r = []
            for i, p in enumerate(ps): m = mexe(i, nome, c); q = p + Vector((m.x * sx, m.y, m.z)); q.y += desce(p, q); r.append(q)
            chaves[f'{nome}_{L}'] = r + lados['D'] if L == 'E' else E + r
    faces = [(f, nome_mat(d, i, 'sobrancelha')) for f, i in d['faces']]; faces += [([n + v for v in f[::-1]], m) for f, m in faces]
    return E + lados['D'], faces, [{ctx['G']['Head']: 1.0}] * (2 * n), d['uvs'] + [u[::-1] for u in d['uvs']], chaves
def balancar(ctx, nome, d, pts, cabelo):
    cfg, base, fs = d['cfg']['balanca'], d['pesos'], [f for f, _ in d['faces']]; cab = ctx['cabeca']; z0, z1 = cab('Head').z, cab('Hips').z
    if cabelo: base = [({'Head': 1 - x, 'Spine2': x} if (x := min(max((z0 - p.z) / (z0 - z1), 0) * cfg.get('corpo', .55), .7)) > .001 else {'Head': 1.0}) if s and 'Head' in w else w for p, w, s in zip(pts, base, d['solto'])]      # quanto mais baixo, mais acompanha as costas
    pesos, mola = balanco.correntes(nome, pts, fs, base, d['solto'], cfg)
    if mola and d['cfg']['corpo'] != ctx['corpo'] and d['cfg']['prende'] != 'corpo':      # no outro corpo, a parte solta sai de dentro da pele: cada junta leva a sua fatia
        juntas = {j['osso']: j for c in mola['correntes'] for j in c}; sai = {k: Vector() for k in juntas}
        for p, w, fo in zip(pts, pesos, d['folga']):
            h, n = ctx['perto'](p); falta = min(fo, .003) - (p - h).dot(n)
            if falta <= 0 or (p - h).length > .06: continue
            for k, x in w.items():
                if k in sai and x > .25 and falta > sai[k].length: sai[k] = n * falta
        pts = [p + sum((sai[k] * x for k, x in w.items() if k in sai), Vector()) for p, w in zip(pts, pesos)]
        pesos, mola = balanco.correntes(nome, pts, fs, base, d['solto'], cfg)
    if mola: mola['pernas'] = any(j['pos'].z < z1 for c in mola['correntes'] for j in c)      # desce alem do quadril: as pernas empurram
    if mola: print('BALANCO', nome, 'correntes', len(mola['correntes']), 'juntas', len(mola['correntes'][0]), 'freq', mola['freq'], 'cone', mola['cone'])
    return pesos, mola, pts
def aneis(faces):
    """Os buracos da malha: listas de pontos em ordem, no sentido das faces. Os que se cruzam ficam de fora."""
    meio = {(x, y) for f in faces for x, y in zip(f, f[1:] + f[:1])}; prox, ruim = {}, set()
    for x, y in meio:
        if (y, x) not in meio: ruim.add(x) if x in prox else prox.setdefault(x, y)
    r = []
    while prox:
        ini = next(iter(prox)); an, v = [ini], prox.pop(ini)
        while v != ini and v in prox: an.append(v); v = prox.pop(v)
        if v == ini and len(an) > 2 and not ruim & set(an): r.append(an)
    return r
def o_anel(an, P, cen, raio):
    """O buraco que combina com o encaixe: perto e de tamanho parecido."""
    bons = []
    for k, a in enumerate(an):
        c = sum((P[i] for i in a), Vector()) / len(a); r = sum((P[i] - c).length for i in a) / len(a)
        if (c - cen).length < raio * 1.5 and .3 < r / raio < 2.5: bons.append(((c - cen).length + abs(r - raio), k))
    return min(bons)[1] if bons else None
def gira(r, d):      # o anel comecando pelo ponto mais para o lado de d
    i = max(range(len(r)), key=lambda i: r[i].dot(d)); return r[i:] + r[:i]
def trechos(r): return [(a, b, (b - a).length) for a, b in zip(r, r[1:] + r[:1])]
def no_anel(r, p):
    """Onde, no anel (0 a 1), fica o ponto mais perto de p."""
    ts = trechos(r); tot, anda, melhor = sum(x[2] for x in ts), 0, None
    for a, b, c in ts:
        u = min(max((p - a).dot(b - a) / max(c * c, 1e-12), 0), 1); h = a.lerp(b, u); d = (p - h).length
        if melhor is None or d < melhor[0]: melhor = (d, (anda + u * c) / tot, h)
        anda += c
    return melhor[1], melhor[2]
def no_lugar(r, t):
    ts = trechos(r); x = t * sum(q[2] for q in ts)
    for a, b, c in ts:
        if x <= c: return a.lerp(b, x / max(c, 1e-9))
        x -= c
    return r[0].copy()
def encaixe(ctx, slot, rec, anel, pos, pesos_anel, peso_em, normais):
    """Nariz, orelha, mao, pe: leva ate a borda do corpo e costura. anel: pontos da borda, no sentido das faces da peca.
    Devolve pontos, faces, uvs, pesos e as normais que precisam ser iguais as do corpo; os primeiros len(anel) pontos sao a borda."""
    d = ler(rec['importada']); prontos(d, rec); ctx['texturas'].update(d['imagens']); cfg, sx = d['cfg'], -1 if slot.endswith('_D') else 1
    P, faces, uvs = d['pts'], d['faces'], d['uvs']; c0 = Vector(cfg['anel']['centro']); r0 = [Vector(p) for p in cfg['anel']['pontos']]
    if sx < 0: P = [Vector((-p.x, p.y, p.z)) for p in P]; faces = [(f[::-1], i) for f, i in faces]; uvs = [u[::-1] for u in uvs]; c0.x = -c0.x; r0 = [Vector((-p.x, p.y, p.z)) for p in reversed(r0)]
    b = [pos[v] for v in anel]; cen = sum(b, Vector()) / len(b); raio = sum((p - cen).length for p in b) / len(b); k = raio / cfg['anel']['raio']
    if cfg['corpo'] != ctx['corpo']:
        q = Quaternion(); dois = {'mao': ('Hand', 'HandMiddle1'), 'pe': ('Foot', 'ToeBase')}.get(slot.split('_')[0])
        if dois:      # gira como o osso
            s = 'Right' if sx < 0 else 'Left'; da = Vector(cfg['ossos'][s + dois[1]]) - Vector(cfg['ossos'][s + dois[0]]); q = da.rotation_difference(ctx['cabeca'](s + dois[1]) - ctx['cabeca'](s + dois[0]))
        an = aneis([f for f, _ in faces]); an = an[o_anel(an, P, c0, cfg['anel']['raio'])]; N = [cen + q @ ((p - c0) * k) for p in P]
        # a beirada acompanha a borda deste corpo, com a mesma folga que tinha na do outro; dali para a frente, cada vez menos
        frente_ = Vector((0, -1, 0)) if dois else Vector((0, 0, 1)); A, B = (gira(r, frente_) for r in (r0, b)); muda = []
        for i in an: t, h = no_anel(A, P[i]); muda.append(no_lugar(B, t) + q @ ((P[i] - h) * k) - N[i])
        kd = KDTree(len(an)); [kd.insert(N[i], j) for j, i in enumerate(an)]; kd.balance(); P = []
        for p in N:
            v = kd.find_n(p, 4); w = [1 / (x[2] + 1e-6) for x in v]; m = sum((muda[x[1]] * y for x, y in zip(v, w)), Vector()) / sum(w); P.append(p + m * (1 - roupas.suave(v[0][2] / (raio * 1.6))))
    elif sx < 0: P = [p + (cen - c0) for p in P]
    # borda da peca, em ordem
    todos = aneis([f for f, _ in faces]); an = todos[o_anel(todos, P, cen, raio)]
    area = lambda q: sum((x.cross(y) for x, y in zip(q, q[1:] + q[:1])), Vector())
    if area([p - cen for p in b]).dot(area([P[i] - cen for i in an])) < 0: faces = [(f[::-1], i) for f, i in faces]; uvs = [u[::-1] for u in uvs]; an.reverse()      # peca do avesso
    nb = len(b); pts = b + P; pesos = list(pesos_anel) + [peso_em(p) for p in P]; fs, us = [], []; mat = nome_mat(d, max(set(i for f, i in faces if set(f) & set(an)), key=lambda q: sum(i == q for f, i in faces if set(f) & set(an))), slot.split('_')[0])
    for (f, i), u in zip(faces, uvs): fs.append(([nb + x for x in f], nome_mat(d, i, slot.split('_')[0]))); us.append(u)
    uv_de = {}
    for (f, _), u in zip(faces, uvs):
        for x, y in zip(f, u): uv_de.setdefault(x, y)
    # buraco igual ao do corpo: solda ponto com ponto
    par = {x: min(range(nb), key=lambda q: (b[q] - P[x]).length) for x in an}
    if len(an) == nb and len(set(par.values())) == nb and max((b[q] - P[x]).length for x, q in par.items()) < 1e-3:
        resto = [x for x in range(len(P)) if x not in par]; novo = {nb + x: nb + i for i, x in enumerate(resto)} | {nb + x: q for x, q in par.items()}
        return b + [P[x] for x in resto], [([novo[x] for x in f], m) for f, m in fs], us, list(pesos_anel) + [pesos[nb + x] for x in resto], dict(enumerate(normais))
    # costura: anda nas duas bordas juntas, sempre pela diagonal mais curta
    j0 = min(range(len(an)), key=lambda j: (P[an[j]] - b[0]).length); an = an[j0:] + an[:j0]; i = j = 0; na = len(an)
    while i < nb or j < na:
        pi, pj, qi, qj = b[i % nb], P[an[j % na]], b[(i + 1) % nb], P[an[(j + 1) % na]]
        if j == na or (i < nb and (qi - pj).length * (1 + .5 * ((i + 1) / nb - j / na)) <= (qj - pi).length * (1 + .5 * ((j + 1) / na - i / nb))): f = [i % nb, (i + 1) % nb, nb + an[j % na]]; i += 1
        else: f = [i % nb, nb + an[(j + 1) % na], nb + an[j % na]]; j += 1
        fs.append((f, mat)); us.append([uv_de[an[j % na]]] * 3)
    # beirada encostada na borda: a luz (e o contorno) seguem os do corpo, sem risco na emenda
    nor = dict(enumerate(normais)); ts = trechos(b); tot = sum(x[2] for x in ts)
    for x in an:
        t, h = no_anel(b, P[x]); anda = t * tot; d = (P[x] - h).length
        if d > .002: continue
        for q, (_, _, c) in enumerate(ts):
            if anda <= c + 1e-9: nor[nb + x] = normais[q].lerp(normais[(q + 1) % nb], anda / max(c, 1e-9)).normalized(); break
            anda -= c
    return pts, fs, us, pesos, nor
