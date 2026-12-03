"""Exporta para o Bevy. Nao salva nem altera o .blend.
Blender -b <cena do corpo>.blend --python exportar_glb.py -- <pasta de saida> [--colado]
  <corpo>.glb   corpo + TODAS as pecas separadas, um esqueleto, shape keys e a animacao do corpo
  <corpo>.json  controles de corpo (medidas.py), partes e campos (partes.py) e ossos de mola (molas.py), para o motor ler
  desenhos/     copia de blender/desenhos (iris, pupila)
  colado.glb    so com --colado: uma combinacao colada numa malha so (para comparar a emenda)
"""
import bpy, json, os, shutil, sys
AQUI = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, AQUI); import painel_pecas as pp, medidas, molas, enxuga_glb
SAIDA = sys.argv[sys.argv.index('--') + 1]; os.makedirs(SAIDA, exist_ok=True)
sc = bpy.context.scene; pp.animar('corpo'); pp.separar(False); pp.medir(); sc.frame_set(1)
pp.expressar({}); pp.de_fabrica(); pp.despir()
esq, corpo, colado = (bpy.data.objects[n] for n in ('Esqueleto', 'Corpo', 'Personagem'))
def solta(o):
    # no jogo quem manda nas shape keys e o codigo: exporta sem driver e com valor 0
    sk = o.data.shape_keys
    if sk:
        if sk.animation_data: sk.animation_data_clear()
        for kb in sk.key_blocks[1:]: kb.value = 0
def exporta(nome, objs):
    for o in bpy.data.objects: o.select_set(False)
    for o in [esq] + objs:
        o.hide_viewport = o.hide_render = False; o.hide_set(False); o.location = (0, 0, 0)
        o.select_set(True)
        if o is not esq: solta(o)
    bpy.context.view_layer.update(); bpy.context.view_layer.objects.active = esq
    bpy.ops.export_scene.gltf(filepath=os.path.join(SAIDA, nome), use_selection=True, export_yup=True, export_extras=True,
        export_skins=True, export_morph=True, export_morph_normal=True, export_animations=True, export_animation_mode='ACTIVE_ACTIONS', export_apply=False)
    # a animacao so gira ossos (o quadril tambem anda); escala e distancia ficam livres para os controles de corpo
    ossos = enxuga_glb.enxuga(os.path.join(SAIDA, nome), medidas.QUADRIL); print('OSSOS POR MALHA', max(ossos.values()), 'no maximo;', sum(ossos.values()) // len(ossos), 'em media')
    print('EXPORTOU', nome, len(objs), 'objetos', os.path.getsize(os.path.join(SAIDA, nome)) // 1024, 'KB')
nome = pp.corpo_atual()
if '--colado' in sys.argv: exporta('colado.glb', [colado])
exporta(nome + '.glb', [corpo] + pp.pecas() + pp.roupas())

dst = os.path.join(SAIDA, 'desenhos')
if os.path.exists(dst): shutil.rmtree(dst)
shutil.copytree(os.path.join(AQUI, '..', 'desenhos'), dst, ignore=shutil.ignore_patterns('.*'))
with open(os.path.join(SAIDA, nome + '.json'), 'w', encoding='utf-8') as f:
    json.dump(dict(medidas.tabela(esq), partes=[dict(p, base=b, variantes=[dict(v, id=n) for n, v in p['variantes'].items()]) for b, p in pp.info().items()], paletas=json.loads(sc['paletas']), penteados=pp.penteados(), expressoes=pp.expressoes(), mascara=[n for n in sc['mascara'].split(',') if n], **molas.tabela(esq)), f, indent=1, ensure_ascii=False)
