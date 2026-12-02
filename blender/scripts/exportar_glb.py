"""Exporta para o Bevy. Nao salva nem altera o .blend.
Blender -b <cena do corpo>.blend --python exportar_glb.py -- <pasta de saida> [--colado]
  <corpo>.glb   corpo + TODAS as pecas separadas, um esqueleto, shape keys e a animacao do corpo
  <corpo>.json  controles de corpo (medidas.py), roupas e ossos de mola (molas.py), para o motor ler
  colado.glb    so com --colado: uma combinacao colada numa malha so (para comparar a emenda)
"""
import bpy, json, os, struct, sys
AQUI = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, AQUI); import painel_pecas as pp, medidas, molas
SAIDA = sys.argv[sys.argv.index('--') + 1]; os.makedirs(SAIDA, exist_ok=True)
sc = bpy.context.scene; pp.animar('corpo'); pp.separar(False); pp.medir(); sc.frame_set(1)
COMBO = dict(nariz='anime', olho='anime', boca='neutra', orelha='padrao', mao='padrao', pe='padrao')
pp.despir()
for b, v in COMBO.items(): pp.trocar(b, v)
esq, corpo, colado = (bpy.data.objects[n] for n in ('Esqueleto', 'Corpo', 'Personagem'))
def solta(o):
    # no jogo quem manda nas shape keys e o codigo: exporta sem driver e com valor 0
    sk = o.data.shape_keys
    if sk:
        if sk.animation_data: sk.animation_data_clear()
        for kb in sk.key_blocks[1:]: kb.value = 0
def so_giros(arq):
    # a animacao so gira ossos (o quadril tambem anda); escala e distancia ficam livres para os controles de corpo
    d = open(arq, 'rb').read(); n = struct.unpack('<I', d[12:16])[0]; j = json.loads(d[20:20 + n]); resto = d[20 + n:]
    for a in j.get('animations', []):
        a['channels'] = [c for c in a['channels'] if not j['nodes'][c['target']['node']]['name'].startswith('mola_') and c['target']['path'] == 'rotation' or (c['target']['path'] == 'translation' and j['nodes'][c['target']['node']]['name'] == medidas.QUADRIL)]
    t = json.dumps(j, separators=(',', ':')).encode(); t += b' ' * (-len(t) % 4)
    open(arq, 'wb').write(struct.pack('<4sII', b'glTF', 2, 20 + len(t) + len(resto)) + struct.pack('<I4s', len(t), b'JSON') + t + resto)
def exporta(nome, objs):
    for o in bpy.data.objects: o.select_set(False)
    for o in [esq] + objs:
        o.hide_viewport = o.hide_render = False; o.hide_set(False); o.location = (0, 0, 0)
        o.select_set(True)
        if o is not esq: solta(o)
    bpy.context.view_layer.update(); bpy.context.view_layer.objects.active = esq
    bpy.ops.export_scene.gltf(filepath=os.path.join(SAIDA, nome), use_selection=True, export_yup=True, export_extras=True,
        export_skins=True, export_morph=True, export_morph_normal=True, export_animations=True, export_animation_mode='ACTIVE_ACTIONS', export_apply=False)
    so_giros(os.path.join(SAIDA, nome))
    print('EXPORTOU', nome, len(objs), 'objetos', os.path.getsize(os.path.join(SAIDA, nome)) // 1024, 'KB')
nome = pp.corpo_atual()
if '--colado' in sys.argv: exporta('colado.glb', [colado])
exporta(nome + '.glb', [corpo] + pp.pecas() + pp.roupas())

rp = {b: dict(padrao=pp.roupas(b)[0]['padrao'], cor=pp.hexa(bpy.data.materials['tecido_' + b]['cor_padrao']), variantes={o['variante']: dict(cobre=[c for c in o['cobre'].split(',') if c]) for o in pp.roupas(b)}) for b in pp.ROUPAS if pp.roupas(b)}
json.dump(dict(medidas.tabela(esq), roupas=rp, mascara=[n for n in sc['mascara'].split(',') if n], **molas.tabela(esq)), open(os.path.join(SAIDA, nome + '.json'), 'w'), indent=1)
