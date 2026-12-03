"""Monta a cena de um corpo com partes trocaveis. Nao altera o .blend original.
Blender -b --factory-startup -P montar_partes.py -- blender/corpos/<corpo>.json [saida.blend]
O arquivo do corpo diz qual e a malha base e onde fica cada divisao e cada encaixe.
"""
import bpy, bmesh, sys, os, math, json
import numpy as np
from math import pi, sin, cos, atan2, copysign
from collections import defaultdict
from mathutils import Vector, Matrix, Quaternion
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree
from mathutils.geometry import barycentric_transform

AQUI = os.path.dirname(os.path.abspath(__file__)); RAIZ_PROJ = os.path.normpath(os.path.join(AQUI, '..', '..'))
ARGS = sys.argv[sys.argv.index('--') + 1:]
with open(ARGS[0], encoding='utf-8') as f_: K = json.load(f_)
DV, EN = K['divisoes'], K['encaixes']
SAIDA = os.path.abspath(ARGS[1]) if len(ARGS) > 1 else os.path.join(RAIZ_PROJ, K['cena'])
bpy.ops.wm.open_mainfile(filepath=os.path.join(RAIZ_PROJ, K['base']))
arm = next(o for o in bpy.data.objects if o.type == 'ARMATURE')
orig = next(o for o in bpy.data.objects if o.type == 'MESH')
arm.name = 'Esqueleto'
arm.data.pose_position = 'POSE'
GRUPOS = [g.name for g in orig.vertex_groups]
G = {n.split(':')[-1]: i for i, n in enumerate(GRUPOS)}
def cabeca(osso): return arm.matrix_world @ arm.data.bones['mixamorig:' + osso].head_local

CORES = {
 'cabeca': (1,.72,.12), 'pescoco': (.30,.13,.05), 'torso': (.05,.22,.90), 'quadril': (.30,.06,.70),
 'braco': (.0,.65,.60), 'antebraco': (.45,.90,.10), 'coxa': (.95,.15,.50), 'canela': (.95,.38,.18),
 'nariz': (.85,.01,.01), 'olho': (.02,.50,1), 'boca': (.70,.01,.35), 'orelha': (1,.25,.0),
 'mao': (.02,.45,.06), 'pe': (.16,.02,.32)}
sys.path.insert(0, AQUI); import partes
PADROES, PARTES = partes.carregar(os.path.join(AQUI, '..', 'partes'))      # um arquivo por parte: pecas e campos que da para mudar
hexa = lambda h: tuple((lambda x: x / 12.92 if x <= .04045 else ((x + .055) / 1.055) ** 2.4)(int(h[i:i + 2], 16) / 255) for i in (1, 3, 5))
MATS, TEXTURAS = {}, {}      # TEXTURAS: imagens que as pecas importadas trouxeram
def novo_mat(nome, cor):
    m = bpy.data.materials.new(nome); m.diffuse_color = (*cor, 1); m.use_nodes = True
    b = next((n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED'), None)
    if b: b.inputs['Base Color'].default_value = (*cor, 1); b.inputs['Roughness'].default_value = .7
    return m
for k, c in CORES.items():
    MATS[k] = novo_mat('parte_' + k, c); MATS[k]['cor_parte'] = c
# paleta: uma imagem por encaixe (olho_E, boca...). Cada cor ocupa um quadradinho; a area pintada em camadas (a iris) fica a esquerda. A peca inteira vira um desenho so
LADO_P = {b: 256 if ps.get('pinturas') else 64 for b, ps in PARTES.items()}; AREA = 192
AREAS = {b: sorted(ps.get('pinturas', {})) for b, ps in PARTES.items()}
CELAS, USOU = defaultdict(dict), defaultdict(set)      # lugar de cada cor na paleta da parte; o que cada peca usa
def celula(b, m):
    cs = CELAS[b]
    if m not in cs:
        L = LADO_P[b]; q = L // 8; w = AREA // max(len(AREAS[b]), 1)
        if m in AREAS[b]: cs[m] = (AREAS[b].index(m) * w, 0, w, L)
        else:
            x0 = AREA if AREAS[b] else 0; n = sum(k not in AREAS[b] for k in cs); cs[m] = (x0 + n // 8 * q, n % 8 * q, q, q)
        assert cs[m][0] + cs[m][2] <= LADO_P[b], (b, 'paleta cheia')
    return cs[m]
def com_paleta(slot):
    m = novo_mat('paleta_' + slot, (1, 1, 1)); nt = m.node_tree; b = next(n for n in nt.nodes if n.type == 'BSDF_PRINCIPLED'); b.inputs['Emission Strength'].default_value = 0
    for nome, entra in (('brilho_', 'Emission Color'), ('paleta_', 'Base Color')):
        t = nt.nodes.new('ShaderNodeTexImage'); t.image = bpy.data.images.new(nome + slot, *[LADO_P[slot.split('_')[0]]] * 2); t.interpolation = 'Linear'; t.extension = 'EXTEND'; nt.links.new(t.outputs['Color'], b.inputs[entra])
    nt.nodes.active = t; t.select = True; return m
def com_textura(m, im):
    nt = m.node_tree; b = next(n for n in nt.nodes if n.type == 'BSDF_PRINCIPLED'); t = nt.nodes.new('ShaderNodeTexImage'); t.image = im; x = nt.nodes.new('ShaderNodeMix'); x.data_type = 'RGBA'; x.blend_type = 'MULTIPLY'; x.name = 'tinta'
    x.inputs['Factor'].default_value = 1; cores_ = [i for i in x.inputs if i.type == 'RGBA']; nt.links.new(t.outputs['Color'], cores_[0]); cores_[1].default_value = (1, 1, 1, 1); nt.links.new(next(o for o in x.outputs if o.type == 'RGBA'), b.inputs['Base Color'])
    nt.nodes.active = t; t.select = True
def material(nome, m):
    """Material de uma face e o quadradinho dela na paleta. Pele: o da parte. "tecido": recebe luz e contorno. O resto: cor chapada, na paleta."""
    if m in CORES: return MATS[m], None
    slot = nome.split('__')[0]; b = slot.split('_')[0]
    if m.startswith('tecido'):
        n, usa, cel = 'tecido_' + slot + ('+' + m.split('+')[1] if '+' in m else ''), m.split('+')[1] if '+' in m else 'tecido', None
        if n not in MATS: MATS[n] = novo_mat(n, (.5, .5, .5)); com_textura(MATS[n], TEXTURAS[usa]) if usa in TEXTURAS else None
    else:
        n, usa, cel = 'paleta_' + slot, m, celula(b, m)
        if n not in MATS: MATS[n] = com_paleta(slot)
    USOU[b, nome.split('__')[1]].add(usa); return MATS[n], cel

# ---------- 1. medidas (maos e pes: bordas nas arestas que a malha ja tem; rosto e orelhas: corte em elipse, 1b) ----------
bm = bmesh.new(); bm.from_mesh(orig.data)
# superficie original, antes dos cortes: e dela que vem o sombreamento (normais)
bm0 = bmesh.new(); bm0.from_mesh(orig.data); bmesh.ops.triangulate(bm0, faces=bm0.faces)
bm0.faces.ensure_lookup_table(); BVH0 = BVHTree.FromBMesh(bm0)
N0 = {tuple(v.co): orig.data.vertices[v.index].normal.copy() for v in bm0.verts}
def normal_original(co):
    h, _, fi, _ = BVH0.find_nearest(co); vs = bm0.faces[fi].verts
    w = barycentric_transform(h, *[v.co for v in vs], Vector((1, 0, 0)), Vector((0, 1, 0)), Vector((0, 0, 1)))
    return sum((N0[tuple(v.co)] * x for v, x in zip(vs, w)), Vector()).normalized()
dl = bm.verts.layers.deform.verify()
ARM = {s: {i for n, i in G.items() if n.startswith(s) and any(k in n for k in ('Arm', 'Hand'))} for s in ('Left', 'Right')}
def peso_braco(f, s): return sum(v[dl].get(i, 0) for v in f.verts for i in ARM[s]) / len(f.verts)
LADOS = {'Left': 1, 'Right': -1}
PL = {}   # planos dos bracos: (ponto, normal)
for s in LADOS:
    o, c, m = cabeca(s + 'Arm'), cabeca(s + 'ForeArm'), cabeca(s + 'Hand')
    PL[s] = {'ombro': (o.lerp(c, .18), (c - o).normalized()), 'cotovelo': (c, (m - o).normalized()),
             'pulso': (m, (m - c).normalized())}
Z = DV; EO = EN['orelha']
ORELHA = {}
for s, sx in LADOS.items():
    n = Vector(EO['direcao']); n.x *= sx; n.normalize(); p = Vector(EO['ponto']); p.x *= sx; p += n * .003
    ORELHA[s] = (p, n)

# ---------- 1b. encaixes da cabeca: cortes em curva ----------
# So na cabeca, que nao dobra (um osso so): os pontos novos nao mudam a forma nem a luz.
ENC = bm.faces.layers.int.new('encaixe'); NOMES = ['']; LISA = {}
OR = bm.faces.layers.int.new('face_original')
def cortar_curva(nome, c, rx, ry, ux, uy, filtro, n, regular=False):
    """Recorta uma elipse (n lados) vista pela direcao perpendicular a ux, uy.
    regular: a borda fica so com os n pontos da elipse (os cruzamentos deslizam para o ponto mais proximo)."""
    velhos = set(bm.verts)
    quina = [c + ux * (cos(2 * pi * i / n) * rx) + uy * (sin(2 * pi * i / n) * ry) for i in range(n)]
    S_ = {f for f in bm.faces if filtro(f.calc_center_median())}
    for f in bm.faces: f[OR] = 0
    for i, f in enumerate(S_): f[OR] = i + 1
    for a, b in zip(quina, quina[1:] + quina[:1]):
        fora_ = (ux * (b - a).dot(uy) - uy * (b - a).dot(ux)).normalized()
        geom = list({x for f in S_ for x in (*f.verts, *f.edges, f)})
        res = bmesh.ops.bisect_plane(bm, geom=geom, plane_co=a, plane_no=fora_, dist=1e-5)
        S_ = {f for f in ({f for f in S_ if f.is_valid} | {g for g in res['geom'] if isinstance(g, bmesh.types.BMFace)}) if (f.calc_center_median() - a).dot(fora_) < 0}
    NOMES.append(nome)
    K = len(NOMES) - 1
    for f in S_: f[ENC] = K
    dentro = lambda f: f[ENC] == K
    na_borda = lambda e: len(e.link_faces) == 2 and dentro(e.link_faces[0]) != dentro(e.link_faces[1])
    # cada plano de corte passa do ponto e deixa um risco; juntos eles giram em volta da elipse: apagar
    sobra = [e for e in bm.edges if len(e.link_faces) == 2 and e.link_faces[0][OR] and e.link_faces[0][OR] == e.link_faces[1][OR] and not na_borda(e)]
    bmesh.ops.dissolve_edges(bm, edges=sobra, use_verts=False, use_face_split=False)
    bv = {v for e in bm.edges if na_borda(e) for v in e.verts}
    bmesh.ops.dissolve_verts(bm, verts=[v for v in bm.verts if v not in velhos and v not in bv and len(v.link_edges) == 2])
    if regular:
        bv = {v for e in bm.edges if na_borda(e) for v in e.verts}
        plano = lambda q: Vector(((q - c).dot(ux), (q - c).dot(uy)))
        canto = [min(bv, key=lambda v: (plano(v.co) - plano(q)).length) for q in quina]
        assert len(set(canto)) == n, nome
        assert max((plano(v.co) - plano(q)).length for v, q in zip(canto, quina)) < 1e-3, nome
        bmesh.ops.weld_verts(bm, targetmap={v: min(canto, key=lambda k_: (k_.co - v.co).length) for v in bv if v not in canto})
    for lado in (True, False):      # faces de muitos lados viram quadrados e triangulos
        muitos = [f for f in bm.faces if len(f.verts) > 4 and dentro(f) == lado and (f[OR] or any(v in bv for v in f.verts))]
        tri = bmesh.ops.triangulate(bm, faces=muitos, quad_method='BEAUTY', ngon_method='BEAUTY')['faces']
        bmesh.ops.join_triangles(bm, faces=[f for f in tri if f.is_valid], angle_face_threshold=.6, angle_shape_threshold=1.0)
    S_ = [f for f in bm.faces if dentro(f)]
    print('BORDA', nome, sum(na_borda(e) for e in bm.edges), 'abertas na malha', sum(e.is_boundary for e in bm.edges), 'nao manifold', sum(len(e.link_faces) > 2 for e in bm.edges))
    iH = G['Head']; print('ENCAIXE', nome, 'faces', len(S_), 'peso minimo na cabeca', round(min(v[dl].get(iH, 0) for f in S_ for v in f.verts), 3))
eX, eZ = Vector((1, 0, 0)), Vector((0, 0, 1))
def frente(cx, cz, raio_): return lambda q: q.y < K['rosto_y'] and abs(q.x - cx) < raio_ and abs(q.z - cz) < raio_
for nome_, sobra_ in (('nariz', .07), ('boca', .10)):
    k_ = EN[nome_]; cx_, cz_ = k_['corte']; cortar_curva(nome_, Vector((cx_, 0, cz_)), *k_['raios'], eX, eZ, frente(0, cz_, sobra_), k_['pontos'], regular=nome_ == 'boca')
OL = EN['olho']; ox_, oz_ = OL['corte']
for L, sx in (('E', 1), ('D', -1)):
    cortar_curva('olho_' + L, Vector((ox_ * sx + OL['meio'], 0, oz_)), *OL['raios'], eX, eZ, frente(ox_ * sx, oz_, .09), OL['pontos'], regular=True)
for s_, L in (('Left', 'E'), ('Right', 'D')):
    sx = LADOS[s_]; p, n = ORELHA[s_]
    (ya, yb), (za, zb), (va, vb), (wa, wb) = EO['aba_y'], EO['aba_z'], EO['volta_y'], EO['volta_z']
    na_orelha = lambda c, f=0: ya - f < c.y < yb + f and za - f < c.z < zb + f
    hv = [v.co for v in bm.verts if v.co.x * sx > .03 and va < v.co.y < vb and wa < v.co.z < wb and not na_orelha(v.co)]
    base_ = lambda y, z: [1, y, z, y*y, y*z, z*z, y**3, y*y*z, y*z*z, z**3]
    for _ in range(6):      # joga fora os pontos que nao sao da lateral lisa da cabeca
        CF = np.linalg.lstsq(np.array([base_(v.y, v.z - .75) for v in hv]), np.array([v.x * sx for v in hv]), rcond=None)[0]
        er = [abs(float(np.dot(CF, base_(v.y, v.z - .75))) - v.x * sx) for v in hv]
        if max(er) < .003 or len(hv) < 40: break
        lim_ = max(.003, sorted(er)[int(len(er) * .92)]); hv = [v for v, x in zip(hv, er) if x <= lim_]
    LISA[L] = lambda y, z, CF=CF: float(np.dot(CF, base_(y, z - .75)))      # cabeca sem orelha: |x| = f(y, z)
    up = (eZ - n * eZ.dot(n)).normalized(); fr = n.cross(up).normalized()
    sai = [v.co for v in bm.verts if na_orelha(v.co) and v.co.x * sx > EO['aba_x'] and v.co.z > EO['aba_z_min'] and (v.co - p).dot(n) > .001]   # so a aba da orelha
    us = [(q - p).dot(fr) for q in sai]; vs_ = [(q - p).dot(up) for q in sai]
    c2 = p + fr * ((min(us) + max(us)) / 2) + up * ((min(vs_) + max(vs_)) / 2); ru, rv = (max(us) - min(us)) / 2, (max(vs_) - min(vs_)) / 2
    fwd = Vector((0, -1, 0)); fwd = (fwd - n * fwd.dot(n)).normalized()
    c2 = c2 + fwd * EO['frente']; (ru, rv), k = EO['raios'], 1          # alargado para a frente: pega a base inteira da orelha
    print('ORELHA', L, 'pontos', len(sai), 'raios', round(ru * k, 4), round(rv * k, 4), 'centro', [round(x, 3) for x in c2], 'erro da cabeca lisa', round(max(er), 4))
    cortar_curva('orelha_' + L, c2, ru * k, rv * k, fr, up, lambda q: q.x * sx > .04 and (q - p).length < .13, EO['pontos'], regular=True)
# ---------- 2. classificar cada face ----------
def classe(f):
    if f[ENC]: return NOMES[f[ENC]]
    c = f.calc_center_median(); s = 'Left' if c.x > 0 else 'Right'; L = 'E' if s == 'Left' else 'D'
    if peso_braco(f, s) > .25 and c.z < DV['braco_teto']:
        d = {k: (c - p).dot(n) for k, (p, n) in PL[s].items()}
        if d['pulso'] > 0: return 'mao_' + L
        if d['cotovelo'] > 0: return 'antebraco_' + L
        p0, n0 = PL[s]['ombro']; eixo = (c - p0) - n0 * (c - p0).dot(n0)
        if d['ombro'] > 0 and eixo.length < DV['ombro_raio']: return 'braco_' + L
    if c.z > Z['topo_pescoco'] or (c.z > DV['queixo_z'] and c.y < DV['queixo_y']):
        ax = abs(c.x)
        return 'cabeca'
    if c.z > Z['base_pescoco'] and abs(c.x) < DV['pescoco_largura']: return 'pescoco'
    if c.z < Z['tornozelo']: return 'pe_' + L
    if c.z < Z['joelho']: return 'canela_' + L
    if c.z < Z['coxa']: return 'coxa_' + L
    return 'quadril' if c.z < Z['cintura'] else 'torso'
bm.faces.ensure_lookup_table()
cl = {f: classe(f) for f in bm.faces}
# borda = menor contorno de arestas entre a ponta da parte (dentro) e o corpo (fora)
def menor_contorno(reg, dentro, fora):
    R_ = set(reg); cap = defaultdict(dict)
    for f in reg:
        for e in f.edges:
            for g in e.link_faces:
                if g is not f:
                    h = g if g in R_ else 'T'
                    cap[f][h] = cap[f].get(h, 0) + e.calc_length()
                    if h != 'T': cap[h].setdefault(f, 0)
    for f in reg:
        if dentro(f): cap['S'][f] = 1e9; cap[f].pop('T', None)
        elif fora(f) or 'T' in cap[f]: cap[f]['T'] = 1e9
    while True:
        pai = {'S': None}; fila = ['S']
        for u in fila:
            for v, x in cap[u].items():
                if x > 1e-9 and v not in pai: pai[v] = u; fila.append(v)
        if 'T' not in pai: return [f for f in pai if f != 'S']
        v, fl = 'T', 1e9
        while pai[v] is not None: fl = min(fl, cap[pai[v]][v]); v = pai[v]
        v = 'T'
        while pai[v] is not None:
            u = pai[v]; cap[u][v] -= fl; cap[v][u] = cap[v].get(u, 0) + fl; v = u
CM = {f: f.calc_center_median() for f in bm.faces}
for s_, L in (('Left', 'E'), ('Right', 'D')):
    sx = LADOS[s_]
    p, n = PL[s_]['pulso']; d = lambda f: (CM[f] - p).dot(n)
    reg = [f for f in bm.faces if cl[f] in ('mao_' + L, 'antebraco_' + L)]
    m = set(menor_contorno(reg, lambda f: d(f) > .014, lambda f: d(f) < -.022))
    for f in reg: cl[f] = ('mao_' if f in m else 'antebraco_') + L
    reg = [f for f in bm.faces if cl[f] in ('pe_' + L, 'canela_' + L)]
    m = set(menor_contorno(reg, lambda f: CM[f].z < DV['pe_certo'], lambda f: CM[f].z > DV['canela_certa']))
    for f in reg: cl[f] = ('pe_' if f in m else 'canela_') + L
    # as demais divisoes (so cor, por enquanto) seguem a mesma regra
    for A, B, k in (('antebraco_', 'braco_', 'cotovelo'), ('braco_', 'torso', 'ombro')):
        A, B = A + L, B + (L if B.endswith('_') else ''); p, n = PL[s_][k]; d = lambda f: (CM[f] - p).dot(n)
        reg = [f for f in bm.faces if cl[f] == A or (cl[f] == B and (B != 'torso' or ((CM[f] - p).length < .085 and CM[f].x * sx > .03)))]
        m = set(menor_contorno(reg, lambda f: cl[f] == A and d(f) > .022, lambda f: cl[f] == B and (d(f) < -.022 or peso_braco(f, s_) < .25)))
        for f in reg: cl[f] = A if f in m else B
    for A, B, z in (('canela_' + L, 'coxa_' + L, Z['joelho']), ('coxa_' + L, 'quadril', Z['coxa'])):
        reg = [f for f in bm.faces if cl[f] == A or (cl[f] == B and CM[f].x * sx > 0)]
        m = set(menor_contorno(reg, lambda f: CM[f].z < z - .022, lambda f: CM[f].z > z + .022))
        for f in reg: cl[f] = A if f in m else B
for A, B, z in (('torso', 'quadril', Z['cintura']), ('pescoco', 'torso', Z['base_pescoco'])):
    reg = [f for f in bm.faces if cl[f] in (A, B) or (A == 'pescoco' and cl[f] == 'cabeca')]
    m = set(menor_contorno(reg, lambda f: cl[f] == 'cabeca' or CM[f].z > z + (.022 if A == 'torso' else .012), lambda f: CM[f].z < z - .022))
    for f in reg:
        if cl[f] != 'cabeca': cl[f] = A if f in m else B
reg = [f for f in bm.faces if cl[f] in ('cabeca', 'pescoco')]
m = set(menor_contorno(reg, lambda f: cl[f] == 'cabeca' and (CM[f].z > DV['cabeca_certa_z'] or CM[f].y < K['rosto_y']), lambda f: cl[f] == 'pescoco' and CM[f].z < DV['pescoco_certo_z']))
for f in reg: cl[f] = 'cabeca' if f in m else 'pescoco'
bm.normal_update()
SLOTS = ['nariz', 'olho_E', 'olho_D', 'boca', 'orelha_E', 'orelha_D', 'mao_E', 'mao_D', 'pe_E', 'pe_D']
BVH = BVHTree.FromBMesh(bm)
verts = list(bm.verts); bm.verts.index_update()
NORMAL = {v.index: normal_original(v.co) for v in verts}
PESO = {v.index: dict(v[dl].items()) for v in verts}
POS = {v.index: v.co.copy() for v in verts}
kd = KDTree(len(verts)); [kd.insert(v.co, v.index) for v in verts]; kd.balance()
uvl = bm.loops.layers.uv.active
FACES = defaultdict(list)
CLASSE_FINAL = [cl[f] for f in bm.faces]
for f in bm.faces: FACES[cl[f]].append(([v.index for v in f.verts], [l[uvl].uv.copy() for l in f.loops]))
print('CLASSES', {k: len(v) for k, v in sorted(FACES.items())})

# ---------- 3. criar objetos ----------
def colecao(nome, pai=None):
    c = bpy.data.collections.new(nome); (pai or bpy.context.scene.collection).children.link(c); return c
C_CORPO = colecao('Corpo'); C_PECAS = colecao('Pecas'); C_SLOT = {}
CENTRO_CORPO = Vector((0, 0, .5))
def objeto(nome, pts, faces, mats, pesos, normais_fixas, col, uvs=None):
    """faces: [(indices, nome_material)]; normais_fixas: {indice: normal}"""
    me = bpy.data.meshes.new(nome); me.from_pydata(pts, [], [f for f, _ in faces]); me.update()
    usados, uvs = [], [list(x) for x in uvs] if uvs else None
    for i, (_, m) in enumerate(faces):
        mt, c = material(nome, m)
        if mt not in usados: usados.append(mt); me.materials.append(mt)
        me.polygons[i].material_index = usados.index(mt)
        if c: b = nome.split('_')[0]; ar = m in AREAS[b]; uvs[i] = [((c[0] + (min(max(u, 0), 1) if ar else .5) * c[2]) / LADO_P[b], (c[1] + (min(max(v, 0), 1) if ar else .5) * c[3]) / LADO_P[b]) for u, v in uvs[i]]
    me.polygons.foreach_set('use_smooth', [True] * len(me.polygons))
    if uvs:
        lay = me.uv_layers.new(name='UVMap'); k = 0
        for fuv in uvs:
            for uv in fuv: lay.data[k].uv = uv; k += 1
    ob = bpy.data.objects.new(nome, me); col.objects.link(ob)
    for g in GRUPOS: ob.vertex_groups.new(name=g)
    for g in sorted({g for w in pesos for g in w if isinstance(g, str)}): ob.vertex_groups.new(name=g)      # ossos de mola
    for i, w in enumerate(pesos):
        for g, x in w.items(): ob.vertex_groups[g].add([i], x, 'REPLACE')
    ns = [v.normal.copy() for v in me.vertices]
    for i, n in normais_fixas.items(): ns[i] = n
    me.normals_split_custom_set_from_vertices(ns)
    ob.parent = arm; ob.matrix_parent_inverse = arm.matrix_world.inverted()
    ob.modifiers.new('Armature', 'ARMATURE').object = arm
    return ob
def extrair(nome, classes, col, mais=None):
    """mais: pedaco solto que vai junto (unhas): pontos, normais e faces."""
    mapa, pts, faces, uvs = {}, [], [], []
    for k in classes:
        for vs, uv in FACES[k]:
            for v in vs:
                if v not in mapa: mapa[v] = len(pts); pts.append(POS[v])
            faces.append(([mapa[v] for v in vs], k.split('_')[0])); uvs.append(uv)
    inv = {i: v for v, i in mapa.items()}
    pesos, nor = [PESO[inv[i]] for i in range(len(pts))], {i: NORMAL[inv[i]] for i in range(len(pts))}
    if mais:
        n = len(pts); pts += mais[0]; pesos += [PESO[kd.find(p)[1]] for p in mais[0]]; nor.update({n + i: x for i, x in enumerate(mais[1])})
        for f, m in mais[2]: faces.append(([n + i for i in f], m)); uvs.append([(.5, .5)] * len(f))
    return objeto(nome, pts, faces, None, pesos, nor, col, uvs), mapa

corpo, mapa_corpo = extrair('Corpo', [k for k in FACES if k not in SLOTS], C_CORPO)
def anel(slot):
    """Vertices da borda do encaixe, em ordem, no sentido das faces da peca."""
    cont = defaultdict(int)
    for vs, _ in FACES[slot]:
        for a, b in zip(vs, vs[1:] + vs[:1]): cont[(a, b)] += 1
    # so conta borda que encosta em outra parte (a malha do Tripo tem furinhos nos polegares)
    fora = {(a, b) for k, fs in FACES.items() if k != slot for vs, _ in fs for a, b in zip(vs, vs[1:] + vs[:1])}
    prox = {a: b for (a, b) in cont if (b, a) not in cont and (b, a) in fora}
    ini = next(iter(prox)); r = [ini]
    while prox[r[-1]] != ini:
        r.append(prox[r[-1]]); assert len(r) < 500, slot
    assert len(r) == len(prox), f'{slot}: borda com mais de um anel ({len(r)}/{len(prox)})'
    return r
ANEL = {s: anel(s) for s in SLOTS}
print('ANEIS', {s: (len(r), round(min(POS[v].z for v in r), 3), round(max(POS[v].z for v in r), 3)) for s, r in ANEL.items()})

def registrar(ob, slot, variante, padrao):
    ob['slot'] = slot; ob['variante'] = variante; ob['ativa'] = padrao
    ob.hide_viewport = ob.hide_render = not padrao
def col_slot(slot):
    b = slot.split('_')[0]
    if b not in C_SLOT: C_SLOT[b] = colecao('Pecas ' + b, C_PECAS)
    return C_SLOT[b]
def sup(c, rx, ry, n, M, ux, uy):
    """M pontos de uma superelipse (n=2 elipse, n alto = retangulo)."""
    e = 2 / n
    return [c + ux * (copysign(abs(cos(t)) ** e, cos(t)) * rx) + uy * (copysign(abs(sin(t)) ** e, sin(t)) * ry) for t in (2 * pi * i / M for i in range(M))]

def loft(slot, variante, aneis, ux, uy, osso, extra=None, centro=None, grade=None, tiras=None, chaves=None):
    """chaves: {nome: (aneis, extra, tiras)} com os mesmos pontos em outra posicao (viram shape keys)."""
    """aneis: [(pontos, material)] do encaixe para a ponta. O anel 0 e a borda REAL do corpo."""
    b = ANEL[slot]; base = slot.split('_')[0]
    c = centro or sum((POS[v] for v in b), Vector()) / len(b)
    ang = lambda p, o: atan2((p - o).dot(uy), (p - o).dot(ux)) % (2 * pi)
    def area(vs): return sum((POS[x] - c).dot(ux) * (POS[y] - c).dot(uy) - (POS[y] - c).dot(ux) * (POS[x] - c).dot(uy) for x, y in zip(vs, vs[1:] + vs[:1]))
    seq = b if area(b) > 0 else b[::-1]
    zero = lambda a: abs((a + pi) % (2 * pi) - pi)
    i0 = min(range(len(seq)), key=lambda i: zero(ang(POS[seq[i]], c)) if grade else ang(POS[seq[i]], c)); seq = seq[i0:] + seq[:i0]
    pts = [POS[v].copy() for v in seq]; pesos = [PESO[v] for v in seq]; fixas = {i: NORMAL[v] for i, v in enumerate(seq)}
    ant = [(ang(POS[v], c), i) for i, v in enumerate(seq)]
    if grade: ant = [(a - 2 * pi if a > pi and i == 0 else a, i) for a, i in ant]
    if any(y[0] <= x[0] for x, y in zip(ant, ant[1:])):   # contorno irregular: usa o comprimento andado
        cs = [0]
        for x, y in zip(seq, seq[1:] + seq[:1]): cs.append(cs[-1] + (POS[y] - POS[x]).length)
        ant = [(ant[0][0] + 2 * pi * cs[i] / cs[-1], i) for i in range(len(seq))]
    uvv = [(a / (2 * pi), 0) for a, _ in ant]
    faces = []
    nan = len(aneis)
    for k, (ps, mat, *nfix) in enumerate(aneis):
        o = sum(ps, Vector()) / len(ps); novo = []
        for j, p in enumerate(ps):
            i = len(pts); pts.append(p)
            if nfix: fixas[i] = nfix[0][j]
            w = {G[osso]: 1.0} if osso else PESO[kd.find(p)[1]]
            pesos.append(w); a = 2 * pi * j / len(ps); novo.append((a, i)); uvv.append((a / (2 * pi), (k + 1) / (nan + 1)))
        mat = mat or base
        # ziper entre dois aneis com numero diferente de pontos
        if len(ant) == len(novo) and (k > 0 or grade):
            n = len(ant)
            for j in range(n):
                faces.append(([ant[j][1], ant[(j + 1) % n][1], novo[(j + 1) % n][1], novo[j][1]], mat))
        else:
            if centro is not None and osso is None:
                real = sorted((ang(pts[i], c), i) for _, i in novo); ids = [i for _, i in real]; q = ids.index(novo[0][1])
                if ids[q:] + ids[:q] == [i for _, i in novo]: novo_z = real
                else: novo_z = novo; print('AVISO angulo', slot, variante)
            else: novo_z = novo
            A = ant + [(ant[0][0] + 2 * pi, ant[0][1])]; B = novo_z
            s0 = min(range(len(B)), key=lambda j: abs((B[j][0] - A[0][0] + pi) % (2 * pi) - pi))
            B = [(B[(s0 + j) % len(B)][0] + (2 * pi if s0 + j >= len(B) else 0), B[(s0 + j) % len(B)][1]) for j in range(len(B) + 1)]
            if B[0][0] - A[0][0] > pi: B = [(a - 2 * pi, i) for a, i in B]
            ia = ib = 0
            while ia < len(A) - 1 or ib < len(B) - 1:
                if ib == len(B) - 1 or (ia < len(A) - 1 and A[ia + 1][0] <= B[ib + 1][0]):
                    faces.append(([A[ia][1], A[ia + 1][1], B[ib][1]], mat)); ia += 1
                else:
                    faces.append(([A[ia][1], B[ib + 1][1], B[ib][1]], mat)); ib += 1
        ant = novo
    # tampa
    if grade:      # grade de quadrados: sem ponto unico no meio
        m_ = len(ant) // 4; assert len(ant) == 4 * m_; ids = [i for _, i in ant]; d_ = m_ // 2; ids = ids[-d_:] + ids[:-d_]
        Q = {}
        for q in range(m_): Q[q, 0] = ids[q]; Q[m_, q] = ids[m_ + q]; Q[m_ - q, m_] = ids[2 * m_ + q]; Q[0, m_ - q] = ids[3 * m_ + q]
        meio = [(x, y) for x in range(1, m_) for y in range(1, m_)]; borda_q = dict(Q)
        def grade_pts(pos):
            val = {k_: pos[i].copy() for k_, i in borda_q.items()}
            o = sum(val.values(), Vector()) / len(val)
            for k_ in meio: val[k_] = o.copy()
            for _ in range(300):
                for x, y in meio: val[x, y] = (val[x-1, y] + val[x+1, y] + val[x, y-1] + val[x, y+1]) / 4
            return [grade(val[k_]) for k_ in meio]
        for k_, (q, nq) in zip(meio, grade_pts(pts)):
            i = len(pts); Q[k_] = i; pts.append(q); pesos.append({G[osso]: 1.0} if osso else PESO[kd.find(q)[1]]); uvv.append((k_[0] / m_, k_[1] / m_))
            if nq is not None: fixas[i] = nq
        for x in range(m_):
            for y in range(m_): faces.append(([Q[x, y], Q[x+1, y], Q[x+1, y+1], Q[x, y+1]], aneis[-1][1] or base))
        ant = []
    else:
        o = sum((pts[i] for _, i in ant), Vector()) / len(ant); ci = len(pts); pts.append(o)
        pesos.append({G[osso]: 1.0} if osso else PESO[kd.find(o)[1]]); uvv.append((.5, 1))
    mat = aneis[-1][1] or base
    for (_, i), (_, j) in zip(ant, ant[1:] + ant[:1]): faces.append(([i, j, ci], mat))
    for rings, mat, *uvf in (extra or []):     # discos soltos (iris, pupila), em aneis para seguir a curva; uvf: lugar de cada ponto na area pintada, de 0 a 1
        ini = len(pts); nr, nm = len(rings), len(rings[0])
        for ps in rings:
            for p in ps: pts.append(p); pesos.append(PESO[kd.find(p)[1]]); uvv.append(uvf[0](p) if uvf else (.5, .5))
        ci = len(pts); o = sum(rings[-1], Vector()) / nm; pts.append(o); pesos.append(PESO[kd.find(o)[1]]); uvv.append(uvf[0](o) if uvf else (.5, .5))
        for a in range(nr - 1):
            for j in range(nm): faces.append(([ini + a * nm + j, ini + a * nm + (j + 1) % nm, ini + (a + 1) * nm + (j + 1) % nm, ini + (a + 1) * nm + j], mat))
        for j in range(nm): faces.append(([ini + (nr - 1) * nm + j, ini + (nr - 1) * nm + (j + 1) % nm, ci], mat))
    n_base = len(faces) - sum(len(r_) * len(r_[0]) for r_, *_ in (extra or []))
    for rows, mat in (tiras or []):      # faixas abertas (cilio, dentes)
        ini = len(pts); nc_ = len(rows[0])
        for ps in rows:
            for p in ps: pts.append(p); pesos.append(PESO[kd.find(p)[1]]); uvv.append((.5, .5))
        for a in range(len(rows) - 1):
            for j in range(nc_ - 1): faces.append(([ini + a * nc_ + j, ini + a * nc_ + j + 1, ini + (a + 1) * nc_ + j + 1, ini + (a + 1) * nc_ + j], mat))
    # sentido das faces: a borda da peca deve seguir o mesmo sentido do encaixe
    pos = {v: i for i, v in enumerate(seq)}
    dirs = {(x, y) for f, _ in faces for x, y in zip(f, f[1:] + f[:1])}
    if (pos[b[0]], pos[b[1]]) not in dirs: faces = [(f[::-1], m) for f, m in faces]
    for k in range(n_base, len(faces)):      # partes soltas sempre viradas para a frente
        f, m = faces[k]; n_ = sum(((pts[f[q]] - pts[f[0]]).cross(pts[f[q + 1]] - pts[f[0]]) for q in range(1, len(f) - 1)), Vector())
        if n_.y > 0: faces[k] = (f[::-1], m)
    uvs = []
    for f, _ in faces:
        us = [uvv[i] for i in f]
        if max(u for u, _ in us) - min(u for u, _ in us) > .5: us = [(u + 1 if u < .5 else u, v) for u, v in us]
        uvs.append(us)
    ob = objeto(f'{slot}__{variante}', pts, faces, None, pesos, fixas, col_slot(slot), uvs)
    for nome, (an2, ex2, ti2) in (chaves or {}).items():
        alt = [POS[v].copy() for v in seq] + [p for ps, *_ in an2 for p in ps]
        if grade: alt += [q for q, _ in grade_pts(alt)]
        else: alt.append(sum(an2[-1][0], Vector()) / len(an2[-1][0]))
        for rings, *_ in (ex2 or []): alt += [p for ps in rings for p in ps] + [sum(rings[-1], Vector()) / len(rings[-1])]
        for rows, _ in (ti2 or []): alt += [p for ps in rows for p in ps]
        assert len(alt) == len(pts), (slot, variante, nome, len(alt), len(pts))
        if not me_chaves(ob): ob.shape_key_add(name='Basis', from_mix=False)
        kb = ob.shape_key_add(name=nome, from_mix=False); kb.data.foreach_set('co', [x for p in alt for x in p])
    registrar(ob, slot, variante, False); return ob
def me_chaves(ob): return ob.data.shape_keys

def deformada(slot, variante, fn):
    """Variante com a MESMA malha, empurrada; a borda fica parada (poderia ser shape key)."""
    ob, mapa = extrair(f'{slot}__{variante}', [slot], col_slot(slot), UNHAS.get(slot))
    bset = {mapa[v] for v in ANEL[slot]}; me = ob.data
    for v in me.vertices:
        if v.index not in bset: v.co = fn(v.co.copy())
    me.update(); inv = {i: v for v, i in mapa.items()}
    me.normals_split_custom_set_from_vertices([(0, 0, 0)] * len(me.vertices))
    ns = [v.normal.copy() for v in me.vertices]
    for i in bset: ns[i] = NORMAL[inv[i]]
    me.normals_split_custom_set_from_vertices(ns)
    registrar(ob, slot, variante, False)

def unhas(L, s, sx):
    """Uma plaquinha lisa pousada nas costas da ponta de cada dedo. Os ossos dizem onde o dedo esta; os pesos, qual pele e dele."""
    fs = [vs for vs, _ in FACES['mao_' + L]]; pts, nor, faces = [], [], []; N_, AN = 20, (.35, .65, .88, 1)
    dono = {v: max(PESO[v], key=PESO[v].get) for vs in fs for v in vs}
    for dedo in ('Thumb', 'Index', 'Middle', 'Ring', 'Pinky'):
        p2, p3 = cabeca(f'{s}Hand{dedo}3'), cabeca(f'{s}Hand{dedo}4'); gs = {G[f'{s}Hand{dedo}{k}'] for k in (1, 2, 3, 4) if f'{s}Hand{dedo}{k}' in G}
        meus = [vs for vs in fs if sum(dono[v] in gs for v in vs) * 2 >= len(vs)]; ids = sorted({v for vs in meus for v in vs})
        if len(ids) < 8: print('UNHA sem dedo', L, dedo); continue
        ix = {v: i for i, v in enumerate(ids)}; bv = BVHTree.FromPolygons([POS[v] for v in ids], [[ix[v] for v in vs] for vs in meus])
        a = (p3 - p2).normalized(); ponta = max((POS[v] - p2).dot(a) for v in ids); fim = [POS[v] for v in ids if (POS[v] - p2).dot(a) > ponta - .016]; meio = sum(fim, Vector()) / len(fim)
        costas = Vector((sx * .75, -.66, 0)) if dedo == 'Thumb' else Vector((sx, 0, 0)); d = (costas - a * costas.dot(a)).normalized(); w = a.cross(d)
        larg = min(max((max((q - meio).dot(w) for q in fim) - min((q - meio).dot(w) for q in fim)) * .5, .005), .0085) * .70; comp = larg * 1.22; c = meio + a * (ponta - comp - .0030 - (meio - p2).dot(a))
        xy = [(0, 0)] + [(copysign(abs(cos(t_)) ** .75, cos(t_)) * larg * e, copysign(abs(sin(t_)) ** .75, sin(t_)) * comp * e) for e in AN for t_ in (2 * pi * k / N_ for k in range(N_))]
        hs = [bv.ray_cast(c + w * x + a * y + d * .03, -d, .06)[0] for x, y in xy]; h0 = [(h - c).dot(d) if h else None for h in hs]; ref = h0[0] if h0[0] is not None else max(h for h in h0 if h is not None)
        bons = [(x, y, h) for (x, y), h in zip(xy, h0) if h is not None and abs(h - ref) < larg * .9]      # a pele do dedo vira uma curva lisa
        M_ = lambda x, y: [1, x / larg, y / comp, (x / larg) ** 2, x * y / larg / comp, (y / comp) ** 2]
        q_, *_ = np.linalg.lstsq(np.array([M_(x, y) for x, y, _ in bons]), np.array([h for _, _, h in bons]), rcond=None); alt = lambda x, y: float(np.dot(M_(x, y), q_))
        pele_ = [((POS[v] - c).dot(w), (POS[v] - c).dot(a), (POS[v] - c).dot(d)) for v in ids]      # pontos da pele debaixo da unha: nenhum pode furar
        pele_ = [(x, y, h) for x, y, h in pele_ if (x / larg) ** 2 + (y / comp) ** 2 < 1.1 and abs(h - ref) < larg * .9]
        sobe = max(h - alt(x, y) for x, y, h in bons + pele_) + .0004; ini = len(pts)
        for k, (x, y) in enumerate(xy):
            pts.append(c + w * x + a * y + d * (alt(x, y) + sobe)); gx, gy = (alt(x + 1e-4, y) - alt(x - 1e-4, y)) / 2e-4, (alt(x, y + 1e-4) - alt(x, y - 1e-4)) / 2e-4; nor.append((d - w * gx - a * gy).normalized())
        for x, y in xy[-N_:]: pts.append(c + w * x * 1.03 + a * y * 1.03 + d * (alt(x, y) + sobe - .0030)); nor.append((w * x / larg + a * y / comp + d * .6).normalized())      # a beirada entra na pele
        novas = []
        for k in range(N_):
            q = (k + 1) % N_; novas.append([ini, ini + 1 + k, ini + 1 + q])
            for r_ in range(len(AN)): x = ini + 1 + r_ * N_; novas.append([x + k, x + N_ + k, x + N_ + q, x + q])
        faces += [f if (pts[novas[0][1]] - pts[novas[0][0]]).cross(pts[novas[0][2]] - pts[novas[0][0]]).dot(d) > 0 else f[::-1] for f in novas]
    return pts, nor, [(f, 'tecido+unha') for f in faces]
UNHAS = {'mao_E': unhas('E', 'Left', 1), 'mao_D': unhas('D', 'Right', -1)}
for s in SLOTS:
    nome = {'nariz': 'liso', 'olho': 'liso', 'boca': 'lisa'}.get(s.split('_')[0], 'padrao')
    ob, _ = extrair(f'{s}__{nome}', [s], col_slot(s), UNHAS.get(s)); registrar(ob, s, nome, True)

X, Y, ZZ = Vector((1, 0, 0)), Vector((0, 1, 0)), Vector((0, 0, 1))
FRENTE = Vector((0, -1, 0))
def rosto(p, prof):
    """Projeta (x,z) na superficie do rosto e afasta `prof` para a frente."""
    h = BVH.ray_cast(Vector((p.x, -1, p.z)), Y)[0]
    return h + FRENTE * prof

def pele(ps): return (ps, None, [normal_original(p) for p in ps])          # anel rente ao rosto, com a luz do rosto
def raio(poli, c, a):
    """Distancia de c ate o poligono (x, z) na direcao a."""
    dx, dz = cos(a), sin(a); melhor = 0
    for (x1, z1), (x2, z2) in zip(poli, poli[1:] + poli[:1]):
        x1 -= c[0]; x2 -= c[0]; z1 -= c[1]; z2 -= c[1]; ex, ez = x2 - x1, z2 - z1; det = dx * ez - dz * ex
        if abs(det) > 1e-12:
            t = (x1 * ez - z1 * ex) / det; u = (x1 * dz - z1 * dx) / det
            if t > 0 and -1e-6 <= u <= 1 + 1e-6: melhor = max(melhor, t)
    return melhor
def ate_borda(slot, c, ps, ts=(.25, .5, .75)):
    """Aneis de pele entre a borda do encaixe e o contorno ps, sempre sobre o rosto."""
    poli = [(POS[v].x, POS[v].z) for v in ANEL[slot]]; saida = []
    for t in ts:
        an_ = []
        for p in ps:
            a = atan2(p.z - c.z, p.x - c.x); d = raio(poli, (c.x, c.z), a); b_ = Vector((c.x + cos(a) * d, 0, c.z + sin(a) * d))
            an_.append(rosto(b_.lerp(Vector((p.x, 0, p.z)), t), 0))
        saida.append(pele(an_))
    return saida

# --- nariz ---
cn = Vector((EN['nariz']['peca'][0], 0, EN['nariz']['peca'][1])); M = 32
def an(rx, rz, dz, prof, n=2): return ([rosto(p, prof) for p in sup(cn + ZZ * dz, rx, rz, n, M, X, ZZ)], None)
def solto(rx, rz, dz, prof, n=2):   # anel plano, fora do rosto
    y = rosto(cn, 0).y - prof; return ([Vector((p.x, y, p.z)) for p in sup(cn + ZZ * dz, rx, rz, n, M, X, ZZ)], None)
def nariz(nome, aneis): loft('nariz', nome, ate_borda('nariz', cn, aneis[0][0]) + [pele(aneis[0][0])] + aneis[1:], X, ZZ, None, centro=cn)
nariz('anime', [an(.020, .017, 0, 0), an(.014, .013, -.001, .004), solto(.008, .009, -.004, .013), solto(.004, .005, -.006, .019), solto(.0015, .002, -.0065, .021)])
nariz('longo_retangular', [an(.0185, .0185, 0, 0, 5), an(.0150, .0160, 0, .003, 8), solto(.0145, .0155, -.001, .012, 8), solto(.0135, .0145, -.003, .078, 8), solto(.0120, .0130, -.003, .081, 8)])
# bola: comeca exatamente onde a esfera toca o rosto, com quina viva (duas normais no mesmo lugar)
R = .036; Cb = Vector((cn.x, rosto(cn, 0).y - .0305, cn.z))
def na_esfera(t, g): return Cb + Vector((R * cos(g) * cos(t), -R * sin(g), R * cos(g) * sin(t)))
def toque(t):
    a, b_ = math.radians(-85), 0.0
    for _ in range(40):
        m = (a + b_) / 2; p = na_esfera(t, m)
        if p.y > rosto(p, 0).y: a = m
        else: b_ = m
    return b_
TT = [2 * pi * i / M for i in range(M)]; GG = [toque(t) for t in TT]
bola = [([na_esfera(t, g) for t, g in zip(TT, GG)], None)]
for k in range(12):
    ps = [na_esfera(t, g + .0004 + (math.radians(80) - g) * k / 11) for t, g in zip(TT, GG)]
    bola.append((ps, None, [(p - Cb).normalized() for p in ps]))
TP = 'tecido+peca'      # pedaco da peca que aceita cor propria
nariz('bola', [(x[0], TP, *x[2:]) if k else x for k, x in enumerate(bola)])

# --- expressoes (receita em blender/expressoes.json): boca, palpebras e sobrancelha ---
with open(os.path.join(AQUI, '..', 'expressoes.json'), encoding='utf-8') as f_: EXPR = json.load(f_)
BOCAS = {**EXPR['fala'], **EXPR['boca']}
# --- olhos ---
def forma(tipo, t, sx):
    c, s = cos(t), sin(t); cx = c * sx          # cx: + = lado de fora do rosto
    if tipo == 'redondo': return c * .031, s * .035
    if tipo == 'anime': return c * .0325 * (1 - .10 * max(0, -s)), (s * .036 if s > 0 else s * .042)
    if tipo == 'amendoado': return c * .035, (abs(s) ** 1.2) * copysign(.022 if s > 0 else .018, s) + cx * .005
    if tipo == 'bravo': return c * .033, (s * .032 if s < 0 else s * .014 + cx * .010 * s)
IRIS = {'redondo': (.021, .023, 0), 'anime': (.023, .031, -.003), 'amendoado': (.017, .019, .002), 'bravo': (.018, .020, -.005)}
NR = OL['pontos']      # pontos por anel: os mesmos da borda do encaixe (aneis de quadrados, como no rosto de estudo)
TN = [2 * pi * i / NR for i in range(NR)]
def borda_ord(slot, c, rx, rz):
    return sorted((POS[v] for v in ANEL[slot]), key=lambda p: (atan2((p.z - c.z) / rz, (p.x - c.x) / rx) + .09) % (2 * pi))
def pele_entre(bd, xz, ts=(.25, .5, .75), prof=lambda t, j: 0):
    """Aneis de pele entre a borda do encaixe e o contorno xz, ponto a ponto, sobre o rosto."""
    return [pele([rosto(Vector((b_.x + (x - b_.x) * t, 0, b_.z + (z - b_.z) * t)), prof(t, j)) for j, (b_, (x, z)) in enumerate(zip(bd, xz))]) for t in ts]
def plana(q): return q, None
for L, sx in (('E', 1), ('D', -1)):
    ce = Vector((ox_ * sx + OL['meio'], 0, oz_)); slot = 'olho_' + L; bd = borda_ord(slot, ce, *OL['raios'])
    for tipo, (rx, rz, dz) in IRIS.items():
        def pt(x, z, prof): return rosto(ce + X * x + ZZ * z, prof)
        def alvo(t):      # onde as palpebras se encontram: perto da palpebra de baixo
            a = abs((t + pi) % (2 * pi) - pi); (xu, zu), (xl, zl) = forma(tipo, a, sx), forma(tipo, -a, sx)
            zm = forma(tipo, -pi / 2, sx)[1] * .86 + forma(tipo, pi / 2, sx)[1] * .14; xa = (xu + xl) / 2
            (x0, z0), (x1, z1) = forma(tipo, 0, sx), forma(tipo, pi, sx); u = (xa - x1) / (x0 - x1) * 2 - 1
            canto_ = (z0 + z1) / 2 + (z0 - z1) / 2 * u      # reta entre os cantos do olho
            return xa, canto_ + zm * .62 + (zm * .38) * (1 - u * u)      # curva suave, sem ponta em pe nos cantos
        ABERTO = {1.07: 0, 1.01: .0012, .97: .0006, .93: -.0060}
        CIMA = {1.07: .0014, 1.01: .0026, .97: .0018, .93: -.0030}; BAIXO = {1.07: 0, 1.01: -.0004, .97: -.0030, .93: -.0050}
        def canto(x):      # altura da reta entre os cantos do olho, e onde x fica nela (-1 dentro, 1 fora)
            (x0, z0), (x1, z1) = forma(tipo, 0, 1), forma(tipo, pi, 1); u = min(max((x * sx - x1) / (x0 - x1) * 2 - 1, -1), 1)
            return (z0 + z1) / 2 + (z0 - z1) / 2 * u, u
        def arco(t, a):      # olho feliz: as palpebras se juntam num arco para cima
            xa = alvo(t)[0]; zc, u = canto(xa); return xa, zc + forma(tipo, pi / 2, sx)[1] * (a[0] + (a[1] - a[0]) * (1 - u * u))
        def xz(esc, fecha):
            r_ = []
            if isinstance(fecha, dict) and 'cima' not in fecha and 'arco' not in fecha: fecha = False      # so o olhar muda
            if isinstance(fecha, dict) and 'cima' in fecha:      # palpebra mais baixa ou mais alta, sem fechar
                for t in TN:
                    x, z = forma(tipo, t, sx); zc, u = canto(x); a, b_ = fecha['cima' if sin(t) > 0 else 'baixo']; k_ = a + (b_ - a) * (u + 1) / 2
                    z_ = zc + (z - zc) * k_; r_.append((x * esc, z_ + z * (esc - 1)))
                return r_
            for t in TN:
                x, z = forma(tipo, t, sx)
                if fecha:
                    xa, za = alvo(t) if fecha is True else arco(t, fecha['arco']); s_ = sin(t); r_.append((xa * esc, za + copysign(1, s_) * (esc - 1) * .05 * min(1, abs(s_) * 2)))      # de fora para dentro: a de cima passa na frente
                else: r_.append((x * esc, z * esc))
            return r_
        def fechado(fecha): return fecha is True or bool(fecha and 'arco' in fecha)
        def anel_o(esc, fecha, mat=None):
            def prof(s_):      # nos cantos as duas palpebras se juntam aos poucos
                k_ = min(1, abs(s_) * 1.6); k_ = k_ * k_ * (3 - 2 * k_); m_ = (CIMA[esc] + BAIXO[esc]) / 2
                return m_ + ((CIMA if s_ > 0 else BAIXO)[esc] - m_) * k_
            return ([pt(x, z, prof(sin(t)) if fechado(fecha) else ABERTO[esc]) for t, (x, z) in zip(TN, xz(esc, fecha))], mat)
        def fundo(esc): return ([pt(x, z, -.0070) for x, z in xz(esc, False)], 'branco')
        lim = [(x * .925, z * .925) for x, z in (forma(tipo, t, sx) for t in TN)]
        def disco(rx, rz, prof, ox=0, oz=0):      # a palpebra corta a iris
            an_ = []
            for e in (1, .75, .5, .25):
                ps = []
                for a in (2 * pi * i / 40 for i in range(40)):
                    d = min(1 / math.sqrt((cos(a) / rx) ** 2 + (sin(a) / rz) ** 2), raio(lim, (ox, oz), a)) * e
                    ps.append(pt(ox + cos(a) * d, oz + sin(a) * d, prof))
                an_.append(ps)
            return an_
        def cilio(fecha):      # faixa propria em cima da palpebra; no olho fechado vira a linha. Comeca dentro do olho: de lado nao sobra fresta
            K = 26; rows = [[], [], [], []]
            if isinstance(fecha, dict) and 'arco' in fecha:      # segue o arco e encosta na pele dos dois lados: vista de lado continua uma linha so
                ar = [arco(pi * (.015 + .97 * k / K), fecha['arco']) for k in range(K + 1)]; ar = [(x * (1 + .05 * abs(1 - 2 * k / K) ** 3), z) for k, (x, z) in enumerate(ar)]
                for k in range(K + 1):
                    (xa, za), (x0, z0), (x1, z1) = ar[k], ar[max(k - 1, 0)], ar[min(k + 1, K)]; d_ = math.hypot(x1 - x0, z1 - z0); nx, nz = (z1 - z0) / d_, -(x1 - x0) / d_
                    if nz < 0: nx, nz = -nx, -nz
                    g = .5 + .5 * max(0, sin(pi * k / K)) ** .6
                    for r_, (h, p_) in enumerate(((-.0037, 0), (-.0036, .0006), (-.0002, .0046), (.0030, .0012))): rows[r_].append(pt(xa + nx * h * g, za + nz * h * g, p_))
                return [(rows, 'cilio')]
            for k in range(K + 1):
                t = pi * (.004 + .992 * k / K); g = sin(t) ** .5; c_ = cos(t) * sx; x, z = forma(tipo, t, sx); xa, za = alvo(t)
                desce = 0
                if isinstance(fecha, dict) and 'cima' in fecha: zc, u = canto(x); a, b_ = fecha['cima']; desce = (z - zc) * (a + (b_ - a) * (u + 1) / 2 - 1)      # a grossura do cilio nao muda
                fino = sin(t) ** .75; asa = math.exp(-((math.acos(max(-1, min(1, c_))) / pi - .13) / .075) ** 2)      # pontas finas e uma asinha no canto de fora
                for r_, (e0, dz_, p0, p1, w_) in enumerate(((1 - .07 * min(1, fino * 2.5), -.0018, -.0052, .0012, 0), (1 - .045 * min(1, fino * 2), -.0016, .0024, .0034, 0), (1.012 + .028 * fino, .0002, .0044, .0052, .4), (1.02 + (.10 + .05 * max(0, c_)) * fino, .0024 + .0010 * max(0, c_), .0016, .0026, 1))):
                    rows[r_].append(pt(xa * (1 + .035 * abs(cos(t)) ** 3), za + dz_ * (.35 + .65 * g), p1) if fechado(fecha) else pt(x * e0 + sx * .0036 * asa * w_, z * e0 + desce + .0014 * asa * w_, .0010 + (p0 - .0010) * min(1, fino * 1.6)))      # as pontas pousam na pele
            return [(rows, 'cilio')]
        def sombra(fecha):      # a palpebra faz sombra no branco do olho
            K = 18; rows = []
            for e0_ in (.93, .80, .66):
                r_ = []
                for k in range(K + 1):
                    t = pi * (.02 + .96 * k / K); x, z = forma(tipo, t, sx); desce = 0; e_ = .93 - (.93 - e0_) * min(1, sin(t) * 1.15) ** 1.5      # pontas finas
                    if isinstance(fecha, dict) and 'cima' in fecha: zc, u = canto(x); a, b_ = fecha['cima']; desce = (z - zc) * (a + (b_ - a) * (u + 1) / 2 - 1)
                    r_.append(pt(x * e_, z * e_ + desce, -.0055 - .0010 * min(1, (.93 - e_) / .13)))      # acompanha o fundo branco, logo a frente
                rows.append(r_)
            return [(rows, 'sombra_olho')]
        def dobra(fecha):      # risquinho da palpebra, acima do cilio
            K = 14; rows = [[], []]
            for k in range(K + 1):
                t = pi * (.20 + .60 * k / K); x, z = forma(tipo, t, sx); desce = 0; f_ = .08 + .92 * max(0, sin(pi * k / K)) ** .7
                if fechado(fecha): xa, za = alvo(t) if fecha is True else arco(t, fecha['arco']); desce = (za - z) * (.30 if fecha is True else .2)
                elif isinstance(fecha, dict) and 'cima' in fecha: zc, u = canto(x); a, b_ = fecha['cima']; desce = (z - zc) * (a + (b_ - a) * (u + 1) / 2 - 1) * .7
                for r_, h in enumerate((-.0005, .0005)): rows[r_].append(pt(x * 1.02, z + .0086 + desce + h * f_, .0011))
            return [(rows, 'cilio')]
        def olho(fecha):
            xf = [(ce.x + x, ce.z + z) for x, z in xz(1.07, fecha)]
            ps = pele_entre(bd, xf, prof=lambda t, j: (.0014 * t * max(0, sin(TN[j])) if fechado(fecha) else 0))
            ki = fecha.get('iris', 1) if isinstance(fecha, dict) else 1
            gx, gz = fecha.get('olhar', (0, 0)) if isinstance(fecha, dict) else (0, 0); gx *= forma(tipo, 0, 1)[0] - .005 if tipo == 'amendoado' else forma(tipo, 0, 1)[0]; gz *= forma(tipo, pi / 2, 1)[1]; cz_ = dz + gz; a_, b_ = rx * ki, rz * ki
            def lugar(q): return min(max((q.x - ce.x + rx) / (2 * rx), 0), 1), min(max((q.z - ce.z - (dz - rz)) / (2 * rz), 0), 1)      # 0 a 1 dentro da iris
            return (ps + [pele(anel_o(1.07, fecha)[0]), anel_o(1.01, fecha), anel_o(.97, fecha), anel_o(.93, fecha, 'cilio'), fundo(.80)],
                    [(disco(a_, b_, -.0050, gx, cz_), 'iris', lugar),
                     (disco(a_ * .30, b_ * .27, -.0034, gx - a_ * .36, cz_ + b_ * .42), 'reflexo'), (disco(a_ * .14, b_ * .12, -.0034, gx + a_ * .40, cz_ - b_ * .44), 'reflexo')], cilio(fecha) + sombra(fecha) + dobra(fecha))
        an_a, ex_a, ti_a = olho(False)
        fim_o = lambda q: (pt(q.x - ce.x, q.z - ce.z, -.0070), None)
        loft(slot, tipo, an_a, X, ZZ, None, centro=ce, extra=ex_a, tiras=ti_a, grade=fim_o, chaves={'piscar_' + L: olho(True), **{f'{n_}_{L}': olho(x_) for n_, x_ in EXPR['olho'].items()}, **{n_: olho(x_) for n_, x_ in EXPR['olhar'].items()}})

# --- boca ---
KB = EN['boca']; cb = Vector((KB['peca'][0], 0, KB['peca'][1])); bdb = borda_ord('boca', Vector((KB['corte'][0], 0, KB['corte'][1])), *KB['raios'])
def fboca(tipo, t):
    c, s = cos(t), sin(t)
    return {'neutra': (c * .024, s * .0022), 'sorriso': (c * .040, s * (.0030 if s > 0 else .0150) + c * c * .0035), 'aberta_O': (c * .0135, s * .0145)}[tipo]
for tipo in ('neutra', 'sorriso', 'aberta_O'):
    def contorno(chave):
        if chave is None: return [fboca(tipo, t) for t in TN]
        b_ = BOCAS[chave]; w_, up_, dn_ = b_['largo'], b_['sobe'], b_['desce']; alto = .0025 if tipo == 'sorriso' and 'curva' not in b_ else 0
        return [(cos(t) * w_, sin(t) * (up_ if sin(t) > 0 else dn_) + cos(t) ** 2 * (alto + b_.get('curva', 0)) + b_.get('altura', 0)) for t in TN]
    def pb(x, z, prof): return rosto(cb + X * x + ZZ * z, prof)
    def boca(chave):
        ct = contorno(chave)
        fora_ = [(x * 1.08, z + sin(t) * .0030) for t, (x, z) in zip(TN, ct)]
        ps = pele_entre(bdb, [(cb.x + x, cb.z + z) for x, z in fora_])
        hd = {'neutra': -.002, 'sorriso': .0048, 'aberta_O': .0035}[tipo] if chave is None else BOCAS[chave]['dentes']; b_ = BOCAS.get(chave, {}); al_, cv_ = b_.get('altura', 0), b_.get('curva', 0)
        def dentro(x, z, e, t): return x * e, (z - al_) * e + al_ + cv_ * cos(t) ** 2 * (e * e - e)      # encolhe seguindo a curva da boca
        wd = max(x for x, _ in ct) * .93; cima_ = sorted((x, z) for tt_, (x, z) in zip(TN, ct) if sin(tt_) > -1e-6)
        def labio(x): return float(np.interp(x, [q for q, _ in cima_], [q for _, q in cima_]))
        # do lado de dentro do labio de cima; as tres linhas nunca se cruzam, mesmo escondidas
        dentes = [[pb(wd * u, labio(wd * u) + .0060 - (.0060 + (hd + .0015) * (1 - u * u) ** .6 - .0015) * k_, -.0062 - .0012 * u * u) for u in (-1 + k / 6 for k in range(13))] for k_ in (0, .5, 1)]
        lingua = [[pb(cos(a) * .0150 * e, -.0145 + sin(a) * .0070 * e, -.0098 + .0030 * (1 - e * e)) for a in (2 * pi * i / 20 for i in range(20))] for e in (1, .75, .5, .25)]
        return (ps + [pele([pb(x, z, 0) for x, z in fora_]), ([pb(x, z, .0010) for x, z in ct], None), ([pb(*dentro(x, z, .95, t), -.0040) for t, (x, z) in zip(TN, ct)], 'boca_dentro'), ([pb(*dentro(x, z, .90, t), -.0120) for t, (x, z) in zip(TN, ct)], 'boca_dentro')],
                [(lingua, 'lingua')], [(dentes, 'dente')])
    an_a, ex_a, ti_a = boca(None)
    loft('boca', tipo, an_a, X, ZZ, None, centro=cb, extra=ex_a, tiras=ti_a, grade=plana, chaves={k: boca(k) for k in BOCAS})

# --- orelhas ---
for L, sx, s in (('E', 1, 'Left'), ('D', -1, 'Right')):
    b = ANEL['orelha_' + L]; c = sum((POS[v] for v in b), Vector()) / len(b); n = ORELHA[s][1]
    up = (ZZ - n * ZZ.dot(n)).normalized(); fr = n.cross(up).normalized()
    ru = max(abs((POS[v] - c).dot(up)) for v in b); rf = max(abs((POS[v] - c).dot(fr)) for v in b)
    tras = (Y - n * Y.dot(n)).normalized()
    # aneis um a um com a borda; os angulos vao ficando iguais para dentro
    a_ = lambda p: (atan2((p - c).dot(up), (p - c).dot(fr)) + .12) % (2 * pi) - .12
    sq = sorted((POS[v] for v in b), key=a_); NB = len(sq); assert abs(a_(sq[0])) < .12
    tt = [(atan2((q - c).dot(up) / ru, (q - c).dot(fr) / rf) + .12) % (2 * pi) - .12 for q in sq]
    fase = sum(x - 2 * pi * i_ / NB for i_, x in enumerate(tt)) / NB
    def angs(e): return [x + (fase + 2 * pi * i_ / NB - x) * e for i_, x in enumerate(tt)]
    # sem orelha: chapa fina que passa pela borda e continua a curva da cabeca em volta
    el_ = lambda p: math.hypot((p - c).dot(fr) / rf, (p - c).dot(up) / ru)
    volta = [p for p in POS.values() if 1.02 < el_(p) < 1.7 and p.x * sx > .05 and abs((p - c).dot(n)) < .05]
    D_ = sq + volta; yz = np.array([[q.y, q.z] for q in D_]); nd = len(D_)
    phi = lambda r2: np.where(r2 > 1e-16, r2 * np.log(np.maximum(r2, 1e-16)), 0) / 2
    A_ = np.zeros((nd + 3, nd + 3)); A_[:nd, :nd] = phi(((yz[:, None] - yz[None]) ** 2).sum(-1))
    A_[range(len(sq), nd), range(len(sq), nd)] += 2e-4      # em volta so orienta; na borda e exato
    A_[:nd, nd] = A_[nd, :nd] = 1; A_[:nd, nd + 1:] = yz; A_[nd + 1:, :nd] = yz.T
    W_ = np.linalg.solve(A_, np.array([q.x * sx for q in D_] + [0, 0, 0]))
    def lisa_(y, z): return float(phi(((yz - [y, z]) ** 2).sum(-1)) @ W_[:nd] + W_[nd] + W_[nd + 1] * y + W_[nd + 2] * z)
    print('CHAPA', L, 'pontos em volta', len(volta), 'erro na borda', max(abs(lisa_(q.y, q.z) - q.x * sx) for q in sq))
    def liso_p(q):
        h_ = 1e-4
        return Vector((lisa_(q.y, q.z) * sx, q.y, q.z)), Vector((sx, -(lisa_(q.y + h_, q.z) - lisa_(q.y - h_, q.z)) / (2 * h_), -(lisa_(q.y, q.z + h_) - lisa_(q.y, q.z - h_)) / (2 * h_))).normalized()
    def liso_(e):
        pn = [liso_p(c + (fr * cos(x) * rf + up * sin(x) * ru) * e) for x in angs(1)]
        return ([x for x, _ in pn], None, [y for _, y in pn])
    loft('orelha_' + L, 'sem_orelha', [liso_(.84), liso_(.68)], fr, up, None, centro=c, grade=liso_p)
    # orelha padrao: os pontos que estao sobre a cabeca (nao na aba) recebem a luz da cabeca lisa
    op = bpy.data.objects[f'orelha_{L}__padrao']; mo = op.data; chave = {tuple(POS[v]) for v in b}
    ns = {}
    for l_, c_n in zip(mo.loops, mo.corner_normals): ns[l_.vertex_index] = c_n.vector.copy()
    muda = 0
    for v in mo.vertices:
        if tuple(v.co) in chave: continue
        q_, nl = liso_p(v.co); dist_ = abs(v.co.x - q_.x); k_ = max(0, 1 - dist_ / .006)
        if k_ > 0 and el_(v.co) > .45: ns[v.index] = ns[v.index].lerp(nl, k_).normalized(); muda += 1
    mo.normals_split_custom_set_from_vertices([ns[i] for i in range(len(mo.vertices))]); print('LUZ ORELHA', L, 'pontos ajustados', muda)
    def an_e(d, sobe, atras, eu, ef): return ([c + n * d + up * (sobe + sin(x) * ru * eu) + tras * atras + fr * (cos(x) * rf * ef) for x in angs(1)], None)
    def domo(ult, eixo, alt):      # tampa arredondada
        o_ = sum(ult[0], Vector()) / NB; rm = max((x - o_).length for x in ult[0])
        return lambda q: (q + eixo.normalized() * alt * max(0, 1 - ((q - o_).length / rm) ** 2), None)
    ae = [an_e(.010, .002, .004, .92, .80), an_e(.030, .012, .014, .68, .55), an_e(.055, .026, .028, .42, .35), an_e(.078, .040, .040, .16, .16)]
    loft('orelha_' + L, 'elfo', ae, fr, up, None, centro=c, grade=domo(ae[-1], n * .023 + up * .014 + tras * .012, .009))
    ar_ = [an_e(.004, 0, 0, .75, 1.0), an_e(.012, 0, 0, .75, 1.0), an_e(.013, 0, 0, 1.0, 1.3), an_e(.024, 0, 0, 1.0, 1.3), an_e(.025, 0, 0, .45, .6), an_e(.050, 0, 0, .25, .3)]
    ar_ = [(ps_, TP if k else None) for k, (ps_, _) in enumerate(ar_)]
    loft('orelha_' + L, 'robo', ar_, fr, up, None, centro=c, grade=domo(ar_[-1], n, .009))
    # --- maos ---
    slot = 'mao_' + L; b = ANEL[slot]; c = sum((POS[v] for v in b), Vector()) / len(b)
    e = PL[s]['pulso'][1]; u = (Y - e * Y.dot(e)).normalized(); w = e.cross(u).normalized(); r = sum((POS[v] - c).length for v in b) / len(b)
    topo = max((POS[v] - c).dot(e) for v in b)
    def an_m(d, rr, off=0): return (sup(c + e * (d + topo) + w * off, rr, rr, 2, 20, u, w), None)
    R = .036; bola = [an_m(.006, r * .95)]
    for g in (-50, -25, 0, 25, 50, 72): bola.append(an_m(.036 + R * sin(math.radians(g)), R * cos(math.radians(g))))
    bola = [(ps_, TP if k else None) for k, (ps_, _) in enumerate(bola)]
    loft(slot, 'bola', bola, u, w, s + 'Hand', centro=c)
    gancho = [an_m(.005, r * 1.15), an_m(.018, r * 1.15), an_m(.020, r * .45)]
    for i in range(9):                                # curva do gancho: ligeiramente mais de meia volta
        a = math.radians(i * 26); rc = .022; eixo = -w if (-w).dot(X * sx) < 0 else w
        cen = c + e * (.030 + topo + rc * sin(a)) + eixo * (rc * (1 - cos(a))); tang = (e * cos(a) + eixo * sin(a)).normalized()
        w2 = u.cross(tang).normalized(); w2 = w2 if w2.dot(w * cos(a) - e * 0) > 0 or i > 3 else -w2
        rr = r * .42 * (1 - i / 10)
        ex = (eixo * cos(a) - e * sin(a)).normalized() * (1 if eixo.dot(w) > 0 else -1)
        gancho.append((sup(cen, rr, rr, 2, 20, u, ex), None))
    gancho = [(ps_, TP if k > 1 else None) for k, (ps_, _) in enumerate(gancho)]
    loft(slot, 'gancho', gancho, u, w, s + 'Hand', centro=c)
    def grande(p, c=c, e=e):
        k = min(max((p - c).dot(e) / .03, 0), 1); k = k * k * (3 - 2 * k); return c + (p - c) * (1 + .55 * k)
    deformada(slot, 'grande', grande)
    # --- pes ---
    slot = 'pe_' + L; b = ANEL[slot]; c = sum((POS[v] for v in b), Vector()) / len(b)
    zmin = min(POS[v].z for v in b); fz = min(zmin / .075, 1)
    def an_p(z, rx, ry, dy=0, n=2): return (sup(Vector((c.x + .002 * sx, c.y + dy, z * fz)), rx, ry, n, 28, X, Y), None)
    com_cor = lambda an_: [(ps_, TP if k else None) for k, (ps_, _) in enumerate(an_)]
    loft(slot, 'casco', com_cor([an_p(.066, .033, .034), an_p(.052, .041, .042), an_p(.045, .036, .037), an_p(.004, .047, .050, -.006), an_p(.0, .044, .047, -.006)]), X, Y, s + 'Foot', centro=c)
    loft(slot, 'bloco', com_cor([an_p(.068, .036, .038, 0, 3), an_p(.058, .043, .050, -.012, 5), an_p(.050, .047, .068, -.026, 7), an_p(.006, .049, .072, -.028, 7), an_p(.0, .046, .069, -.028, 7)]), X, Y, s + 'Foot', centro=c)
    def pezao(p, c=c, zmin=zmin):
        k = min(max((zmin - p.z) / .03, 0), 1); k = k * k * (3 - 2 * k)
        return Vector((c.x + (p.x - c.x) * (1 + .35 * k), c.y + (p.y - c.y) * (1 + .6 * k), p.z))
    deformada(slot, 'grande', pezao)

# pecas importadas que se costuram no corpo
import importadas
CAB_ = [POS[v] for vs, _ in FACES['cabeca'] for v in vs]
def perto(p): h_, n_, *_ = BVH.find_nearest(p); return h_, n_
CTX = dict(bm=bm, cabeca=cabeca, normal=normal_original, afasta=lambda c_: PADROES['camadas'][str(c_)], G=G, corpo=K['nome'], perto=perto, raio=lambda p: BVH.ray_cast(p, Y)[0], texturas=TEXTURAS, caixa_da_cabeca=(Vector([min(p[i] for p in CAB_) for i in range(3)]), Vector([max(p[i] for p in CAB_) for i in range(3)])))
for b_, p_ in PARTES.items():
    if p_.get('tipo') == 'roupa': continue
    for var_, rec in p_['variantes'].items():
        if 'importada' not in rec: continue
        for slot_ in ([b_ + '_E', b_ + '_D'] if p_.get('lados') else [b_]):
            an_ = ANEL[slot_]; pts_, faces_, uvs_, pesos_, nor_ = importadas.encaixe(CTX, slot_, rec, an_, POS, [PESO[v] for v in an_], lambda p: PESO[kd.find(p)[1]], [NORMAL[v] for v in an_])
            ob = objeto(f'{slot_}__{var_}', pts_, faces_, None, pesos_, nor_, col_slot(slot_), uvs_); registrar(ob, slot_, var_, False); print('IMPORTADA', ob.name, 'v', len(pts_))

# ---------- 3b. roupas, cabelo e sobrancelha (receitas em blender/partes) ----------
import roupas, cabelos, sobrancelhas
ROUPAS_P = {b: p for b, p in PARTES.items() if p.get('tipo') == 'roupa'}; SB = dict(EXPR['sobrancelha'], **{k: PARTES['sobrancelha'][k] for k in ('altura', 'variantes')})
with open(os.path.join(AQUI, '..', 'penteados.json'), encoding='utf-8') as f_: bpy.context.scene['penteados'] = f_.read()
def dos_lados(n): return [n + '_E', n + '_D']
CONTROLES = ['piscar_E', 'piscar_D'] + list(EXPR['fala']) + list(EXPR['boca']) + list(EXPR['olhar']) + [x for n in list(EXPR['olho']) + list(SB['chaves']) for x in dos_lados(n)]
PRONTAS = {}      # nas receitas prontas, "olho_feliz" vale para os dois lados
for n_, x_ in EXPR['prontas'].items():
    PRONTAS[n_] = {}
    for k, v in x_.items():
        for c_ in ([k] if k in CONTROLES else dos_lados(k)):
            assert c_ in CONTROLES, (n_, k)
            if v: PRONTAS[n_][c_] = v
bpy.context.scene['expressoes'] = json.dumps(dict(controles=CONTROLES, fala=list(EXPR['fala']), prontas=PRONTAS))
CLS = sorted(set(cl.values())); camada_cl = bm.faces.layers.int.new('classe')
for i_, f in enumerate(bm.faces): f[camada_cl] = CLS.index(CLASSE_FINAL[i_])
MOLAS, COBERTA = {}, {}; C_ROUPA = colecao('Roupas'); CTX['nomes'] = CLS
BVH_T = BVHTree.FromPolygons([v.co.copy() for v in bm.verts], [[v.index for v in f.verts] for f in bm.faces if not CLS[f[camada_cl]].startswith(('braco_', 'antebraco_', 'mao_'))])
def perto_sem_bracos(p): h_, n_, *_ = BVH_T.find_nearest(p); return h_, n_
CTX['perto_sem_bracos'] = perto_sem_bracos
def so_de_um_lado(sx, pts, faces, pesos, uvs, chaves):
    """Metade da peca: as faces do lado esquerdo (sx 1) ou direito (-1). Chave que nao mexe nesse lado fica de fora."""
    fs = [(f, u) for f, u in zip(faces, uvs) if sum(pts[i].x for i in f[0]) * sx > 0]; ids = sorted({i for (f, _), _ in fs for i in f}); ix = {i: k for k, i in enumerate(ids)}
    ch = {n: [ps[i] for i in ids] for n, ps in chaves.items() if any((ps[i] - pts[i]).length > 1e-7 for i in ids)}
    return [pts[i] for i in ids], [([ix[i] for i in f], m) for (f, m), _ in fs], [pesos[i] for i in ids], [u for _, u in fs], ch
for b_, R_ in ROUPAS_P.items():
    for var_, rec in R_['variantes'].items():
        ch_sb = {}
        if b_ == 'sobrancelha' and 'importada' in rec: pts_, faces_, pesos_, uvs_, ch_sb = importadas.sobrancelha(CTX, rec, rosto, {L: importadas.meio([POS[v] for v in ANEL['olho_' + L]]) for L in 'ED'}, SB['chaves']); mola_, cob_ = None, set()
        elif b_ == 'sobrancelha': pts_, faces_, pesos_, uvs_, ch_sb = sobrancelhas.fazer(rosto, lambda p: PESO[kd.find(p)[1]], {'E': (ox_ + OL['meio'], oz_), 'D': (-ox_ + OL['meio'], oz_)}, SB, rec); mola_, cob_ = None, set()
        else: pts_, faces_, pesos_, uvs_, mola_, cob_ = (importadas if 'importada' in rec else cabelos if b_.startswith('cabelo-') else roupas).fazer(CTX, b_, var_, rec); COBERTA[f'{b_}__{var_}'] = cob_
        assert not (R_.get('lados') and (mola_ or cob_ or rec.get('cobre'))), f'{b_}: peca com lados nao pode ter mola nem esconder pele'
        # uma peca pode ter grupos com balanco diferente: cada um vira uma entrada
        ms_ = mola_ if isinstance(mola_, list) else [mola_] if mola_ else []
        for i_, m_ in enumerate(ms_): MOLAS[f'{b_}__{var_}' + (f'#{i_}' if i_ else '')] = m_
        if ms_: USOU[b_, var_].add('*mola')
        for slot_, sx_ in (((b_ + '_E', 1), (b_ + '_D', -1)) if R_.get('lados') else ((b_, 0),)):
            dados = so_de_um_lado(sx_, pts_, faces_, pesos_, uvs_, ch_sb) if sx_ else (pts_, faces_, pesos_, uvs_, ch_sb)
            ob = objeto(f'{slot_}__{var_}', dados[0], dados[1], None, dados[2], {}, C_ROUPA, dados[3])
            for n_, ps_ in dados[4].items():
                if not me_chaves(ob): ob.shape_key_add(name='Basis', from_mix=False)
                ob.shape_key_add(name=n_, from_mix=False).data.foreach_set('co', [x for p in ps_ for x in p])
            ob['slot'] = slot_; ob['roupa'] = b_; ob['variante'] = var_; ob['ativa'] = var_ == R_['padrao']; ob['cobre'] = ','.join(rec.get('cobre', [])); ob.hide_viewport = ob.hide_render = not ob['ativa']
            print('ROUPA', ob.name, 'v', len(dados[0]), 'f', len(dados[1]))
# o que cada peca deixa mudar: so os campos que ela tem como usar
def usa(b, v): return lambda d: '*mola' in USOU[b, v] if d['canal'] == 'movimento' else bool((set(partes.materiais(d)) | {m for m, x in partes.pintam(PARTES[b]).items() if d['id'] in x}) & USOU[b, v])
INFO = {}
for b_, p_ in PARTES.items():
    INFO[b_] = {k: p_.get(k, x) for k, x in (('nome', b_), ('aba', ''), ('ordem', 0), ('lados', False), ('padrao', ''))} | dict(roupa=p_.get('tipo') == 'roupa', opcional=p_.get('opcional', False), variantes={})
    for v_, r_ in p_['variantes'].items():
        cs_ = partes.campos(PADROES, p_, v_, usa(b_, v_))
        for d in cs_: d['alvos'] = [m for m in partes.materiais(d) if m in USOU[b_, v_]]; d.pop('material', None); d.update(canal='pintura', alvos=[m for m, x in partes.pintam(p_).items() if d['id'] in x]) if not d['alvos'] and d['canal'] == 'cor' else None; d['paleta'] = bool(d['alvos']) and d['alvos'][0] in CELAS[b_]
        sobra_ = USOU[b_, v_] - {m for d in cs_ for m in d['alvos']} - {'*mola'}; assert not sobra_, f'{b_} {v_}: sem campo para pintar {sobra_}'
        INFO[b_]['variantes'][v_] = dict(nome=r_.get('nome', ''), cobre=r_.get('cobre', []), campos=cs_, **({'serve_em': r_['serve_em']} if 'serve_em' in r_ else {}))
    objs = {(o['slot'], o['variante']) for o in bpy.data.objects if 'slot' in o and o['slot'].split('_')[0] == b_}; slots_ = [b_ + '_E', b_ + '_D'] if p_.get('lados') else [b_]
    assert objs == {(s, v) for s in slots_ for v in p_['variantes']}, (b_, objs ^ {(s, v) for s in slots_ for v in p_['variantes']})
bpy.context.scene['partes'] = json.dumps(INFO, ensure_ascii=False); bpy.context.scene['paletas'] = json.dumps({b: dict(lado=LADO_P[b], celas=c, pinturas=PARTES[b].get('pinturas', {})) for b, c in CELAS.items()})
for b_, p_ in PARTES.items():
    for m_, x_ in partes.pintam(p_).items(): assert x_ <= {d['id'] for v_ in p_['variantes'] for d in partes.campos(PADROES, p_, v_)}, (b_, m_, 'pintura usa campo que nao existe')
for x_, ns_ in PADROES['desenhos'].items():
    for n_ in ns_: im_ = bpy.data.images.load(os.path.join(AQUI, '..', 'desenhos', x_, n_ + '.png')); im_.name = f'desenho_{x_}_{n_}'; im_.pack(); im_.use_fake_user = True
print('PALETAS', {b: len(c) for b, c in CELAS.items()}, 'CAMPOS', {b: max(len(v['campos']) for v in i['variantes'].values()) for b, i in INFO.items()})

# mapa "cobre" na malha do corpo: cada face guarda, num numero, quais roupas a escondem (1 = a primeira da lista, 2 = a segunda, 4 = a terceira...)
MASCARA = [n for n in COBERTA if COBERTA[n]]; uv_c = corpo.data.uv_layers.new(name='cobre', do_init=False); ch_ = [roupas.chave(v.co) for v in corpo.data.vertices]
for p_ in corpo.data.polygons:
    k_ = sum(1 << i for i, n in enumerate(MASCARA) if all(ch_[v] in COBERTA[n] for v in p_.vertices))
    for l_ in p_.loop_indices: uv_c.data[l_].uv = (k_, 1 + corpo.data.loops[l_].vertex_index)      # o segundo numero e o ponto (de 1 em diante): as pecas em arquivo proprio dizem por ele o que escondem
for n_ in MASCARA: bpy.data.objects[n_]['pele'] = [p_.index for p_ in corpo.data.polygons if all(ch_[v] in COBERTA[n_] for v in p_.vertices)]
corpo.data.uv_layers.active_index = 0
assert len(MASCARA) <= 24, 'o mapa cobre so guarda 24 roupas'
print('MASCARA', {n: sum(1 for p_ in corpo.data.polygons if int(uv_c.data[p_.loop_start].uv[0]) >> i & 1) for i, n in enumerate(MASCARA)}, 'de', len(corpo.data.polygons))
bpy.context.scene['mascara'] = ','.join(MASCARA)

# ---------- 4. animacao de teste ----------
bpy.context.scene.render.fps = 24; sc = bpy.context.scene; sc.frame_start, sc.frame_end = 1, 60
def girar(osso, eixo, graus, quadro):
    pb = arm.pose.bones['mixamorig:' + osso]; pb.rotation_mode = 'QUATERNION'
    Rm = (arm.matrix_world @ pb.bone.matrix_local).to_quaternion()
    pb.rotation_quaternion = Rm.inverted() @ Quaternion(eixo, math.radians(graus)) @ Rm
    pb.keyframe_insert('rotation_quaternion', frame=quadro)
for q, a in ((1, 0), (16, 1), (31, 0), (46, -1), (60, 0)):
    for s, sx in LADOS.items():
        k = a * sx
        girar(s + 'UpLeg', X, 30 * k, q); girar(s + 'Leg', X, 45 * max(0, -k), q); girar(s + 'Foot', X, 30 * k, q)
        girar(s + 'Arm', Y, -35 * sx * abs(a), q); girar(s + 'ForeArm', X, -45 * abs(a), q); girar(s + 'Hand', Y, -45 * sx * a, q)
    girar('Head', ZZ, 25 * a, q); girar('Spine1', ZZ, -12 * a, q)
if arm.animation_data and arm.animation_data.action: arm.animation_data.action.name = 'teste_juntas'

# rosto: os controles moram num objeto vazio; as shape keys de qualquer peca seguem por driver
rosto_ob = bpy.data.objects.new('Rosto', None); bpy.context.scene.collection.objects.link(rosto_ob); rosto_ob.empty_display_size = .05; rosto_ob.hide_viewport = True
CTRL = CONTROLES
for k in CTRL:
    rosto_ob[k] = 0.0; rosto_ob.id_properties_ui(k).update(min=0, max=1, soft_min=0, soft_max=1)
def pose_rosto(q, **v):
    for k in CTRL:
        if k in v: rosto_ob[k] = float(v[k]); rosto_ob.keyframe_insert(f'["{k}"]', frame=q)
for q, v in ((1, 0), (6, 0), (8, 1), (9, 1), (12, 0), (38, 0), (40, 1), (41, 1), (44, 0), (60, 0)): pose_rosto(q, piscar_E=v, piscar_D=v)
for q, f_ in ((1, None), (14, 'boca_fechada'), (18, 'boca_A'), (23, 'boca_E'), (28, 'boca_I'), (33, 'boca_O'), (38, 'boca_U'), (43, 'boca_A'), (47, 'boca_fechada'), (51, 'boca_O'), (56, None), (60, None)):
    pose_rosto(q, **{k: (1 if k == f_ else 0) for k in EXPR['fala']})
rosto_ob.animation_data.action.name = 'teste_rosto'; rosto_ob.animation_data.action.use_fake_user = True
for q in (16, 46):     # joelho deve apontar para a frente (-Y) e cotovelo para tras (+Y)
    sc.frame_set(q)
    for s in LADOS:
        h = lambda n: arm.matrix_world @ arm.pose.bones['mixamorig:' + s + n].head
        j = h('Leg') - (h('UpLeg') + h('Foot')) / 2; c_ = h('ForeArm') - (h('Arm') + h('Hand')) / 2
        print('DOBRA', q, s, f'joelho_y={j.y:.4f} cotovelo_y={c_.y:.4f}')
# ---------- 5. conferir emendas em todos os quadros e todas as pecas ----------
pecas = [o for o in bpy.data.objects if 'slot' in o and 'roupa' not in o]; estado = {o: o.hide_viewport for o in pecas}
for o in pecas: o.hide_viewport = False
pior = defaultdict(float); dn = defaultdict(float)
nref = [c.vector.copy() for c in corpo.data.corner_normals]
ncorpo = {}
for l, n in zip(corpo.data.loops, nref): ncorpo.setdefault(l.vertex_index, n)
for o in pecas:
    for l, cn_ in zip(o.data.loops, o.data.corner_normals):
        p = o.data.vertices[l.vertex_index].co
        for v in ANEL[o['slot']]:
            if (POS[v] - p).length < 1e-6:
                dn[o.name] = max(dn[o.name], math.degrees(cn_.vector.angle(ncorpo[mapa_corpo[v]], 0)))
for q in range(1, 61):
    sc.frame_set(q); dg = bpy.context.evaluated_depsgraph_get()
    ce_ = corpo.evaluated_get(dg).data.vertices
    for o in pecas:
        ev = o.evaluated_get(dg).data.vertices
        if o.name not in ncorpo:
            ncorpo[o.name] = [(mapa_corpo[v], min(o.data.vertices, key=lambda t: (t.co - POS[v]).length).index) for v in ANEL[o['slot']]]
        for a, b_ in ncorpo[o.name]: pior[o.name] = max(pior[o.name], (ce_[a].co - ev[b_].co).length)
for o, h in estado.items(): o.hide_viewport = h
sc.frame_set(1)
print(f'EMENDAS pecas={len(pecas)} maior_fresta={max(pior.values()):.8f} maior_dif_normal={max(dn.values()):.3f} graus')
for n in sorted(pior): print('  PECA', n, f'fresta={pior[n]:.8f}', f'normal={dn[n]:.3f}', 'v', len(bpy.data.objects[n].data.vertices))

# ---------- 6. marcar as bordas na malha, com nome, e salvar ----------
# borda_<encaixe>: quem for fazer peca nova sabe quais vertices precisam coincidir. Sem numero de vertice em arquivo nenhum.
for o in [corpo] + pecas:
    for s in SLOTS: o.vertex_groups.new(name='borda_' + s)       # mesma ordem em todas: a colagem usa a posicao do grupo
for s in SLOTS: corpo.vertex_groups['borda_' + s].add([mapa_corpo[v] for v in ANEL[s]], 1.0, 'REPLACE')
for o in pecas:
    kdp = KDTree(len(o.data.vertices)); [kdp.insert(v.co, v.index) for v in o.data.vertices]; kdp.balance()
    for v in ANEL[o['slot']]:
        _, i_, d_ = kdp.find(POS[v]); assert d_ < 1e-6, (o.name, d_)
        o.vertex_groups['borda_' + o['slot']].add([i_], 1.0, 'REPLACE')
bpy.context.scene['corpo'] = K['nome']
bpy.data.objects.remove(orig)
sys.path.insert(0, AQUI); import painel_pecas, medidas
medidas.preparar(arm, [o for o in bpy.data.objects if o.type == 'MESH'])   # controles de corpo
# ossos de mola e as coxas, que empurram o pano (raio: 9 de cada 10 pontos da pele ficam dentro)
import molas
COL = []
for s, (nl, _) in {'E': ('Left', 1), 'D': ('Right', -1)}.items():
    a_, b_ = cabeca(nl + 'UpLeg'), cabeca(nl + 'Leg'); ds = []
    for v in {v for k in FACES if k == 'coxa_' + s for vs, _ in FACES[k] for v in vs}:
        t_ = min(max((POS[v] - a_).dot(b_ - a_) / (b_ - a_).length_squared, 0), 1); ds.append((POS[v] - a_.lerp(b_, t_)).length)
    COL.append(dict(de=f'mixamorig:{nl}UpLeg', ate=f'mixamorig:{nl}Leg', escala=f'mixamorig:{nl}UpLeg_forma', raio=round(sorted(ds)[len(ds) * 9 // 10], 4)))
a_, b_ = cabeca('Spine1'), cabeca('Neck'); ds = []      # costas: seguram o cabelo comprido
for v in {v for k in FACES if k.startswith('torso') for vs, _ in FACES[k] for v in vs}:
    t_ = (POS[v] - a_).dot(b_ - a_) / (b_ - a_).length_squared
    if 0 < t_ < 1 and POS[v].y > 0: ds.append((POS[v] - a_.lerp(b_, t_)).length)
COL.append(dict(de='mixamorig:Spine1', ate='mixamorig:Neck', escala='mixamorig:Spine2_forma', raio=round(sorted(ds)[len(ds) // 2], 4)))
# bracos e maos: se mexem, entao empurram mesmo quando entram no lugar de repouso do cabelo ou da saia ("braco")
def raio_de(classe, a_, b_):
    ds = []
    for v in {v for k in FACES if k == classe for vs, _ in FACES[k] for v in vs}:
        t_ = (POS[v] - a_).dot(b_ - a_) / (b_ - a_).length_squared
        if 0 <= t_ <= 1: ds.append((POS[v] - a_.lerp(b_, t_)).length)
    return round(sorted(ds)[len(ds) * 3 // 4], 4)
for s, nl in {'E': 'Left', 'D': 'Right'}.items():
    for de_, ate_, classe, esc_ in (('Arm', 'ForeArm', 'braco_', 'Arm_forma'), ('ForeArm', 'Hand', 'antebraco_', 'ForeArm_forma'), ('Hand', 'HandMiddle2', 'mao_', 'Hand')):
        COL.append(dict(de=f'mixamorig:{nl}{de_}', ate=f'mixamorig:{nl}{ate_}', escala=f'mixamorig:{nl}{esc_}', raio=raio_de(classe + s, cabeca(nl + de_), cabeca(nl + ate_)), braco=True))
# as pernas empurram do mesmo jeito que os bracos, mas so o pano que pede ("pernas"): capa, vestido, cauda importados. 12 mm a mais, por causa da calca
for s, nl in {'E': 'Left', 'D': 'Right'}.items():
    for de_, ate_, classe in (('UpLeg', 'Leg', 'coxa_'), ('Leg', 'Foot', 'canela_')):
        COL.append(dict(de=f'mixamorig:{nl}{de_}', ate=f'mixamorig:{nl}{ate_}', escala=f'mixamorig:{nl}{de_}_forma', raio=round(raio_de(classe + s, cabeca(nl + de_), cabeca(nl + ate_)) + .012, 4), braco=True, perna=True))
print('COLISORES', COL); molas.preparar(arm, MOLAS, COL)
painel_pecas.register(); painel_pecas.de_fabrica()
for scr in bpy.data.screens:
    for ar in scr.areas:
        if ar.type == 'VIEW_3D':
            sp = ar.spaces.active; sp.shading.type = 'SOLID'; sp.shading.color_type = 'TEXTURE'; sp.show_region_ui = True; sp.shading.show_object_outline = False
            sp.overlay.show_bones = False; sp.overlay.show_relationship_lines = False
            sp.region_3d.view_perspective = 'ORTHO'; sp.region_3d.view_rotation = Quaternion((.7071, .7071, 0, 0)); sp.region_3d.view_location = (0, 0, .5); sp.region_3d.view_distance = 1.6
bpy.ops.wm.save_as_mainfile(filepath=SAIDA, compress=True)
