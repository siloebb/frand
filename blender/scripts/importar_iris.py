"""Transforma um modelo 3D de iris numa imagem, que qualquer olho pode usar (campo "Imagem pronta" da iris).
Blender -b --factory-startup -P blender/scripts/importar_iris.py -- modelo.glb nome [--sem Material.002] [--gira 0 0 0]
  --sem    materiais que ficam de fora (os brilhos, por exemplo: o olho ja tem os dele). Mais de um: separe com virgula
  --gira   em graus, se o modelo nao olhar para a frente (-y)
Grava blender/desenhos/iris_pronta/<nome>.png. Depois, rode blender/atualizar.sh.
O modelo e fotografado de frente, sem luz nem sombra. A caixa em volta dele vira a imagem inteira: a iris do olho (um oval) usa o que couber no oval."""
import bpy, math, os, re, sys
from mathutils import Vector, Matrix
AQUI = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, AQUI); import importar_peca
LADO = 256
def linha_de_comando(a):
    arq, nome, *resto = a; sem, gira = [], (0, 0, 0)
    while resto:
        if resto[0] == '--sem': sem = resto[1].split(','); resto = resto[2:]
        elif resto[0] == '--gira': gira = [float(x) for x in resto[1:4]]; resto = resto[4:]
        else: raise importar_peca.Erro(f'nao conheco {resto[0]}')
    if not re.fullmatch(r'[a-z][a-z0-9]*(_[a-z0-9]+)*', nome) or len(nome) > 24 or nome == 'nenhum': raise importar_peca.Erro('nome: letras minusculas sem acento, numeros e _ (ate 24), comecando por letra')
    bpy.ops.wm.read_factory_settings(use_empty=True); objs = [o for o in importar_peca.abrir(os.path.abspath(arq)) if o.type == 'MESH']
    usados = {m.name for o in objs for m in o.data.materials if m}
    if set(sem) - usados: raise importar_peca.Erro(f"nao achei o material {', '.join(sorted(set(sem) - usados))}. Os que existem: {', '.join(sorted(usados))}")
    fica = [o for o in objs if not (o.data.materials and all(m and m.name in sem for m in o.data.materials))]
    if not fica: raise importar_peca.Erro('nao sobrou nenhuma malha')
    for o in objs: o.hide_render = o not in fica
    R = Matrix.Identity(4)
    for e, g in zip('ZYX', reversed(gira)): R = R @ Matrix.Rotation(math.radians(g), 4, e)
    for o in objs:
        if not o.parent or o.parent not in objs: o.matrix_world = R @ o.matrix_world
    bpy.context.view_layer.update(); ps = [o.matrix_world @ v.co for o in fica for v in o.data.vertices]; a0, z0 = (Vector([f(p[i] for p in ps) for i in range(3)]) for f in (min, max)); c, t = (a0 + z0) / 2, z0 - a0
    if min(t.x, t.z) < 1e-6: raise importar_peca.Erro('de frente o modelo nao tem tamanho: use --gira')
    for m in bpy.data.materials: m.diffuse_color = (*importar_peca.cor_de(m), 1)
    sc = bpy.context.scene; sc.render.engine = 'BLENDER_WORKBENCH'; sh = sc.display.shading; sh.light = 'FLAT'; sh.color_type = 'TEXTURE'; sc.view_settings.view_transform = 'Standard'; sc.render.film_transparent = True; sc.display.render_aa = '8'
    cam = bpy.data.cameras.new('c'); co = bpy.data.objects.new('c', cam); sc.collection.objects.link(co); sc.camera = co; cam.type = 'ORTHO'; cam.clip_start, cam.clip_end = t.length * .01, t.length * 10
    co.location = (c.x, c.y - t.length * 3, c.z); co.rotation_euler = (math.pi / 2, 0, 0); m = max(t.x, t.z); cam.ortho_scale = m
    # a imagem e quadrada: o lado menor e esticado depois, com o "pixel" da foto
    sc.render.resolution_x, sc.render.resolution_y = max(1, round(LADO * 2 * t.x / m)), max(1, round(LADO * 2 * t.z / m)); sc.render.resolution_percentage = 100; sc.render.image_settings.file_format = 'PNG'; sc.render.image_settings.color_mode = 'RGBA'
    for k in ('date', 'time', 'render_time', 'frame', 'camera', 'scene', 'filename'): setattr(sc.render, 'use_stamp_' + k, False)
    dest = os.path.normpath(os.path.join(AQUI, '..', 'desenhos', 'iris_pronta')); os.makedirs(dest, exist_ok=True); tmp = os.path.join(dest, f'.{nome}.tmp.png'); sc.render.filepath = tmp; bpy.ops.render.render(write_still=True)
    im = bpy.data.images.load(tmp); im.scale(LADO, LADO); im.filepath_raw = os.path.join(dest, nome + '.png'); im.file_format = 'PNG'; im.save(); os.remove(tmp)
    print('IRIS', nome, 'malhas', [o.name for o in fica], 'fora', [o.name for o in objs if o not in fica])
if __name__ == '__main__' and '--' in sys.argv:
    try: linha_de_comando(sys.argv[sys.argv.index('--') + 1:])
    except (importar_peca.Erro, IndexError, ValueError) as e: print('NAO IMPORTOU:', e); sys.exit(1)
