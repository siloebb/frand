"""Models eight simple pieces and saves each as a .glb, as if they came from outside. Serves as example and as a test of the importer.
Blender -b --factory-startup blender/parts_male.blend -P blender/scripts/example_pieces.py -- <folder>"""
import bpy, math, os, sys
from mathutils import Vector, Matrix
OUT = sys.argv[sys.argv.index('--') + 1]; os.makedirs(OUT, exist_ok=True); pi = math.pi
body = bpy.data.objects['Body']; esq = bpy.data.objects['Skeleton']
def mat(name, color, im=None):
    m = bpy.data.materials.new(name); m.use_nodes = True; b = next(n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED'); b.inputs['Base Color'].default_value = (*color, 1); b.inputs['Roughness'].default_value = .8
    if im: t = m.node_tree.nodes.new('ShaderNodeTexImage'); t.image = im; m.node_tree.links.new(t.outputs['Color'], b.inputs['Base Color'])
    return m
def image(name, L, f):
    im = bpy.data.images.new(name, L, L); im.pixels.foreach_set([c for j in range(L) for i in range(L) for c in (*f((i + .5) / L, (j + .5) / L), 1)]); im.update(); im.pack(); return im
def mesh(name, pts, faces, mats, uv=None):
    me = bpy.data.meshes.new(name); me.from_pydata(pts, [], [f for f, _ in faces]); me.update()
    for m in mats: me.materials.append(m)
    for p, (_, k) in zip(me.polygons, faces): p.material_index = k; p.use_smooth = True
    if uv:
        l = me.uv_layers.new(name='UVMap')
        for lp in me.loops: l.data[lp.index].uv = uv(Vector(pts[lp.vertex_index]))
    o = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(o); return o
def lathe(rings, close=(True, True), N=24):      # rings: (function of the angle -> point, material)
    pts, faces = [], []
    for f, _ in rings: pts += [f(2 * pi * i / N) for i in range(N)]
    for k in range(len(rings) - 1):
        for i in range(N): j = (i + 1) % N; faces.append(([k * N + i, k * N + j, (k + 1) * N + j, (k + 1) * N + i], rings[k][1]))
    if close[0]: faces.append((list(range(N))[::-1], rings[0][1]))
    if close[1]: faces.append((list(range((len(rings) - 1) * N, len(rings) * N)), rings[-2][1]))
    return pts, faces
def export(name, objs):
    for o in bpy.data.objects: o.select_set(False)
    for o in objs: o.select_set(True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(OUT, name + '.glb'), use_selection=True, export_yup=True, export_animations=False, export_skins=False)
    for o in objs: bpy.data.objects.remove(o)
    print('EXAMPLE', name)
def border(s):
    g = body.vertex_groups['border_' + s].index; b = [v.co.copy() for v in body.data.vertices if any(x.group == g and x.weight > 0 for x in v.groups)]; c = sum(b, Vector()) / len(b); return c, sum((p - c).length for p in b) / len(b)
cab = [body.data.vertices[i].co for p in body.data.polygons if body.data.materials[p.material_index].name == 'part_head' for i in p.vertices]
peak = max(v.z for v in cab); rx = max(abs(v.x) for v in cab if v.z > peak - .12); ry = (max(v.y for v in cab) - min(v.y for v in cab)) / 2; cy = (max(v.y for v in cab) + min(v.y for v in cab)) / 2
# straw hat with ribbon: two materials
def el(z, e, dz=0): return lambda a: (math.cos(a) * (rx + .012) * e, cy + math.sin(a) * (ry + .014) * e, z + dz * math.cos(a) ** 2)
z0 = peak - .075; h = lathe([(el(z0 - .001, 1.0), 0), (el(z0 - .010, 1.45, .015), 0), (el(z0 - .004, 1.47, .015), 0), (el(z0 + .010, 1.06), 1), (el(z0 + .036, 1.05), 0), (el(z0 + .085, .97), 0), (el(z0 + .112, .74), 0), (el(z0 + .118, .38), 0), (el(z0 + .112, .74), 0)][:8], N=36)
export('straw', [mesh('straw', *h, [mat('Straw', (.75, .52, .18)), mat('Ribbon', (.55, .03, .04))])])
# round glasses
eye, r = border('eye_L'); pts, faces = [], []
def ring(c, R, e, N=24, S=6):
    n = len(pts)
    for i in range(N):
        a = 2 * pi * i / N
        for k in range(S): q = 2 * pi * k / S; d = R + e * math.cos(q); pts.append((c.x + math.cos(a) * d, c.y + e * math.sin(q), c.z + math.sin(a) * d))
    for i in range(N):
        for k in range(S): faces.append(([n + i * S + k, n + ((i + 1) % N) * S + k, n + ((i + 1) % N) * S + (k + 1) % S, n + i * S + (k + 1) % S], 0))
def rod(a, b, e, S=6):
    n = len(pts); t = (b - a).normalized(); u = t.orthogonal().normalized(); w = t.cross(u)
    for p in (a, b): pts.extend(tuple(p + u * (math.cos(2 * pi * k / S) * e) + w * (math.sin(2 * pi * k / S) * e)) for k in range(S))
    for k in range(S): faces.append(([n + k, n + (k + 1) % S, n + S + (k + 1) % S, n + S + k], 0))
    faces.extend([(list(range(n, n + S))[::-1], 0), (list(range(n + S, n + 2 * S)), 0)])
R = r * 1.02; fy = min(v.y for v in cab if abs(v.x) < .13 and abs(v.z - eye.z) < .06) - .012
for sx in (1, -1):
    c = Vector((eye.x * sx, fy, eye.z)); ring(c, R, .0042); o = border('ear_' + ('L' if sx > 0 else 'R'))[0]
    rod(c + Vector((R * sx, 0, .01)), Vector(((rx + .012) * sx, fy + .06, eye.z + .006)), .0036); rod(Vector(((rx + .012) * sx, fy + .06, eye.z + .006)), Vector(((rx + .010) * sx, o.y, eye.z)), .0036)
rod(Vector((eye.x - R, fy, eye.z)), Vector((-eye.x + R, fy, eye.z)), .0036); export('round', [mesh('round', pts, faces, [mat('Rims', (.02, .02, .03))])])
# backpack with image
def box(c, t, n=4):      # box with rounded corners
    P, F, N = [], [], 24
    for k in range(9):
        u = k / 8 * 2 - 1; e = (1 - abs(u) ** n) ** (1 / n) if abs(u) < 1 else 0; e = max(e, .25)
        for i in range(N):
            a = 2 * pi * i / N; s = lambda x: math.copysign(abs(x) ** (2 / n), x); P.append((c[0] + s(math.cos(a)) * t[0] * e, c[1] + s(math.sin(a)) * t[1] * e, c[2] + u * t[2]))
    for k in range(8):
        for i in range(N): j = (i + 1) % N; F.append(([k * N + i, k * N + j, (k + 1) * N + j, (k + 1) * N + i], 0))
    return P, F + [(list(range(N))[::-1], 0), (list(range(8 * N, 9 * N)), 0)]
s2, s1 = (esq.matrix_world @ esq.data.bones['mixamorig:' + n].head_local for n in ('Spine2', 'Spine1')); rear = max(v.co.y for v in body.data.vertices if abs(v.co.z - s2.z) < .05 and abs(v.co.x) < .06); cm = (0, rear + .040, (s2.z + s1.z) / 2 + .01); tm = (.075, .038, .085)
def drawing(u, v):
    if .18 < u < .82 and .10 < v < .44: return (.85, .55, .12) if min(u - .18, .82 - u, v - .10, .44 - v) > .035 else (.30, .12, .04)
    if v > .60: return (.16, .30, .62) if v > .65 else (.06, .10, .22)
    return (.22, .42, .80)
m = mesh('backpack', *box(cm, tm), [mat('Canvas', (1, 1, 1), image('canvas', 256, drawing)), mat('Strap', (.06, .05, .05))], lambda p: ((p.x - cm[0]) / tm[0] / 2 + .5, (p.z - cm[2]) / tm[2] / 2 + .5)); export('backpack', [m])
# striped shirt: the character's own t-shirt, with front UV and an image
o = bpy.data.objects['shirt__tshirt']; P = [tuple(v.co) for v in o.data.vertices]; F = [(list(p.vertices), 0) for p in o.data.polygons]
export('striped', [mesh('striped', P, F, [mat('Mesh', (1, 1, 1), image("stripes", 256, lambda u, v: (.92, .92, .90) if int(v * 8) % 2 else (.62, .05, .07)))], lambda p: (p.x * 2 + .5, p.z * 2.2))])
# snout: 14 sides, to fit a 16-sided border
c, r = border('nose'); foc = lambda dy, e: (lambda a: (c.x + math.cos(a) * r * e, c.y + dy, c.z + math.sin(a) * r * e * .85))
P, F = lathe([(foc(-.004, .86), 0), (foc(-.014, .72), 0), (foc(-.026, .74), 0), (foc(-.030, .60), 1), (foc(-.028, .2), 1)], (False, True), 14); export('pig', [mesh('pig', P, F, [mat('skin', (.9, .5, .32)), mat('Tip', (.80, .30, .30))])])
# cat ear
c, r = border('ear_L'); n = Vector((.75, .05, .65)).normalized(); up = Vector((0, 0, 1)); fr = n.cross(up).normalized(); up = fr.cross(n)
gat = lambda d, a_, b_: (lambda a: tuple(c + n * d + fr * (math.cos(a) * r * a_) + up * (math.sin(a) * r * b_)))
n2 = Vector((.9, .25, -.3)).normalized(); u2 = Vector((0, 0, 1)); f2 = n2.cross(u2).normalized(); u2 = f2.cross(n2); base = lambda a: tuple(c + n2 * .005 + f2 * (math.cos(a) * r * .8) + u2 * (math.sin(a) * r * .8))
P, F = lathe([(base, 0), (gat(.035, .62, .40), 0), (gat(.07, .40, .26), 0), (gat(.105, .10, .08), 0)], (False, True), 18); export('cat', [mesh('cat', P, F, [mat('Fur', (.10, .07, .06))])])
# cape, which sways: thick sheet behind, from the shoulders to near the ground
pts, faces, A, K = [], [], 16, 12
for k in range(K + 1):
    t = k / K
    for i in range(A + 1): u = i / A * 2 - 1; pts.append((u * (.10 + .09 * t), rear + .016 + .05 * t - (.035 * (1 - t) + .02) * u * u, .615 + (.10 - .615) * t))
for k in range(K):
    for i in range(A): a = k * (A + 1) + i; faces.append(([a, a + A + 1, a + A + 2, a + 1], 0))
n = len(pts); pts += [(x, y + .006, z) for x, y, z in pts]; faces += [([n + q for q in f[::-1]], 0) for f, _ in list(faces)]
back_to = [i for i in range(A + 1)] + [k * (A + 1) + A for k in range(1, K + 1)] + [K * (A + 1) + i for i in range(A - 1, -1, -1)] + [k * (A + 1) for k in range(K - 1, 0, -1)]
for a, b in zip(back_to, back_to[1:] + back_to[:1]): faces.append(([a, b, n + b, n + a], 0))
export('cape', [mesh('cape', pts, faces, [mat('Cloth', (.5, .02, .04))])])
# tail, as .blend because it carries the "sways" vertex group: only its points come loose
y0 = max(v.co.y for v in body.data.vertices if abs(v.co.z - .39) < .015 and abs(v.co.x) < .12) - .005; pts, faces = [], []
for k in range(13):
    t = k / 12; r = .024 * (1 - .5 * t); p = Vector((0, y0 + .16 * t, .39 + .02 * math.sin(t * 6) - .16 * t * t)); pts += [(p.x + math.cos(2 * pi * i / 10) * r, p.y, p.z + math.sin(2 * pi * i / 10) * r) for i in range(10)]
for k in range(12):
    for i in range(10): j = (i + 1) % 10; faces.append(([k * 10 + i, k * 10 + j, (k + 1) * 10 + j, (k + 1) * 10 + i], 0))
o = mesh('tail', pts, faces + [(list(range(10))[::-1], 0), (list(range(120, 130)), 0)], [mat('Fur', (.3, .15, .05))]); o.vertex_groups.new(name='sways').add(list(range(20, 130)), 1, 'REPLACE')
bpy.data.libraries.write(os.path.join(OUT, 'tail.blend'), {o}); print('EXAMPLE tail')
