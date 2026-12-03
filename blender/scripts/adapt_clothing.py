"""Takes a torso garment made for another body to the body of the open scene. Outputs a .glb ready to import.
Blender -b <body scene>.blend -P adapt_clothing.py -- model.glb output.glb --heights 1.0:.455,2.3:.50,6.2:.577,9.5:.64 [--meshes Object_4,Object_5] [--inside Object_3] [--gap .005] [--smoothing 4] [--width .56:.08] [--weld .002] [--hem 1.7]
  --heights    height in the model : height on our body (hem, waist, bust, top...). In between, proportional
  --meshes     the meshes that go in. Without it, all of them
  --inside     the mesh closest to the body: the others keep the distance they had from it. It may be one that does not go in
  --hem        cuts straight everything below that model height (crooked or torn hem)
  --weld       merges points within this distance, at the end: closes the gap between panels
  --width      armpit height : how far the garment goes sideways, from the middle, from there up (beyond is the arm)
  --gap        distance from the skin.   --smoothing  how many times to smooth (clothes do not go into every curve of the skin)
Each point is looked up by height and by angle around the torso; the distance to the middle comes from our body. The body's arms do not count."""
import bpy, bmesh, math, os, sys
from mathutils import Vector
from mathutils.bvhtree import BVHTree
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE); import import_piece, frand
TORSO = {'Hips', 'Spine', 'Spine1', 'Spine2', 'Neck', 'LeftShoulder', 'RightShoulder', 'LeftUpLeg', 'RightUpLeg'}      # the thigh counts: the hip skin is almost all its
def options(a):
    src_file, out, *r = a; o = {'--gap': '.005', '--smoothing': '4', '--meshes': '', '--inside': '', '--width': '9:1', '--weld': '0', '--hem': ''}
    while r:
        if r[0] not in ('--heights', '--meshes', '--inside', '--gap', '--smoothing', '--width', '--weld', '--hem'): raise import_piece.Error(f'unknown option {r[0]}')
        o[r[0]] = r[1]; r = r[2:]
    if '--heights' not in o: raise import_piece.Error('--heights is missing')
    return os.path.abspath(src_file), os.path.abspath(out), o
def slice_(segs, z):
    """Middle and half size (x, y) of the slice at height z."""
    q = [a + (b - a) * ((z - a.z) / (b.z - a.z)) for a, b in segs if (a.z - z) * (b.z - z) < 0]
    if len(q) < 6: return None
    x0, x1, y0, y1 = min(p.x for p in q), max(p.x for p in q), min(p.y for p in q), max(p.y for p in q); return Vector(((x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2, (y1 - y0) / 2))
def table(segs, z0, z1, n=60):
    ts = [slice_(segs, z0 + (z1 - z0) * k / n) for k in range(n + 1)]; good = [k for k, t in enumerate(ts) if t]
    if not good: raise import_piece.Error('could not find the torso at those heights')
    ts = [t or ts[min(good, key=lambda b: abs(b - k))] for k, t in enumerate(ts)]
    def at(z): k = min(max((z - z0) / (z1 - z0) * n, 0), n - 1e-6); i = int(k); return ts[i].lerp(ts[i + 1], k - i)
    return at
def run_along(a):
    src_file, out, o = options(a); alt = sorted(tuple(map(float, p.split(':'))) for p in o['--heights'].split(',')); gap = float(o['--gap']); armpit, wide = map(float, o['--width'].split(':'))
    def height(z):
        i = next((k for k in range(1, len(alt)) if z <= alt[k][0]), len(alt) - 1); (a0, b0), (a1, b1) = alt[i - 1], alt[i]; return b0 + (b1 - b0) * (z - a0) / (a1 - a0)
    # our body's torso
    c = bpy.data.objects['Body']; me = c.data; names = {g.index: import_piece.bone(g.name) for g in c.vertex_groups if g.name.startswith('mixamorig:')}
    weight = [sum(g.weight for g in v.groups if names.get(g.group) in TORSO) for v in me.vertices]; P = [v.co.copy() for v in me.vertices]
    inside_ = [f for f in me.polygons if all(weight[i] > .5 for i in f.vertices)]; bv = BVHTree.FromPolygons(P, [list(f.vertices) for f in inside_])
    arest = {tuple(sorted((x, y))) for f in inside_ for x, y in zip(f.vertices, list(f.vertices[1:]) + [f.vertices[0]])}; ours = table([(P[x], P[y]) for x, y in arest], alt[0][1], alt[-1][1])
    new_ones = [x for x in import_piece.open_up(src_file) if x.type == 'MESH']; by = {x.name: x for x in new_ones}; nm = [x for x in o['--meshes'].split(',') if x] or list(by); missing = [x for x in nm + ([o['--inside']] if o['--inside'] else []) if x not in by]
    if missing: raise import_piece.Error(f"could not find the mesh {', '.join(missing)}. The ones that exist: {', '.join(by)}")
    lining = by[o['--inside']] if o['--inside'] else None; S = [x.matrix_world @ v.co for x in ([lining] if lining else [by[n] for n in nm]) for v in x.data.vertices]; segs = []
    for x in ([lining] if lining else [by[n] for n in nm]): q = [x.matrix_world @ v.co for v in x.data.vertices]; segs += [(q[e.vertices[0]], q[e.vertices[1]]) for e in x.data.edges]
    his = table(segs, min(p.z for p in S), max(p.z for p in S)); scl = (alt[-1][1] - alt[0][1]) / (alt[-1][0] - alt[0][0])
    bf = BVHTree.FromPolygons([lining.matrix_world @ v.co for v in lining.data.vertices], [list(f.vertices) for f in lining.data.polygons]) if lining else None
    objs = []
    # in the middle of the front and back the model's top slice is no longer whole: uses the one from chest height down
    full = max(z for z in [alt[0][0] + (alt[-1][0] - alt[0][0]) * k / 60 for k in range(61)] if his(z).w > .75 * max(his(alt[0][0] + (alt[-1][0] - alt[0][0]) * j / 60).w for j in range(61)))
    for n in nm:
        ob = by[n]; bm = bmesh.new(); bm.from_mesh(ob.data); bm.transform(ob.matrix_world); bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
        if o['--hem']: bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, 0, float(o['--hem'])), plane_no=(0, 0, 1), clear_inner=True)
        dist, direc, orig = {}, {}, {}
        for v in bm.verts:
            s = his(min(v.co.z, full)); z = height(v.co.z); t = ours(z); lim = wide + max(0, armpit - z) * 6; t.z = min(t.z, lim); ang = math.atan2((v.co.y - s.y) / max(s.w, 1e-6), (v.co.x - s.x) / max(s.z, 1e-6)); d = Vector((math.cos(ang) * t.z, math.sin(ang) * t.w, 0)).normalized(); m = Vector((t.x, t.y, z))
            h = bv.ray_cast(m + d * .4, -d)[0]; oval = (t.z * t.w) / math.hypot(t.w * d.x, t.z * d.y); r = (h - m).dot(d) if h else oval
            if r < oval * .5: r = oval      # went through the arm or leg gap and hit the back wall
            if abs(d.x) > 1e-6: r = min(r, lim / abs(d.x))
            extra = min(bf.find_nearest(v.co)[3] * scl, .004) if bf and ob is not lining else 0; dist[v] = [r + gap + extra, r + gap * .8 + extra]; direc[v] = d; orig[v] = m
        for _ in range(int(o['--smoothing'])):
            new_one = {v: max(dist[v][1], .5 * dist[v][0] + .5 * sum(dist[w][0] for w in viz) / len(viz)) if (viz := [e.other_vert(v) for e in v.link_edges]) else dist[v][0] for v in bm.verts}
            for v, x in new_one.items(): dist[v][0] = x
        for v in bm.verts: v.co = orig[v] + direc[v] * dist[v][0]
        if float(o['--weld']): bmesh.ops.remove_doubles(bm, verts=[v for v in bm.verts if v.is_boundary], dist=float(o['--weld']))
        bm.normal_update(); name = ob.name; new_item = bpy.data.meshes.new(name); bm.to_mesh(new_item); bm.free(); [new_item.materials.append(m) for m in ob.data.materials]
        x = bpy.data.objects.new('clothing_' + name, new_item); bpy.context.scene.collection.objects.link(x); objs.append(x); print('ADAPTED', name, 'points', len(new_item.vertices), 'z %.3f..%.3f' % (min(v.co.z for v in new_item.vertices), max(v.co.z for v in new_item.vertices)))
    frand.store_original(objs, out); print('CAME_OUT', out, os.path.getsize(out))
if __name__ == '__main__' and '--' in sys.argv:
    try: run_along(sys.argv[sys.argv.index('--') + 1:])
    except (import_piece.Error, IndexError, ValueError) as e: print('NOT ADAPTED:', e); sys.exit(1)
