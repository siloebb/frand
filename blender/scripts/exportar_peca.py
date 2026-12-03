"""Exporta pecas, cada uma na sua pasta, para o corpo da cena aberta. Nao salva nem altera o .blend.
Blender -b <cena do corpo>.blend -P exportar_peca.py -- <pasta assets do Bevy> chapeu/palha [outra/peca...]   (ou --todas: as que ja tem pasta)
  pecas/<slot>/<peca>/peca.json      nome, cores e em que corpos serve (igual para todos os corpos)
  pecas/<slot>/<peca>/<corpo>.glb    a malha ajustada a esse corpo, so com os ossos que ela usa
  pecas/<slot>/<peca>/<corpo>.json   se precisar: como ela balanca e que pele esconde, nesse corpo
  corpos/*.json                      copia de blender/tipos_de_corpo
"""
import bpy, json, os, shutil, sys
AQUI = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, AQUI); import painel_pecas as pp, enxuga_glb
SAIDA, *QUAIS = sys.argv[sys.argv.index('--') + 1:]
if QUAIS == ['--todas']:      # as que ja tem pasta. A que nao existe mais no Blender perde a pasta
    QUAIS = []; raiz = os.path.join(SAIDA, 'pecas')
    for slot in sorted(os.listdir(raiz)) if os.path.isdir(raiz) else []:
        for peca in sorted(os.listdir(os.path.join(raiz, slot))) if os.path.isdir(os.path.join(raiz, slot)) else []:
            d = os.path.join(raiz, slot, peca)
            if not os.path.exists(os.path.join(d, 'peca.json')): continue
            with open(os.path.join(d, 'peca.json'), encoding='utf-8') as f:
                if json.load(f).get('origem') == 'frand': continue      # veio de um .frand: nao mora no Blender
            if peca in pp.info().get(slot, dict(variantes={}))['variantes']: QUAIS.append(f'{slot}/{peca}')
            else: shutil.rmtree(d); print('TIROU', f'{slot}/{peca}', '(nao existe mais no Blender)')
TIPOS = os.path.join(AQUI, '..', 'tipos_de_corpo'); lidos = {}
for f in sorted(os.listdir(TIPOS)):
    if f.endswith('.json'):
        with open(os.path.join(TIPOS, f), encoding='utf-8') as a: j = json.load(a)
        assert j['id'] == f[:-5], f'{f}: o id tem de ser o nome do arquivo'; lidos[j['id']] = j
shutil.copytree(TIPOS, os.path.join(SAIDA, 'corpos'), dirs_exist_ok=True, ignore=shutil.ignore_patterns('.*'))
corpo = next(i for i, j in lidos.items() if j.get('modelo') == pp.corpo_atual())
cadeia, x = [], corpo      # female_body -> human_body -> body
while x: cadeia.append(x); x = lidos[x].get('base')
sc = bpy.context.scene; pp.animar('corpo'); pp.separar(False); pp.medir(); sc.frame_set(1); pp.expressar({}); pp.de_fabrica(); pp.despir()
esq = bpy.data.objects['Esqueleto']
def pele(faces):
    """A pele escondida: pontos, em faixas [de, ate]. Um triangulo some quando os tres pontos estao na lista, menos os de "menos" (pegam tres pontos escondidos, mas ficam)."""
    me = bpy.data.objects['Corpo'].data; some = set(faces); pts = {v for f in faces for v in me.polygons[f].vertices}; faixas = []
    for v in sorted(pts):
        if faixas and faixas[-1][1] == v: faixas[-1][1] = v + 1
        else: faixas.append([v, v + 1])
    me.calc_loop_triangles()
    return dict(pontos=[[a + 1, b] for a, b in faixas], menos=[sorted(v + 1 for v in t.vertices) for t in me.loop_triangles if t.polygon_index not in some and pts.issuperset(t.vertices)])
def solta(o):      # no jogo quem manda nas shape keys e o codigo: sem driver e com valor 0
    sk = o.data.shape_keys
    if sk:
        if sk.animation_data: sk.animation_data_clear()
        for kb in sk.key_blocks[1:]: kb.value = 0
for quem in QUAIS:
    slot, peca = quem.split('/'); p = pp.info()[slot]; v = p['variantes'][peca]
    if not set(v.get('serve_em', ['human_body'])) & set(cadeia): print('PULOU', quem, '(nao serve em', corpo + ')'); continue
    objs = [bpy.data.objects[f'{s}__{peca}'] for s in pp.slots(slot)]
    tem_chave = any(o.data.shape_keys for o in objs)      # sobrancelha: as expressoes vao junto
    for o in objs: solta(o)
    for o in bpy.data.objects: o.select_set(False)
    for o in [esq] + objs: o.hide_viewport = o.hide_render = False; o.hide_set(False); o.location = (0, 0, 0); o.select_set(True)
    bpy.context.view_layer.update(); bpy.context.view_layer.objects.active = esq
    pasta = os.path.join(SAIDA, 'pecas', slot, peca); os.makedirs(pasta, exist_ok=True); arq = os.path.join(pasta, corpo + '.glb')
    bpy.ops.export_scene.gltf(filepath=arq, use_selection=True, export_yup=True, export_extras=False, export_skins=True, export_animations=False, export_apply=False, export_morph=tem_chave, export_morph_normal=tem_chave)
    enxuga_glb.enxuga(arq, ''); enxuga_glb.so_a_peca(arq)
    with open(os.path.join(pasta, 'peca.json'), 'w', encoding='utf-8') as f:
        json.dump(dict(id=peca, slot=slot, nome=v['nome'], cobre=v['cobre'], serve_em=v.get('serve_em', ['human_body']), campos=v['campos']), f, indent=1, ensure_ascii=False); f.write('\n')
    # o que so vale neste corpo: as molas e a pele que fica escondida
    so = {}; molas = {n.partition('#')[2] or '0': m for n, m in json.loads(esq['molas']).items() if n.split('#')[0] == f'{slot}__{peca}'}
    if molas: so['molas'] = list(molas.values())
    if any(o.get('pele') for o in objs): so['pele'] = pele(sorted({f for o in objs for f in o.get('pele', [])}))
    if so or os.path.exists(os.path.join(pasta, corpo + '.json')):
        with open(os.path.join(pasta, corpo + '.json'), 'w', encoding='utf-8') as f: json.dump(so, f, ensure_ascii=False, separators=(',', ':')); f.write('\n')
    print('PECA', quem, corpo, os.path.getsize(arq), 'bytes')
