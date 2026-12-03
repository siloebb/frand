"""Blender -b partes_teste.blend -P fotos.py  -> gera blender/fotos/*.png (nao salva o .blend)"""
import bpy, os, sys, numpy as np
from mathutils import Vector
AQUI = os.path.dirname(os.path.abspath(__file__)); FOTOS = os.environ.get('FOTOS') or os.path.join(AQUI, '..', 'fotos'); sys.path.insert(0, AQUI)
import painel_pecas as pp
sc = bpy.context.scene; sc.render.engine = 'BLENDER_WORKBENCH'
sh = sc.display.shading; sh.light = 'STUDIO'; sh.color_type = 'TEXTURE'; sh.show_cavity = False; sh.show_specular_highlight = False;
sc.render.film_transparent = False; sc.view_settings.view_transform = 'Standard'
sc.world = sc.world or bpy.data.worlds.new('w'); sh.background_type = 'VIEWPORT'; sh.background_color = (.82, .84, .88)
cam = bpy.data.cameras.new('cam'); co = bpy.data.objects.new('cam', cam); sc.collection.objects.link(co); sc.camera = co; cam.type = 'ORTHO'
fc = bpy.data.curves.new('rot', 'FONT'); ro = bpy.data.objects.new('rot', fc); sc.collection.objects.link(ro); fc.align_x = 'CENTER'
mt = bpy.data.materials.new('rot'); mt.diffuse_color = (.05, .05, .08, 1); fc.materials.append(mt); ro.parent = co
def tile(alvo, direcao, escala, texto, w=420, h=420):
    sc.render.resolution_x, sc.render.resolution_y = w, h
    d = Vector(direcao).normalized(); co.location = Vector(alvo) + d * 3; co.rotation_euler = (-d).to_track_quat('-Z', 'Y').to_euler(); cam.ortho_scale = escala
    k = escala / max(w, h); fc.body = texto; fc.size = 30 * k; ro.location = (0, -(h / 2 - 16) * k, -1)
    p = os.path.join(bpy.app.tempdir, 't.png'); sc.render.filepath = p; bpy.ops.render.render(write_still=True)
    im = bpy.data.images.load(p, check_existing=False); a = np.array(im.pixels[:]).reshape(h, w, 4); bpy.data.images.remove(im); return a
def salvar(nome, linhas):
    L = max(sum(t.shape[1] for t in l) for l in linhas); ln = []
    for l in linhas:
        a = np.concatenate(l, axis=1); f = np.ones((a.shape[0], L, 4)); f[..., :3] = (.82, .84, .88); f[:, :a.shape[1]] = a; ln.append(f)
    A = np.concatenate(ln[::-1], axis=0); im = bpy.data.images.new(nome, A.shape[1], A.shape[0]); im.pixels = A.ravel().tolist()
    im.filepath_raw = os.path.join(FOTOS, nome + '.png'); im.file_format = 'PNG'; im.save()
def padrao():
    for o in pp.roupas(): o['ativa'] = False
    for b in pp.ordem(): pp.trocar(b, pp.variantes(b)[0])
sc.frame_set(1); padrao(); pp.colorir(True)
ESC = 1.1
a = [tile((0, 0, .5), d, ESC, t, 560, 900) for d, t in (((0, -1, 0), 'frente'), ((1, -.0, 0), 'lado'), ((0, 1, 0), 'costas'))]
pp.separar(True); a.append(tile((0, 0, .47), (0.35, -1, .05), 1.35, 'separado', 760, 900)); pp.separar(False)
salvar('1_partes_coloridas', [a])
F = {'nariz': ((0, 0, .77), (.65, -1, .1), .42), 'olho': ((0, 0, .8), (0, -1, 0), .38), 'boca': ((0, 0, .72), (.25, -1, 0), .30), 'orelha': ((0, 0, .79), (.75, -.6, .1), .46), 'mao': ((.19, 0, .36), (.35, -1, .1), .30), 'pe': ((0, 0, .1), (.7, -1, .25), .36)}
def rosto_base(): padrao(); pp.trocar('olho', 'redondo'); pp.trocar('boca', 'sorriso'); pp.trocar('nariz', 'anime')
linhas = []
for b in pp.ordem():
    l = []
    for v in pp.variantes(b):
        padrao()
        if b in ('nariz', 'boca', 'orelha', 'olho'): rosto_base()
        pp.trocar(b, v); l.append(tile(*F[b], f"{b}: {v.replace('_', ' ')}"))
        if b == 'orelha' and v == 'padrao': l.append(tile((0, .02, .77), (.6, .8, .1), .42, 'orelha: padrao (atras)'))
    linhas.append(l)
salvar('2_trocas', linhas)
pp.colorir(False); linhas = []
COMB = [('A', dict(nariz='anime', olho='redondo', boca='sorriso', orelha='padrao', mao='padrao', pe='padrao')),
        ('B', dict(nariz='bola', olho='bravo', boca='neutra', orelha='padrao', mao='gancho', pe='casco')),
        ('C', dict(nariz='longo_retangular', olho='amendoado', boca='aberta_O', orelha='robo', mao='bola', pe='bloco')),
        ('D', dict(nariz='anime', olho='amendoado', boca='sorriso', orelha='elfo', mao='grande', pe='grande'))]
def vestir(c): [pp.trocar(b, v) for b, v in c.items()]
for part in (False, True):
    pp.colorir(part); sc.frame_set(1); l = []
    for n, c in COMB: vestir(c); l.append(tile((0, 0, .5), (.25, -1, .05), 1.12, f'{n}', 560, 800))
    linhas.append(l)
salvar('3_combinacoes', linhas)
pp.colorir(False); l = []
for (n, c), q in zip(COMB, (16, 46, 16, 46)): vestir(c); sc.frame_set(q); l.append(tile((0, 0, .5), (.45, -1, .05), 1.2, f'{n}, quadro {q}', 560, 800))
salvar('4_animacao', [l])
# 12: controles de corpo
import medidas
rosto_base(); pp.trocar('olho', 'anime'); pp.trocar('boca', 'neutra'); pp.colorir(False); pp.animar('corpo'); C = medidas.CONTROLES
def corpo(nome, q=1, d=(.35, -1, .05), **v): sc.frame_set(q); pp.medir(**v); return tile((0, 0, .55), d, 1.5, nome, 300, 400)
ks = list(C); linhas = [[x for k in ks[i:i + 4] for x in (corpo(k + ' min', **{k: C[k][0]}), corpo(k + ' max', **{k: C[k][1]}))] for i in range(0, len(ks), 4)]
salvar('12_corpo_controles', linhas)
TIPOS = dict(normal={}, crianca=dict(altura=.75, cabeca=1.3, perna_comp=.8, braco_comp=.85), alto=dict(altura=1.1, cabeca=.8, perna_comp=1.4, braco_comp=1.25, tronco=1.15),
    forte=dict(ombro=1.3, braco_gross=1.4, perna_gross=1.3, barriga=1.15, mao=1.3, pe=1.2), gordo=dict(barriga=1.4, quadril=1.25, perna_gross=1.3, braco_gross=1.25, perna_comp=.85),
    magro=dict(barriga=.75, quadril=.85, perna_gross=.75, braco_gross=.7, ombro=.85))
salvar('13_corpo_tipos', [[corpo(n, q, d, **v) for n, v in TIPOS.items()] for q, d in ((1, (.35, -1, .05)), (16, (.35, -1, .05)), (46, (1, -.35, .05)))])
# 14: roupas
LOOKS = [dict(camisa='camiseta', calca='calca', calcado='sapato'), dict(camisa='manga_longa', calca='saia', calcado='bota'), dict(camisa='regata', calca='bermuda', calcado='bota', luva='luva'), dict(camisa='manga_longa', calca='calca', calcado='bota', luva='luva')]
linhas = []
for l in LOOKS:
    for b in pp.lista_roupas(): pp.vestir(b, l.get(b, 'nenhuma'), False)
    pp.montar()
    linhas.append([corpo('frente', 1, (.3, -1, .05)), corpo('costas', 1, (-.3, 1, .1)), corpo('andando', 16, (.45, -1, .05)), corpo('forte', 16, (.45, -1, .05), **TIPOS['forte']), corpo('gordo', 46, (.45, -1, .05), **TIPOS['gordo'])])
salvar('14_roupas', linhas); pp.despir()
# 15: expressoes e sobrancelhas
pp.medir(); pp.animar('parado'); sc.frame_set(1); pp.trocar('olho', 'anime'); pp.trocar('boca', 'neutra'); pp.vestir('sobrancelha', 'normal'); Z_ = .79 if pp.corpo_atual() == 'masculino' else .805; linhas = [[], []]
for i, (n, v) in enumerate(pp.expressoes()['prontas'].items()): pp.expressar(v); linhas[i // 5].append(tile((0, 0, Z_), (.15, -1, .02), .36, n, 300, 300))
pp.expressar({}); linhas.append([])
for v in pp.variantes('sobrancelha')[:5]: pp.vestir('sobrancelha', v); linhas[2].append(tile((0, 0, Z_), (.15, -1, .02), .36, 'sobrancelha ' + v, 300, 300))
salvar('15_expressoes', linhas); pp.despir()
pp.medir(); pp.animar('tudo')
# prova de que o teste de emenda nao e vazio
pp.separar(True); bpy.context.view_layer.update(); dg = bpy.context.evaluated_depsgraph_get(); sc.frame_set(1); dg.update(); corpo = bpy.data.objects['Corpo']
A = [v.co.copy() for v in corpo.evaluated_get(dg).data.vertices]; sc.frame_set(16); dg = bpy.context.evaluated_depsgraph_get()
B = corpo.evaluated_get(dg).data.vertices; print('MOVIMENTO_MAX_CORPO', round(max((a - b.co).length for a, b in zip(A, B)), 4))
padrao(); o = bpy.data.objects['pe_E__casco']; pp.trocar('pe', 'casco'); pp.separar(True); [setattr(x, 'location', (0, 0, 0)) for x in pp.pecas()]
def fresta():
    dg = bpy.context.evaluated_depsgraph_get(); ev = [v.co for v in o.evaluated_get(dg).data.vertices][:17]; cb = [v.co for v in corpo.evaluated_get(dg).data.vertices]
    return max(min((p - c).length for c in cb) for p in ev)
bpy.context.view_layer.update(); print('FRESTA_NORMAL', round(fresta(), 6))
for v in range(17): o.vertex_groups['mixamorig:LeftFoot'].add([v], 1.0, 'REPLACE'); o.vertex_groups['mixamorig:LeftLeg_forma'].remove([v])
o.data.update(); bpy.context.view_layer.update(); print('FRESTA_COM_PESO_ERRADO_DE_PROPOSITO', round(fresta(), 6))
