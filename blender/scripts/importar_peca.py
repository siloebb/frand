"""Transforma um modelo 3D numa peca do personagem. A peca fica guardada em blender/pecas/<parte>/<nome>.blend + .json.
No painel do Blender: aba "Pecas" > "Importar peca". Pelo terminal, com o modelo ja no lugar em cima do corpo:

  Blender -b --factory-startup blender/partes_teste.blend -P blender/scripts/importar_peca.py -- arquivo.glb chapeu meu_chapeu
    --titulo "Meu chapeu"     nome que aparece no painel
    --prende corpo            veste o corpo (dobra junto com a pele). Ou o nome de um osso: Head, Spine2, LeftHand... Sem isso, o normal da parte
    --escala 0.01  --gira 0 0 180  --move 0 0 0.1      arruma tamanho, giro (graus) e lugar, nesta ordem
    --cobre pe                partes do corpo que somem com a peca vestida; "nada" para nenhuma. Sem isso, o normal da parte
    --mostra-pele             nao esconde a pele de baixo (saia larga, roupa transparente)
    --balanca nao             o que balanca. Sem isso, decide sozinho: cabelo que cai e saia. Um numero de 0 a 1: essa parte da altura, de baixo para cima
    --sem-bracos              roupa sem manga: a pele dos bracos nao conta (a da axila, que segue o braco so em parte, conta)
    --so-neste-corpo          a peca so serve no corpo em que foi feita: nao e ajustada ao outro, e nele nao aparece
    --assenta                 nariz, orelha, mao, pe: puxa a beirada da peca para a pele em volta do encaixe, e o resto vai junto (modelo que abracava outro rosto)
    --troca                   pode por por cima de uma peca importada com o mesmo nome

Parte de roupa, cabelo ou acessorio: qualquer malha serve.
Nariz, orelha, mao e pe: a malha precisa ter UM buraco, virado para o corpo; a emenda e costurada sozinha. Orelha, mao e pe: so a do lado esquerdo dele (x > 0).
Sobrancelha: so a do lado esquerdo dele (x > 0), encostada na testa. Shape keys sobr_sobe, sobr_brava e sobr_triste: as que faltarem sao feitas sozinhas. Sem imagem, ela segue a cor do cabelo.
Cada material vira um campo de cor. Material com imagem leva a imagem junto. Nas pecas do corpo, material com nome "pele" acompanha a pele.
Grupo de vertices "balanca" na malha: so os pontos dele balancam (ver balanco.py)."""
import bpy, bmesh, json, math, os, re, sys
from mathutils import Vector, Matrix
from mathutils.bvhtree import BVHTree
AQUI = os.path.dirname(os.path.abspath(__file__)); PASTA = os.environ.get('PECAS') or os.path.normpath(os.path.join(AQUI, '..', 'pecas'))
if AQUI not in sys.path: sys.path.insert(0, AQUI)
import importadas, balanco
ENCAIXES, SEM_IMPORTAR, LIMITE = ('nariz', 'orelha', 'mao', 'pe'), ('olho', 'boca'), 20000
LADO_DA_IMAGEM = 512      # o boneco e pequeno na tela: com 1024, um chapeu passava de 1,7 MB por corpo
NORMAL_DA_PARTE = {'sobrancelha': 'Head', 'chapeu': 'Head', 'oculos': 'Head', 'costas': 'Spine2'}      # cabelo: Head; o resto veste o corpo
SEM_NOME = re.compile(r'(none|mat|material|default.*|lambert|initialshadinggroup|scene-root)(-?\d+)?')      # nomes que os programas dao sozinhos
class Erro(Exception): pass
def osso(n): return n.split(':')[-1].replace('_forma', '')
def partes_do_projeto():
    import partes; return partes.carregar(os.path.join(AQUI, '..', 'partes'), vazias=True)[1]
def limpo(t): return re.sub(r'-+', '-', re.sub(r'[^a-z0-9]+', '-', t.lower().translate(str.maketrans('áàâãéêíóôõúüç', 'aaaaeeiooouuc')))).strip('-')[:20]
def hexa(c): return '#' + ''.join('%02X' % round(255 * min(max(12.92 * x if x <= .0031308 else 1.055 * x ** (1 / 2.4) - .055, 0), 1)) for x in c[:3])

def abrir(arq):
    """Traz um arquivo para a cena. Devolve os objetos novos."""
    antes = set(bpy.data.objects); e = os.path.splitext(arq)[1].lower()
    if not os.path.isfile(arq): raise Erro(f'nao achei o arquivo {arq}')
    try: traz(arq, e)
    except (RuntimeError, OSError) as x: raise Erro(f'o arquivo nao abriu: {str(x).strip().splitlines()[0].removeprefix("Error: ")}')
    novos = [o for o in bpy.data.objects if o not in antes]
    if not any(o.type == 'MESH' for o in novos): raise Erro('o arquivo nao tem malha')
    return novos
def traz(arq, e):
    if e in ('.glb', '.gltf'): bpy.ops.import_scene.gltf(filepath=arq)
    elif e == '.fbx': bpy.ops.import_scene.fbx(filepath=arq)
    elif e == '.obj': bpy.ops.wm.obj_import(filepath=arq)
    elif e == '.blend':
        with bpy.data.libraries.load(arq) as (de, para): para.objects = list(de.objects)
        for o in para.objects:
            if o and o.name not in bpy.context.scene.collection.all_objects: bpy.context.scene.collection.objects.link(o)
    else: raise Erro(f'nao sei abrir {e}: use .glb, .gltf, .fbx, .obj ou .blend')
def pele():
    """O corpo inteiro parado, com as pecas padrao: pontos, faces e pesos."""
    pts, faces, pesos = [], [], []
    for o in bpy.data.objects:
        if o.name != 'Corpo' and not ('slot' in o and 'roupa' not in o and o.get('ativa')): continue
        n, g = len(pts), {x.index: x.name for x in o.vertex_groups if x.name.startswith('mixamorig:')}
        pts += [v.co.copy() for v in o.data.vertices]; faces += [[n + i for i in p.vertices] for p in o.data.polygons]
        for v in o.data.vertices:
            w = {}
            for x in v.groups:
                if x.group in g and x.weight > 0: k = osso(g[x.group]); w[k] = w.get(k, 0) + x.weight
            pesos.append(w)
    return pts, faces, pesos
def imagem_de(m):
    """Imagem ligada na cor do material (se houver) e se a transparencia dela vale."""
    b = next((n for n in (m.node_tree.nodes if m and m.node_tree else []) if n.type == 'BSDF_PRINCIPLED'), None)
    if not b: return None, False
    fila, vistos = [l.from_node for l in b.inputs['Base Color'].links], set()
    while fila:
        n = fila.pop()
        if n in vistos: continue
        vistos.add(n)
        if n.type == 'TEX_IMAGE' and n.image: return n.image, bool(b.inputs['Alpha'].links)
        fila += [l.from_node for s in n.inputs for l in s.links]
    return None, False
def textura(im, nome, alfa):
    """Copia quadrada, de lado 2, 4, 8... ate LADO_DA_IMAGEM, guardada dentro do arquivo da peca."""
    import numpy as np
    if not im.has_data and not im.size[0]: raise Erro(f'a imagem {im.name} nao abriu')
    c = im.copy(); L = min(LADO_DA_IMAGEM, 2 ** math.ceil(math.log2(max(c.size[0], c.size[1], 4)))); c.scale(L, L)
    a = np.empty(L * L * 4, 'f4'); c.pixels.foreach_get(a); a = a.reshape(-1, 4)
    if not alfa: a[:, 3] = 1
    if nome in bpy.data.images: bpy.data.images[nome].name = 'velha-' + nome      # a peca antiga, que esta sendo trocada
    n = bpy.data.images.new(nome, L, L, alpha=True); n.pixels.foreach_set(a.ravel()); n.update(); n.pack(); bpy.data.images.remove(c); return n
def tipo_do_corpo(modelo):      # 'feminino' -> 'female_body'
    d = os.path.join(AQUI, '..', 'tipos_de_corpo')
    for f in sorted(os.listdir(d)):
        if f.endswith('.json'):
            with open(os.path.join(d, f), encoding='utf-8') as a: j = json.load(a)
            if j.get('modelo') == modelo: return j['id']
    raise Erro(f"nao achei o tipo do corpo '{modelo}'")
def cor_de(m):
    if not m: return (.5, .5, .5)
    b = next((n for n in (m.node_tree.nodes if m.node_tree else []) if n.type == 'BSDF_PRINCIPLED'), None)
    return tuple(b.inputs['Base Color'].default_value)[:3] if b else tuple(m.diffuse_color)[:3]

def guardar(objs, parte, nome, titulo='', prende=None, cobre=None, esconde=True, troca=False, antes=Matrix(), balanca=None, assenta=False, sem_bracos=False, so_neste=False):
    """objs: malhas da cena, ja no lugar. balanca: None (decide sozinho), False ou um numero de 0 a 1. Devolve a lista de avisos."""
    avisos, P = [], partes_do_projeto(); malhas = [o for o in objs if o.type == 'MESH']
    if parte not in P: raise Erro(f"a parte '{parte}' nao existe. As que existem: {', '.join(P)}")
    if parte in SEM_IMPORTAR: raise Erro(f"'{parte}' ainda nao da para importar: precisa das formas de piscar e falar")
    if not re.fullmatch(r'[a-z][a-z0-9]*(_[a-z0-9]+)*', nome) or len(nome) > 24 or nome == 'nenhuma': raise Erro('nome da peca: letras minusculas sem acento, numeros e _ (ate 24), comecando por letra')
    dest = os.path.join(PASTA, parte); arq = os.path.join(dest, nome)
    if nome in P[parte]['variantes'] and 'importada' not in P[parte]['variantes'][nome]: raise Erro(f"'{nome}' ja e uma peca de fabrica de {parte}")
    if os.path.exists(arq + '.json') and not troca: raise Erro(f"ja existe uma peca importada '{nome}' em {parte} (para por por cima, marque trocar)")
    if not malhas: raise Erro('nenhuma malha escolhida')
    encaixe, sobr = parte in ENCAIXES, parte == 'sobrancelha'; sc = bpy.context.scene; esq = bpy.data.objects.get('Esqueleto')
    if not esq or 'corpo' not in sc: raise Erro('abra a cena de um corpo (blender/partes_teste.blend)')
    ossos = {osso(b.name): [round(x, 4) for x in esq.matrix_world @ b.head_local] for b in esq.data.bones if b.name.startswith('mixamorig:') and not b.name.endswith('_forma')}
    prende = prende or ('corpo' if encaixe else 'Head' if parte.startswith('cabelo-') else NORMAL_DA_PARTE.get(parte, 'corpo'))
    if sobr and prende != 'Head': raise Erro('a sobrancelha so prende na cabeca (Head)')
    if prende != 'corpo' and prende not in ossos: raise Erro(f"o osso '{prende}' nao existe")
    # 1. uma malha so, parada, no lugar em que aparece
    bm = bmesh.new(); uvl = bm.loops.layers.uv.new('UVMap'); sl = bm.verts.layers.float.new('balanca'); marcado = False; mats = []; receitas = chaves_da_sobrancelha() if sobr else {}; cl = {k: bm.verts.layers.float_vector.new('chave_' + k) for k in receitas}; achou = set(); dg = bpy.context.evaluated_depsgraph_get(); sem_uv = False
    for o in malhas:
        tira = [x for x in o.modifiers if x.type == 'ARMATURE' and x.show_viewport]
        for x in tira: x.show_viewport = False
        volta = para_o_zero(o) if sobr else None
        dg.update(); me = bpy.data.meshes.new_from_object(o.evaluated_get(dg)); M = antes @ o.matrix_world; vira = M.determinant() < 0
        vs = [bm.verts.new(M @ v.co) for v in me.vertices]
        if sobr:
            try: achou |= le_chaves(o, me, M, vs, cl, dg)
            finally: volta()
        for x in tira: x.show_viewport = True
        gr = o.vertex_groups.get(balanco.GRUPO)
        if gr:
            marcado = True
            for v, x in zip(me.vertices, vs): x[sl] = max((y.weight for y in v.groups if y.group == gr.index), default=0)
        at = None if gr else next((x for x in me.attributes if x.name.lower() == '_balanca' and x.domain == 'POINT' and x.data_type == 'FLOAT'), None)      # o grupo, guardado num .glb (ver frand.py)
        if at:
            marcado = True
            for y, x in zip(at.data, vs): x[sl] = y.value
        uv = me.uv_layers.active; sem_uv |= uv is None
        for p in me.polygons:
            m = me.materials[p.material_index] if p.material_index < len(me.materials) else None
            if m not in mats: mats.append(m)
            ids = list(p.vertices); ls = list(p.loop_indices)
            if vira: ids.reverse(); ls.reverse()
            if len(set(ids)) < 3: continue
            try: f = bm.faces.new([vs[i] for i in ids])
            except ValueError: continue      # face repetida
            f.material_index = mats.index(m)
            for l, li in zip(f.loops, ls): l[uvl].uv = uv.data[li].uv if uv else (0, 0)
        bpy.data.meshes.remove(me)
    if sobr:      # so a do lado esquerdo dele: a outra sai espelhada
        if any(min(v.co.x for v in f.verts) < -1e-4 and max(v.co.x for v in f.verts) > 1e-4 for f in bm.faces): raise Erro('a sobrancelha passa pelo meio do rosto: modele so a do lado esquerdo dele (x > 0); a do outro lado sai espelhada')
        outra = [f for f in bm.faces if sum(v.co.x for v in f.verts) < 0]
        if len(outra) == len(bm.faces): raise Erro('modele a sobrancelha do lado esquerdo dele (x > 0); a do outro lado sai espelhada')
        if outra: avisos.append('o modelo tem as duas sobrancelhas: usei a do lado esquerdo dele, e a outra saiu espelhada'); bmesh.ops.delete(bm, geom=outra, context='FACES')
        falta = [k for k in receitas if k not in achou]
        if falta: avisos.append(f"o modelo nao traz {', '.join(falta)}: fiz sozinho")
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)      # o .glb separa os pontos nas emendas de cor
    bmesh.ops.dissolve_degenerate(bm, edges=bm.edges, dist=1e-6); bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
    if not bm.faces: raise Erro('a malha nao tem nenhuma face')
    bm.verts.index_update(); bm.verts.ensure_lookup_table(); tam = [max(v.co[i] for v in bm.verts) - min(v.co[i] for v in bm.verts) for i in range(3)]
    if max(tam) > 2.5 or max(tam) < .01: raise Erro(f'tamanho estranho: {max(tam):.3f} (o corpo inteiro mede 1). Arrume a escala')
    if len(bm.faces) > LIMITE: raise Erro(f'{len(bm.faces)} faces e demais (limite {LIMITE}). Diminua a malha')
    if len(bm.faces) > LIMITE // 4: avisos.append(f'{len(bm.faces)} faces: pesado para um boneco que tem umas 5 mil')
    # 2. um buraco so, nas pecas do corpo
    anel = None
    if encaixe:
        s = parte if parte == 'nariz' else parte + '_E'; cx = sum(v.co.x for v in bm.verts) / len(bm.verts)
        if s != parte and cx < 0: raise Erro('modele a peca do lado esquerdo dele (x > 0); a do outro lado sai espelhada')
        c = bpy.data.objects['Corpo']; g = c.vertex_groups['borda_' + s].index; b = [v for v in c.data.vertices if any(x.group == g and x.weight > 0 for x in v.groups)]
        cen = sum((v.co for v in b), Vector()) / len(b); raio = sum((v.co - cen).length for v in b) / len(b); g_ = {v.index for v in b}; no_corpo = next(a for a in importadas.aneis([list(p.vertices) for p in c.data.polygons]) if len(set(a) & g_) > len(a) / 2)
        anel = dict(centro=[round(x, 5) for x in cen], raio=round(raio, 5), pontos=[[round(x, 5) for x in c.data.vertices[i].co] for i in reversed(no_corpo)])
        n_ = importadas.aneis([[v.index for v in f.verts] for f in bm.faces]); bm.verts.ensure_lookup_table(); co = [v.co for v in bm.verts]
        if not n_: raise Erro('a peca e fechada: ela precisa ter um buraco, virado para o corpo')
        k = importadas.o_anel(n_, co, cen, raio)
        if k is None: raise Erro('nenhum buraco da peca esta perto do encaixe, com tamanho parecido. Ponha a peca no lugar, com o buraco virado para o corpo')
        if assenta: avisos.append(f'a beirada foi assentada na pele: o ponto que mais andou, {assentar(bm, n_[k], anel):.3f}')
        if len(n_) > 1: avisos.append(f'a peca tem {len(n_)} buracos: usei o que combina com o corpo, os outros ficam abertos')
    # 3. o que cada ponto tem da pele: pesos e distancia
    pts, faces, pesos = pele()
    if sem_bracos: faces = [f for f in faces if all(sum(x for k, x in pesos[i].items() if importadas.BRACO.search(k)) < .5 for i in f)]      # roupa sem manga: como se o corpo nao tivesse bracos (perto da axila o pano ainda segue o braco um pouco, como a pele)
    bvh = BVHTree.FromPolygons(pts, faces); W, folga, na_cabeca = [], [], []
    for v in bm.verts:
        h, n, fi, d = bvh.find_nearest(v.co); folga.append(d if (v.co - h).dot(n) >= 0 else -d); w = {}; na_cabeca.append(sum(pesos[i].get('Head', 0) for i in faces[fi]) > .5 * len(faces[fi]))
        if prende != 'corpo': W.append({prende: 1.0}); continue
        ks = [1 / ((pts[i] - h).length + 1e-5) for i in faces[fi]]
        for i, k in zip(faces[fi], ks):
            for b, x in pesos[i].items(): w[b] = w.get(b, 0) + x * k
        w4 = sorted(w.items(), key=lambda x: -x[1])[:4]; t = sum(x for _, x in w4); W.append({b: x / t for b, x in w4})
    dentro = sum(x < -.002 for x in folga) / len(folga)
    olho, frente, desce = None, [], {k: [] for k in achou}
    if sobr:      # o lugar dela e contado a partir do olho, e a grossura a partir da testa
        c = bpy.data.objects['Corpo']; g = c.vertex_groups['borda_olho_E'].index; olho = importadas.meio([v.co for v in c.data.vertices if any(x.group == g and x.weight > 0 for x in v.groups)])
        bc = BVHTree.FromPolygons([v.co for v in c.data.vertices], [list(p.vertices) for p in c.data.polygons])
        def testa(p): h = bc.ray_cast(Vector((p.x, -1, p.z)), Vector((0, 1, 0)))[0]; return h.y if h else None
        for v, fo in zip(bm.verts, folga):
            h, y = testa(v.co), v.co.y + fo; frente.append(h if h is not None and abs(h - y) < .03 else y)
            for k in achou:      # quanto o rosto vai para tras no caminho: cada corpo tem o seu
                w = testa(v.co + v[cl[k]]); desce[k].append(w - h if h is not None and w is not None and abs(w - h) < .05 else 0)
        m = importadas.meio([v.co for v in bm.verts]) - olho; larga = max(v.co.x for v in bm.verts) - min(v.co.x for v in bm.verts)
        if larga < .002: raise Erro('a sobrancelha e estreita demais')
        if abs(m.x) > .03 or not .02 < m.z < .1: avisos.append('a peca esta longe do lugar da sobrancelha (logo acima do olho): arrume o tamanho e o lugar')
        if larga > .12: avisos.append(f'a sobrancelha esta grande: {larga:.3f} de largura (a nossa tem 0.056)')
        if min(folga) > .004: avisos.append('a sobrancelha nao encosta no rosto')
        elif max(folga) > .02: avisos.append(f'a sobrancelha esta saltada: {max(folga):.3f} para fora do rosto (a nossa tem 0.004)')
        if sum(x < 0 for x in folga) / len(folga) > .6: avisos.append('a maior parte da sobrancelha esta dentro do rosto: ela vai sumir')
    if prende == 'corpo' and not encaixe and dentro > .1: avisos.append(f'{dentro:.0%} dos pontos estao dentro da pele: ela vai aparecer por cima da roupa')
    # o que fica solto, para balancar
    solto, malha_ = [False] * len(W), ([v.co.copy() for v in bm.verts], [[v.index for v in f.verts] for f in bm.faces])
    if (encaixe or sobr) and (marcado or balanca): avisos.append('sobrancelha nao balanca' if sobr else 'nariz, orelha, mao e pe nao balancam')
    elif not encaixe and not sobr: solto = balanco.quem_solta(*malha_, folga, na_cabeca, 'cabelo' if parte.startswith('cabelo-') else 'roupa' if prende == 'corpo' else 'outro', balanca, [v[sl] > .05 for v in bm.verts] if marcado else None, ossos)
    if not any(solto) and not encaixe and not sobr and (marcado or balanca): avisos.append('nada ficou solto: a parte escolhida e muito pequena, ou nao sobrou nada preso')
    if any(solto) and prende == 'corpo': W = balanco.pesos_da_roupa(*malha_, W, solto, ossos)
    fura = []
    if prende == 'corpo' and not encaixe:
        nor = [Vector() for _ in pts]
        for f in faces:
            x = sum(((pts[b] - pts[f[0]]).cross(pts[c] - pts[f[0]]) for b, c in zip(f[1:], f[2:])), Vector())
            for i in f: nor[i] += x
        fura = importadas.ja_fura([(p, n.normalized()) for p, n in zip(pts, nor)], [max(w, key=w.get) if w else '' for w in pesos], *malha_)
    # 4. materiais: o de maior area e o principal
    area = {i: 0 for i in range(len(mats))}
    for f in bm.faces: area[f.material_index] += f.calc_area()
    if sobr: area = {i: x for i, x in area.items() if x > 0}      # o material da que foi descartada
    ordem = sorted(area, key=lambda i: -area[i]); lista, usados, imgs = [], set(), []; proibidos = set(P[parte].get('campos', {})) | {'peca', 'cor', 'movimento'}
    for i in ordem:
        m = mats[i]; rot = re.sub(r'\.\d+$', '', m.name) if m else 'Cor'; k = limpo(rot) or 'cor'
        while k in usados or (k in proibidos and i != ordem[0]) or (encaixe and k in proibidos): k = (k[:17] + '-x') if not k.endswith('-x') else k + 'x'
        usados.add(k); im, alfa = imagem_de(m) if m else (None, False)
        if im and sem_uv: raise Erro(f'o material {rot} tem imagem, mas a malha nao tem UV')
        d = dict(id=k, nome=rot[:1].upper() + rot[1:], cor=hexa(cor_de(m)))
        if encaixe and (m is None or limpo(rot).startswith('pele') or limpo(rot).startswith('skin')): d['pele'] = True
        elif encaixe and not im and SEM_NOME.fullmatch(limpo(rot)): d['pele'] = True; avisos.append(f'o material "{rot}" nao diz o que e: ele segue a cor da pele')
        elif im: d['textura'] = f'tx-{limpo(nome)}-{k}'; imgs.append(textura(im, d['textura'], alfa))
        lista.append(d)
    for f in bm.faces: f.material_index = ordem.index(f.material_index)
    # 5. grava
    me = bpy.data.meshes.new('peca_importada'); bm.to_mesh(me); bm.free()
    for _ in lista: me.materials.append(None)
    me.attributes.new('folga', 'FLOAT', 'POINT').data.foreach_set('value', folga); me.attributes.new('solto', 'FLOAT', 'POINT').data.foreach_set('value', [float(x) for x in solto])
    if sobr: me.attributes.new('frente', 'FLOAT', 'POINT').data.foreach_set('value', frente)
    for k in desce: me.attributes.new('desce_' + k, 'FLOAT', 'POINT').data.foreach_set('value', desce[k])
    for k in receitas:
        if k not in achou and 'chave_' + k in me.attributes: me.attributes.remove(me.attributes['chave_' + k])
    if 'balanca' in me.attributes and sobr: me.attributes.remove(me.attributes['balanca'])
    ob = bpy.data.objects.new('peca', me)
    if ob.name != 'peca': bpy.data.objects.remove(ob); raise Erro('ja existe um objeto chamado "peca" na cena: mude o nome dele')
    for b in sorted({b for w in W for b in w}): ob.vertex_groups.new(name=b)
    for i, w in enumerate(W):
        for b, x in w.items(): ob.vertex_groups[b].add([i], x, 'REPLACE')
    cab = pontos_da_cabeca(); comum = None
    for v in P[parte]['variantes'].values():
        if 'importada' not in v: comum = set(v.get('cobre', [])) if comum is None else comum & set(v.get('cobre', []))
    if sobr and cobre: raise Erro('sobrancelha nao esconde partes do corpo')
    if cobre is None: cobre = sorted(comum or [])
    cfg = dict(nome=titulo or nome.replace('_', ' ').capitalize(), corpo=sc['corpo'], prende=prende, cobre=cobre, esconde=bool(esconde and prende == 'corpo' and not encaixe), materiais=lista, ossos=ossos,
        cabeca=[[round(f_(v[i] for v in cab), 4) for i in range(3)] for f_ in (min, max)], **({'anel': anel} if anel else {}), **({'sem_bracos': True} if sem_bracos else {}), **({'serve_em': [tipo_do_corpo(sc['corpo'])]} if so_neste else {}), **({'fura': fura} if fura else {}), **({'balanca': {}} if any(solto) else {}), **({'olho': [round(x, 5) for x in olho]} if sobr else {}))
    os.makedirs(dest, exist_ok=True); tmp = os.path.join(dest, f'.{nome}.tmp.blend')
    for i in imgs: i.use_fake_user = True
    bpy.data.libraries.write(tmp, {ob, *imgs}, fake_user=True, compress=True); os.replace(tmp, arq + '.blend')
    with open(arq + '.json', 'w', encoding='utf-8') as f: f.write('{\n' + ',\n'.join(f' {json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}' for k, v in cfg.items()) + '\n}'); f.write('\n')
    bpy.data.objects.remove(ob); bpy.data.meshes.remove(me)
    for i in imgs: bpy.data.images.remove(i)
    print('GUARDOU', parte, nome, 'pontos', len(folga), 'prende', prende, 'soltos', sum(solto), *(['chaves', sorted(achou)] if sobr else []), 'fura', fura, 'cobre', cobre, 'materiais', [(m['id'], m.get('textura') or m['cor']) for m in lista]); return avisos
def chaves_da_sobrancelha():
    with open(os.path.join(AQUI, '..', 'expressoes.json'), encoding='utf-8') as f: return json.load(f)['sobrancelha']['chaves']
def para_o_zero(o):
    """Desliga as shape keys. Devolve como por tudo de volta."""
    ks = o.data.shape_keys
    if not ks: return lambda: None
    era = [(k, k.value, k.mute) for k in ks.key_blocks]; so = o.show_only_shape_key; ad = ks.animation_data; dr = [(d, d.mute) for d in ad.drivers] if ad else []; ac = ad.action if ad else None
    if ad: ad.action = None
    for d, _ in dr: d.mute = True
    o.show_only_shape_key = False
    for k in ks.key_blocks[1:]: k.value = 0; k.mute = False
    def volta():
        for k, v, m in era: k.value = v; k.mute = m
        o.show_only_shape_key = so
        for d, m in dr: d.mute = m
        if ac: ad.action = ac
    return volta
def le_chaves(o, base, M, vs, cl, dg):
    """Guarda, em cada ponto, quanto cada shape key mexe. O nome pode vir com ou sem o lado: sobr_sobe ou sobr_sobe_E. Devolve as que achou."""
    achou, ks = set(), o.data.shape_keys
    for k in ks.key_blocks[1:] if ks else []:
        nome = re.sub(r'_E$', '', k.name)
        if nome not in cl or nome in achou: continue
        antes, k.slider_max = k.slider_max, max(k.slider_max, 1); k.value = 1; dg.update(); me = bpy.data.meshes.new_from_object(o.evaluated_get(dg)); k.value = 0; k.slider_max = antes
        if len(me.vertices) != len(base.vertices): raise Erro(f'a chave {k.name} muda o numero de pontos: aplique os modificadores antes')
        if all((b.co - a.co).length < 1e-6 for a, b in zip(base.vertices, me.vertices)): bpy.data.meshes.remove(me); continue      # vazia: e como se nao tivesse
        for a, b, v in zip(base.vertices, me.vertices, vs): v[cl[nome]] = M.to_3x3() @ (b.co - a.co)
        bpy.data.meshes.remove(me); achou.add(nome)
    return achou
def assentar(bm, borda, anel):
    """Puxa a beirada da peca para a superficie da pele em volta do encaixe. O resto vai junto, entao a peca continua com a mesma altura em cima da pele. Devolve quanto andou o ponto que mais andou."""
    import numpy as np
    A = [Vector(p) for p in anel['pontos']]; c = Vector(anel['centro']); n = sum(((a - c).cross(b - c) for a, b in zip(A, A[1:] + A[:1])), Vector()).normalized(); u = n.orthogonal().normalized(); v = n.cross(u)
    def lugar(p): d = (p - c) / anel['raio']; return d.dot(u), d.dot(v), d.dot(n)
    def curva(ps):      # superficie lisa que passa pelos pontos
        q = np.array(ps); m = lambda x, y: np.stack([np.ones_like(x), x, y, x * x, x * y, y * y], -1); k = np.linalg.lstsq(m(q[:, 0], q[:, 1]), q[:, 2], rcond=None)[0]
        return lambda x, y: float(m(np.float64(x), np.float64(y)) @ k)
    pele_, dela = curva([lugar(p) for p in A]), curva([lugar(bm.verts[i].co) for i in borda]); L = [lugar(x.co) for x in bm.verts]
    sobra = [(L[i][0], L[i][1], pele_(*L[i][:2]) - L[i][2] - (pele_(*L[i][:2]) - dela(*L[i][:2]))) for i in borda]; maior = 0      # o que a curva lisa nao pega
    na_borda = set(borda)
    for x, (a, b, h) in zip(bm.verts, L):
        m = pele_(a, b) - dela(a, b); pesos = sorted(((a - s[0]) ** 2 + (b - s[1]) ** 2, s[2]) for s in sobra)[:4]; d = pesos[0][0] ** .5
        if x.index in na_borda: m = pele_(a, b) - h
        else: w = [1 / (y[0] + 1e-9) for y in pesos]; m += sum(k * y[1] for k, y in zip(w, pesos)) / sum(w) * max(0, 1 - d / .5) ** 2
        x.co += n * (m * anel['raio']); maior = max(maior, abs(m) * anel['raio'])
    return maior
def pontos_da_cabeca():
    c = bpy.data.objects['Corpo'].data; k = next(i for i, m in enumerate(c.materials) if m.name == 'parte_cabeca'); return [c.vertices[i].co for i in {i for p in c.polygons if p.material_index == k for i in p.vertices}]
def linha_de_comando(a):
    if len(a) < 3: raise Erro('faltou: arquivo parte nome')
    arq, parte, nome, *resto = a; op, k = {}, 0
    while k < len(resto):
        n = resto[k]
        if n in ('--mostra-pele', '--troca', '--assenta', '--sem-bracos', '--so-neste-corpo'): op[n] = True; k += 1
        elif n in ('--titulo', '--prende', '--escala', '--cobre', '--balanca'): op[n] = resto[k + 1]; k += 2
        elif n in ('--gira', '--move'): op[n] = [float(x) for x in resto[k + 1:k + 4]]; k += 4
        else: raise Erro(f'nao conheco {n}')
    M = Matrix.Translation(op.get('--move', (0, 0, 0)))
    for e, g in zip('ZYX', reversed(op.get('--gira', (0, 0, 0)))): M = M @ Matrix.Rotation(math.radians(g), 4, e)
    M = M @ Matrix.Scale(float(op.get('--escala', 1)), 4)
    cobre = None if '--cobre' not in op else [] if op['--cobre'] == 'nada' else op['--cobre'].split(',')
    balanca = op.get('--balanca')
    if balanca is not None:
        if balanca != 'nao' and not (re.fullmatch(r'[01]?\.?\d+', balanca) and 0 < float(balanca) <= 1): raise Erro('--balanca: nao, ou um numero de 0 a 1')
        balanca = balanca != 'nao' and float(balanca)
    return guardar(abrir(arq), parte, nome, op.get('--titulo', ''), op.get('--prende'), cobre, '--mostra-pele' not in op, '--troca' in op, M, balanca, '--assenta' in op, '--sem-bracos' in op, '--so-neste-corpo' in op)
if __name__ == '__main__' and '--' in sys.argv:
    try:
        for x in linha_de_comando(sys.argv[sys.argv.index('--') + 1:]): print('AVISO', x)
    except (Erro, IndexError, ValueError) as e: print('NAO IMPORTOU:', e); sys.exit(1)
