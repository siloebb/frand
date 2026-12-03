"""Modela oito pecas simples e grava cada uma num .glb, como se viessem de fora. Serve de exemplo e de teste do importador.
Blender -b --factory-startup blender/partes_teste.blend -P blender/scripts/exemplos_pecas.py -- <pasta>"""
import bpy, math, os, sys
from mathutils import Vector, Matrix
SAIDA = sys.argv[sys.argv.index('--') + 1]; os.makedirs(SAIDA, exist_ok=True); pi = math.pi
corpo = bpy.data.objects['Corpo']; esq = bpy.data.objects['Esqueleto']
def mat(nome, cor, im=None):
    m = bpy.data.materials.new(nome); m.use_nodes = True; b = next(n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED'); b.inputs['Base Color'].default_value = (*cor, 1); b.inputs['Roughness'].default_value = .8
    if im: t = m.node_tree.nodes.new('ShaderNodeTexImage'); t.image = im; m.node_tree.links.new(t.outputs['Color'], b.inputs['Base Color'])
    return m
def imagem(nome, L, f):
    im = bpy.data.images.new(nome, L, L); im.pixels.foreach_set([c for j in range(L) for i in range(L) for c in (*f((i + .5) / L, (j + .5) / L), 1)]); im.update(); im.pack(); return im
def malha(nome, pts, faces, mats, uv=None):
    me = bpy.data.meshes.new(nome); me.from_pydata(pts, [], [f for f, _ in faces]); me.update()
    for m in mats: me.materials.append(m)
    for p, (_, k) in zip(me.polygons, faces): p.material_index = k; p.use_smooth = True
    if uv:
        l = me.uv_layers.new(name='UVMap')
        for lp in me.loops: l.data[lp.index].uv = uv(Vector(pts[lp.vertex_index]))
    o = bpy.data.objects.new(nome, me); bpy.context.scene.collection.objects.link(o); return o
def torno(aneis, fecha=(True, True), N=24):      # aneis: (funcao do angulo -> ponto, material)
    pts, faces = [], []
    for f, _ in aneis: pts += [f(2 * pi * i / N) for i in range(N)]
    for k in range(len(aneis) - 1):
        for i in range(N): j = (i + 1) % N; faces.append(([k * N + i, k * N + j, (k + 1) * N + j, (k + 1) * N + i], aneis[k][1]))
    if fecha[0]: faces.append((list(range(N))[::-1], aneis[0][1]))
    if fecha[1]: faces.append((list(range((len(aneis) - 1) * N, len(aneis) * N)), aneis[-2][1]))
    return pts, faces
def exporta(nome, objs):
    for o in bpy.data.objects: o.select_set(False)
    for o in objs: o.select_set(True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(SAIDA, nome + '.glb'), use_selection=True, export_yup=True, export_animations=False, export_skins=False)
    for o in objs: bpy.data.objects.remove(o)
    print('EXEMPLO', nome)
def borda(s):
    g = corpo.vertex_groups['borda_' + s].index; b = [v.co.copy() for v in corpo.data.vertices if any(x.group == g and x.weight > 0 for x in v.groups)]; c = sum(b, Vector()) / len(b); return c, sum((p - c).length for p in b) / len(b)
cab = [corpo.data.vertices[i].co for p in corpo.data.polygons if corpo.data.materials[p.material_index].name == 'parte_cabeca' for i in p.vertices]
topo = max(v.z for v in cab); rx = max(abs(v.x) for v in cab if v.z > topo - .12); ry = (max(v.y for v in cab) - min(v.y for v in cab)) / 2; cy = (max(v.y for v in cab) + min(v.y for v in cab)) / 2
# chapeu de palha com fita: dois materiais
def el(z, e, dz=0): return lambda a: (math.cos(a) * (rx + .012) * e, cy + math.sin(a) * (ry + .014) * e, z + dz * math.cos(a) ** 2)
z0 = topo - .075; h = torno([(el(z0 - .001, 1.0), 0), (el(z0 - .010, 1.45, .015), 0), (el(z0 - .004, 1.47, .015), 0), (el(z0 + .010, 1.06), 1), (el(z0 + .036, 1.05), 0), (el(z0 + .085, .97), 0), (el(z0 + .112, .74), 0), (el(z0 + .118, .38), 0), (el(z0 + .112, .74), 0)][:8], N=36)
exporta('palha', [malha('palha', *h, [mat('Palha', (.75, .52, .18)), mat('Fita', (.55, .03, .04))])])
# oculos redondos
olho, r = borda('olho_E'); pts, faces = [], []
def anel(c, R, e, N=24, S=6):
    n = len(pts)
    for i in range(N):
        a = 2 * pi * i / N
        for k in range(S): q = 2 * pi * k / S; d = R + e * math.cos(q); pts.append((c.x + math.cos(a) * d, c.y + e * math.sin(q), c.z + math.sin(a) * d))
    for i in range(N):
        for k in range(S): faces.append(([n + i * S + k, n + ((i + 1) % N) * S + k, n + ((i + 1) % N) * S + (k + 1) % S, n + i * S + (k + 1) % S], 0))
def vara(a, b, e, S=6):
    n = len(pts); t = (b - a).normalized(); u = t.orthogonal().normalized(); w = t.cross(u)
    for p in (a, b): pts.extend(tuple(p + u * (math.cos(2 * pi * k / S) * e) + w * (math.sin(2 * pi * k / S) * e)) for k in range(S))
    for k in range(S): faces.append(([n + k, n + (k + 1) % S, n + S + (k + 1) % S, n + S + k], 0))
    faces.extend([(list(range(n, n + S))[::-1], 0), (list(range(n + S, n + 2 * S)), 0)])
R = r * 1.02; fy = min(v.y for v in cab if abs(v.x) < .13 and abs(v.z - olho.z) < .06) - .012
for sx in (1, -1):
    c = Vector((olho.x * sx, fy, olho.z)); anel(c, R, .0042); o = borda('orelha_' + ('E' if sx > 0 else 'D'))[0]
    vara(c + Vector((R * sx, 0, .01)), Vector(((rx + .012) * sx, fy + .06, olho.z + .006)), .0036); vara(Vector(((rx + .012) * sx, fy + .06, olho.z + .006)), Vector(((rx + .010) * sx, o.y, olho.z)), .0036)
vara(Vector((olho.x - R, fy, olho.z)), Vector((-olho.x + R, fy, olho.z)), .0036); exporta('redondo', [malha('redondo', pts, faces, [mat('Armacao', (.02, .02, .03))])])
# mochila com imagem
def caixa(c, t, n=4):      # caixa de cantos redondos
    P, F, N = [], [], 24
    for k in range(9):
        u = k / 8 * 2 - 1; e = (1 - abs(u) ** n) ** (1 / n) if abs(u) < 1 else 0; e = max(e, .25)
        for i in range(N):
            a = 2 * pi * i / N; s = lambda x: math.copysign(abs(x) ** (2 / n), x); P.append((c[0] + s(math.cos(a)) * t[0] * e, c[1] + s(math.sin(a)) * t[1] * e, c[2] + u * t[2]))
    for k in range(8):
        for i in range(N): j = (i + 1) % N; F.append(([k * N + i, k * N + j, (k + 1) * N + j, (k + 1) * N + i], 0))
    return P, F + [(list(range(N))[::-1], 0), (list(range(8 * N, 9 * N)), 0)]
s2, s1 = (esq.matrix_world @ esq.data.bones['mixamorig:' + n].head_local for n in ('Spine2', 'Spine1')); tras = max(v.co.y for v in corpo.data.vertices if abs(v.co.z - s2.z) < .05 and abs(v.co.x) < .06); cm = (0, tras + .040, (s2.z + s1.z) / 2 + .01); tm = (.075, .038, .085)
def desenho(u, v):
    if .18 < u < .82 and .10 < v < .44: return (.85, .55, .12) if min(u - .18, .82 - u, v - .10, .44 - v) > .035 else (.30, .12, .04)
    if v > .60: return (.16, .30, .62) if v > .65 else (.06, .10, .22)
    return (.22, .42, .80)
m = malha('mochila', *caixa(cm, tm), [mat('Lona', (1, 1, 1), imagem('lona', 256, desenho)), mat('Alca', (.06, .05, .05))], lambda p: ((p.x - cm[0]) / tm[0] / 2 + .5, (p.z - cm[2]) / tm[2] / 2 + .5)); exporta('mochila', [m])
# camisa listrada: a camiseta do proprio personagem, com UV de frente e uma imagem
o = bpy.data.objects['camisa__camiseta']; P = [tuple(v.co) for v in o.data.vertices]; F = [(list(p.vertices), 0) for p in o.data.polygons]
exporta('listrada', [malha('listrada', P, F, [mat('Malha', (1, 1, 1), imagem("listras", 256, lambda u, v: (.92, .92, .90) if int(v * 8) % 2 else (.62, .05, .07)))], lambda p: (p.x * 2 + .5, p.z * 2.2))])
# focinho: 14 lados, para encaixar numa borda de 16
c, r = borda('nariz'); foc = lambda dy, e: (lambda a: (c.x + math.cos(a) * r * e, c.y + dy, c.z + math.sin(a) * r * e * .85))
P, F = torno([(foc(-.004, .86), 0), (foc(-.014, .72), 0), (foc(-.026, .74), 0), (foc(-.030, .60), 1), (foc(-.028, .2), 1)], (False, True), 14); exporta('porco', [malha('porco', P, F, [mat('pele', (.9, .5, .32)), mat('Ponta', (.80, .30, .30))])])
# orelha de gato
c, r = borda('orelha_E'); n = Vector((.75, .05, .65)).normalized(); up = Vector((0, 0, 1)); fr = n.cross(up).normalized(); up = fr.cross(n)
gat = lambda d, a_, b_: (lambda a: tuple(c + n * d + fr * (math.cos(a) * r * a_) + up * (math.sin(a) * r * b_)))
n2 = Vector((.9, .25, -.3)).normalized(); u2 = Vector((0, 0, 1)); f2 = n2.cross(u2).normalized(); u2 = f2.cross(n2); base = lambda a: tuple(c + n2 * .005 + f2 * (math.cos(a) * r * .8) + u2 * (math.sin(a) * r * .8))
P, F = torno([(base, 0), (gat(.035, .62, .40), 0), (gat(.07, .40, .26), 0), (gat(.105, .10, .08), 0)], (False, True), 18); exporta('gato', [malha('gato', P, F, [mat('Pelo', (.10, .07, .06))])])
# capa, que balanca: folha grossa atras, dos ombros ate perto do chao
pts, faces, A, K = [], [], 16, 12
for k in range(K + 1):
    t = k / K
    for i in range(A + 1): u = i / A * 2 - 1; pts.append((u * (.10 + .09 * t), tras + .016 + .05 * t - (.035 * (1 - t) + .02) * u * u, .615 + (.10 - .615) * t))
for k in range(K):
    for i in range(A): a = k * (A + 1) + i; faces.append(([a, a + A + 1, a + A + 2, a + 1], 0))
n = len(pts); pts += [(x, y + .006, z) for x, y, z in pts]; faces += [([n + q for q in f[::-1]], 0) for f, _ in list(faces)]
volta = [i for i in range(A + 1)] + [k * (A + 1) + A for k in range(1, K + 1)] + [K * (A + 1) + i for i in range(A - 1, -1, -1)] + [k * (A + 1) for k in range(K - 1, 0, -1)]
for a, b in zip(volta, volta[1:] + volta[:1]): faces.append(([a, b, n + b, n + a], 0))
exporta('capa', [malha('capa', pts, faces, [mat('Pano', (.5, .02, .04))])])
# cauda, em .blend porque leva o grupo de vertices "balanca": so os pontos dele soltam
y0 = max(v.co.y for v in corpo.data.vertices if abs(v.co.z - .39) < .015 and abs(v.co.x) < .12) - .005; pts, faces = [], []
for k in range(13):
    t = k / 12; r = .024 * (1 - .5 * t); p = Vector((0, y0 + .16 * t, .39 + .02 * math.sin(t * 6) - .16 * t * t)); pts += [(p.x + math.cos(2 * pi * i / 10) * r, p.y, p.z + math.sin(2 * pi * i / 10) * r) for i in range(10)]
for k in range(12):
    for i in range(10): j = (i + 1) % 10; faces.append(([k * 10 + i, k * 10 + j, (k + 1) * 10 + j, (k + 1) * 10 + i], 0))
o = malha('cauda', pts, faces + [(list(range(10))[::-1], 0), (list(range(120, 130)), 0)], [mat('Pelo', (.3, .15, .05))]); o.vertex_groups.new(name='balanca').add(list(range(20, 130)), 1, 'REPLACE')
bpy.data.libraries.write(os.path.join(SAIDA, 'cauda.blend'), {o}); print('EXEMPLO cauda')
