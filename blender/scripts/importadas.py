"""Poe no corpo as pecas guardadas por importar_peca.py (blender/pecas). A peca e feita em cima de um corpo; nos outros ela e ajustada sozinha."""
import bpy, functools, json
from collections import defaultdict
from mathutils import Vector, Quaternion
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree
import roupas

@functools.lru_cache(maxsize=None)      # a peca de lado e lida uma vez so: a imagem tambem
def ler(arq):
    """Pontos, faces (com numero do material), uvs, pesos por nome de osso e distancia da pele."""
    with open(arq + '.json', encoding='utf-8') as f: cfg = json.load(f)
    with bpy.data.libraries.load(arq + '.blend') as (de, para): para.objects = ['peca']; para.images = [m['textura'] for m in cfg['materiais'] if 'textura' in m]
    ob = para.objects[0]; me = ob.data; nomes = {g.index: g.name for g in ob.vertex_groups}; uv = me.uv_layers.active
    r = dict(cfg=cfg, pts=[v.co.copy() for v in me.vertices], faces=[(list(p.vertices), p.material_index) for p in me.polygons], uvs=[[uv.data[i].uv.copy() for i in p.loop_indices] for p in me.polygons],
        pesos=[{nomes[g.group]: g.weight for g in v.groups if g.weight > 0} for v in me.vertices], folga=[x.value for x in me.attributes['folga'].data], imagens={})
    for m, i in zip([m for m in cfg['materiais'] if 'textura' in m], para.images): assert i, (arq, m['textura']); r['imagens'][m['textura']] = i
    bpy.data.objects.remove(ob); bpy.data.meshes.remove(me); return r
def ajusta(ctx, d):
    """Leva a peca do corpo em que foi feita para este."""
    cfg, P = d['cfg'], d['pts']
    if cfg['corpo'] == ctx['corpo']: return P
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
    for q, fo, x in zip(Q, d['folga'], nor): h, n = ctx['perto'](q); alvo.append(h + n * fo); vale.append(n.dot(x) > .3)
    if cfg['prende'] != 'corpo':      # dura: muda de lugar inteira, para encostar do mesmo jeito
        perto = sorted(range(len(Q)), key=lambda i: abs(d['folga'][i]))[:max(8, len(Q) // 10)]; m = sum((alvo[i] - Q[i] for i in perto), Vector()) / len(perto); return [q + m for q in Q]
    mexe = [(a - q) * max(0, 1 - abs(fo) / .06) if v else None for a, q, fo, v in zip(alvo, Q, d['folga'], vale)]      # perto da pele: mesma distancia de antes
    for _ in range(40):      # os outros vao com os vizinhos
        if None not in mexe: break
        mexe = [m if m is not None else (sum(b, Vector()) / len(b) if (b := [mexe[j] for j in viz[i] if mexe[j] is not None]) else None) for i, m in enumerate(mexe)]
    mexe = [m or Vector() for m in mexe]
    for _ in range(6): mexe = [m * .4 + sum((mexe[j] for j in viz[i]), Vector()) * (.6 / max(len(viz[i]), 1)) if viz[i] else m for i, m in enumerate(mexe)]
    R = []
    for q, m, fo, v in zip(Q, mexe, d['folga'], vale):
        p = q + m; h, n = ctx['perto'](p); s = (p - h).dot(n); minimo = min(fo, .003)      # nunca mais para dentro do que era
        R.append(h + n * minimo if v and s < minimo and (p - h).length < .03 else p)
    return sem_furos(ctx, R, [f for f, _ in d['faces']], viz)
def sem_furos(ctx, R, faces, viz, sobra=.0025):
    """Onde a pele passa do pano (nenhum pano por cima, e pano logo por baixo), empurra o pano para fora."""
    bm = ctx['bm']; prova = [(v.co.copy(), ctx['normal'](v.co)) for v in bm.verts] + [(c, ctx['normal'](c)) for c in (f.calc_center_median() for f in bm.faces)]; antes = None
    for volta in range(12):
        bv = BVHTree.FromPolygons(R, faces); quer = defaultdict(list); n_furos = 0
        for p, n in prova:
            if bv.ray_cast(p + n * (sobra * .4), n, .03)[0] is not None: continue
            h, _, fi, dist = bv.ray_cast(p + n * (sobra * .4), -n, .03)
            if h is None: continue
            n_furos += 1
            for i in faces[fi]: quer[i].append(n * (dist + sobra * .6))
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
    pesos = [{G[k]: x for k, x in w.items() if k in G} for w in d['pesos']]; faces = [(f, nome_mat(d, i, slot)) for f, i in d['faces']]
    return pts, faces, pesos, d['uvs'], None, coberta(ctx, pts, d['faces']) if d['cfg'].get('esconde') else set()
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
