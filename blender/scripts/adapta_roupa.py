"""Leva uma roupa de tronco, feita para outro corpo, para o corpo da cena aberta. Sai um .glb pronto para importar.
Blender -b <cena do corpo>.blend -P adapta_roupa.py -- modelo.glb saida.glb --alturas 1.0:.455,2.3:.50,6.2:.577,9.5:.64 [--malhas Object_4,Object_5] [--dentro Object_3] [--folga .005] [--alisa 4] [--largura .56:.08] [--solda .002] [--barra 1.7]
  --alturas  altura no modelo : altura no nosso corpo (barra, cintura, busto, topo...). Entre elas, proporcional
  --malhas   as malhas que entram. Sem isso, todas
  --dentro   a malha mais colada ao corpo: as outras guardam a distancia que tinham dela. Pode ser uma que nao entra
  --barra    corta reto tudo abaixo dessa altura do modelo (barra torta ou rasgada)
  --solda    junta os pontos a essa distancia, no fim: fecha a fresta entre os gomos
  --largura  altura da axila : ate onde a roupa vai para os lados, contando do meio, dali para cima (para fora ja e o braco)
  --folga    distancia da pele.   --alisa  quantas vezes alisar (a roupa nao entra em cada curva da pele)
Cada ponto e procurado pela altura e pelo angulo em volta do tronco; a distancia ate o meio vem do nosso corpo. Os bracos do corpo nao contam."""
import bpy, bmesh, math, os, sys
from mathutils import Vector
from mathutils.bvhtree import BVHTree
AQUI = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, AQUI); import importar_peca, frand
TRONCO = {'Hips', 'Spine', 'Spine1', 'Spine2', 'Neck', 'LeftShoulder', 'RightShoulder', 'LeftUpLeg', 'RightUpLeg'}      # a coxa conta: a pele do quadril e quase toda dela
def opcoes(a):
    arq, saida, *r = a; o = {'--folga': '.005', '--alisa': '4', '--malhas': '', '--dentro': '', '--largura': '9:1', '--solda': '0', '--barra': ''}
    while r:
        if r[0] not in ('--alturas', '--malhas', '--dentro', '--folga', '--alisa', '--largura', '--solda', '--barra'): raise importar_peca.Erro(f'nao conheco {r[0]}')
        o[r[0]] = r[1]; r = r[2:]
    if '--alturas' not in o: raise importar_peca.Erro('falta --alturas')
    return os.path.abspath(arq), os.path.abspath(saida), o
def fatia(segs, z):
    """Meio e metade do tamanho (x, y) do corte na altura z."""
    q = [a + (b - a) * ((z - a.z) / (b.z - a.z)) for a, b in segs if (a.z - z) * (b.z - z) < 0]
    if len(q) < 6: return None
    x0, x1, y0, y1 = min(p.x for p in q), max(p.x for p in q), min(p.y for p in q), max(p.y for p in q); return Vector(((x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2, (y1 - y0) / 2))
def tabela(segs, z0, z1, n=60):
    ts = [fatia(segs, z0 + (z1 - z0) * k / n) for k in range(n + 1)]; bons = [k for k, t in enumerate(ts) if t]
    if not bons: raise importar_peca.Erro('nao achei o tronco nessas alturas')
    ts = [t or ts[min(bons, key=lambda b: abs(b - k))] for k, t in enumerate(ts)]
    def em(z): k = min(max((z - z0) / (z1 - z0) * n, 0), n - 1e-6); i = int(k); return ts[i].lerp(ts[i + 1], k - i)
    return em
def corre(a):
    arq, saida, o = opcoes(a); alt = sorted(tuple(map(float, p.split(':'))) for p in o['--alturas'].split(',')); folga = float(o['--folga']); axila, largo = map(float, o['--largura'].split(':'))
    def altura(z):
        i = next((k for k in range(1, len(alt)) if z <= alt[k][0]), len(alt) - 1); (a0, b0), (a1, b1) = alt[i - 1], alt[i]; return b0 + (b1 - b0) * (z - a0) / (a1 - a0)
    # o tronco do nosso corpo
    c = bpy.data.objects['Corpo']; me = c.data; nomes = {g.index: importar_peca.osso(g.name) for g in c.vertex_groups if g.name.startswith('mixamorig:')}
    peso = [sum(g.weight for g in v.groups if nomes.get(g.group) in TRONCO) for v in me.vertices]; P = [v.co.copy() for v in me.vertices]
    dentro_ = [f for f in me.polygons if all(peso[i] > .5 for i in f.vertices)]; bv = BVHTree.FromPolygons(P, [list(f.vertices) for f in dentro_])
    arest = {tuple(sorted((x, y))) for f in dentro_ for x, y in zip(f.vertices, list(f.vertices[1:]) + [f.vertices[0]])}; nosso = tabela([(P[x], P[y]) for x, y in arest], alt[0][1], alt[-1][1])
    novos = [x for x in importar_peca.abrir(arq) if x.type == 'MESH']; por = {x.name: x for x in novos}; nm = [x for x in o['--malhas'].split(',') if x] or list(por); falta = [x for x in nm + ([o['--dentro']] if o['--dentro'] else []) if x not in por]
    if falta: raise importar_peca.Erro(f"nao achei a malha {', '.join(falta)}. As que existem: {', '.join(por)}")
    forro = por[o['--dentro']] if o['--dentro'] else None; S = [x.matrix_world @ v.co for x in ([forro] if forro else [por[n] for n in nm]) for v in x.data.vertices]; segs = []
    for x in ([forro] if forro else [por[n] for n in nm]): q = [x.matrix_world @ v.co for v in x.data.vertices]; segs += [(q[e.vertices[0]], q[e.vertices[1]]) for e in x.data.edges]
    dele = tabela(segs, min(p.z for p in S), max(p.z for p in S)); esc = (alt[-1][1] - alt[0][1]) / (alt[-1][0] - alt[0][0])
    bf = BVHTree.FromPolygons([forro.matrix_world @ v.co for v in forro.data.vertices], [list(f.vertices) for f in forro.data.polygons]) if forro else None
    objs = []
    # no meio da frente e das costas a fatia de cima do modelo ja nao e inteira: usa a da altura do peito para baixo
    cheio = max(z for z in [alt[0][0] + (alt[-1][0] - alt[0][0]) * k / 60 for k in range(61)] if dele(z).w > .75 * max(dele(alt[0][0] + (alt[-1][0] - alt[0][0]) * j / 60).w for j in range(61)))
    for n in nm:
        ob = por[n]; bm = bmesh.new(); bm.from_mesh(ob.data); bm.transform(ob.matrix_world); bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
        if o['--barra']: bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, 0, float(o['--barra'])), plane_no=(0, 0, 1), clear_inner=True)
        dist, direc, orig = {}, {}, {}
        for v in bm.verts:
            s = dele(min(v.co.z, cheio)); z = altura(v.co.z); t = nosso(z); lim = largo + max(0, axila - z) * 6; t.z = min(t.z, lim); ang = math.atan2((v.co.y - s.y) / max(s.w, 1e-6), (v.co.x - s.x) / max(s.z, 1e-6)); d = Vector((math.cos(ang) * t.z, math.sin(ang) * t.w, 0)).normalized(); m = Vector((t.x, t.y, z))
            h = bv.ray_cast(m + d * .4, -d)[0]; oval = (t.z * t.w) / math.hypot(t.w * d.x, t.z * d.y); r = (h - m).dot(d) if h else oval
            if r < oval * .5: r = oval      # passou pelo vao do braco ou da perna e bateu na parede de tras
            if abs(d.x) > 1e-6: r = min(r, lim / abs(d.x))
            extra = min(bf.find_nearest(v.co)[3] * esc, .004) if bf and ob is not forro else 0; dist[v] = [r + folga + extra, r + folga * .8 + extra]; direc[v] = d; orig[v] = m
        for _ in range(int(o['--alisa'])):
            novo = {v: max(dist[v][1], .5 * dist[v][0] + .5 * sum(dist[w][0] for w in viz) / len(viz)) if (viz := [e.other_vert(v) for e in v.link_edges]) else dist[v][0] for v in bm.verts}
            for v, x in novo.items(): dist[v][0] = x
        for v in bm.verts: v.co = orig[v] + direc[v] * dist[v][0]
        if float(o['--solda']): bmesh.ops.remove_doubles(bm, verts=[v for v in bm.verts if v.is_boundary], dist=float(o['--solda']))
        bm.normal_update(); nome = ob.name; nova = bpy.data.meshes.new(nome); bm.to_mesh(nova); bm.free(); [nova.materials.append(m) for m in ob.data.materials]
        x = bpy.data.objects.new('roupa_' + nome, nova); bpy.context.scene.collection.objects.link(x); objs.append(x); print('ADAPTOU', nome, 'pontos', len(nova.vertices), 'z %.3f..%.3f' % (min(v.co.z for v in nova.vertices), max(v.co.z for v in nova.vertices)))
    frand.grava_original(objs, saida); print('SAIU', saida, os.path.getsize(saida))
if __name__ == '__main__' and '--' in sys.argv:
    try: corre(sys.argv[sys.argv.index('--') + 1:])
    except (importar_peca.Erro, IndexError, ValueError) as e: print('NAO ADAPTOU:', e); sys.exit(1)
