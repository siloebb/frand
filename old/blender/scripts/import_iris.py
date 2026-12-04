"""Turns a 3D model of an iris into an image that any eye can use (iris "Ready image" field).
Blender -b --factory-startup -P blender/scripts/import_iris.py -- model.glb name [--without Material.002] [--spin 0 0 0] [--out file.png]
  --without  materials left out (the sparkles, for example: the eye has its own). More than one: separate with commas
  --spin     in degrees, if the model does not look forward (-y)
  --out      saves in this file, and not among the factory drawings (the app uses it: blender/import_drawing.sh)
Saves blender/drawings/iris_ready/<name>.png. Then run blender/update.sh.
The model is photographed from the front, with no light or shadow. The box around it becomes the whole image: the eye's iris (an oval) uses what fits in the oval."""
import bpy, math, os, re, sys
from mathutils import Vector, Matrix
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE); import import_piece
SIDE = 256
def command_line(a):
    src_file, name, *rest = a; without, spin, out = [], (0, 0, 0), None
    while rest:
        if rest[0] == '--without': without = rest[1].split(','); rest = rest[2:]
        elif rest[0] == '--spin': spin = [float(x) for x in rest[1:4]]; rest = rest[4:]
        elif rest[0] == '--out': out = os.path.abspath(rest[1]); rest = rest[2:]
        else: raise import_piece.Error(f'unknown option {rest[0]}')
    if not re.fullmatch(r'[a-z][a-z0-9]*(_[a-z0-9]+)*', name) or len(name) > 24 or name == 'none': raise import_piece.Error('name: lowercase letters without accents, numbers and _ (up to 24), starting with a letter')
    bpy.ops.wm.read_factory_settings(use_empty=True); objs = [o for o in import_piece.open_up(os.path.abspath(src_file)) if o.type == 'MESH']
    used = {m.name for o in objs for m in o.data.materials if m}
    if set(without) - used: raise import_piece.Error(f"could not find the material {', '.join(sorted(set(without) - used))}. The ones that exist: {', '.join(sorted(used))}")
    stays = [o for o in objs if not (o.data.materials and all(m and m.name in without for m in o.data.materials))]
    if not stays: raise import_piece.Error('no mesh was left')
    for o in objs: o.hide_render = o not in stays
    R = Matrix.Identity(4)
    for e, g in zip('ZYX', reversed(spin)): R = R @ Matrix.Rotation(math.radians(g), 4, e)
    for o in objs:
        if not o.parent or o.parent not in objs: o.matrix_world = R @ o.matrix_world
    bpy.context.view_layer.update(); ps = [o.matrix_world @ v.co for o in stays for v in o.data.vertices]; a0, z0 = (Vector([f(p[i] for p in ps) for i in range(3)]) for f in (min, max)); c, t = (a0 + z0) / 2, z0 - a0
    if min(t.x, t.z) < 1e-6: raise import_piece.Error('seen from the front the model has no size: use --spin')
    for m in bpy.data.materials: m.diffuse_color = (*import_piece.color_of(m), 1)
    sc = bpy.context.scene; sc.render.engine = 'BLENDER_WORKBENCH'; sh = sc.display.shading; sh.light = 'FLAT'; sh.color_type = 'TEXTURE'; sc.view_settings.view_transform = 'Standard'; sc.render.film_transparent = True; sc.display.render_aa = '8'
    cam = bpy.data.cameras.new('c'); co = bpy.data.objects.new('c', cam); sc.collection.objects.link(co); sc.camera = co; cam.type = 'ORTHO'; cam.clip_start, cam.clip_end = t.length * .01, t.length * 10
    co.location = (c.x, c.y - t.length * 3, c.z); co.rotation_euler = (math.pi / 2, 0, 0); m = max(t.x, t.z); cam.ortho_scale = m
    # the image is square: the smaller side is stretched later, with the photo's "pixel"
    sc.render.resolution_x, sc.render.resolution_y = max(1, round(SIDE * 2 * t.x / m)), max(1, round(SIDE * 2 * t.z / m)); sc.render.resolution_percentage = 100; sc.render.image_settings.file_format = 'PNG'; sc.render.image_settings.color_mode = 'RGBA'
    for k in ('date', 'time', 'render_time', 'frame', 'camera', 'scene', 'filename'): setattr(sc.render, 'use_stamp_' + k, False)
    dest = out or os.path.normpath(os.path.join(HERE, '..', 'drawings', 'iris_ready', name + '.png')); os.makedirs(os.path.dirname(dest), exist_ok=True); tmp = os.path.join(os.path.dirname(dest), f'.{name}.tmp.png'); sc.render.filepath = tmp; bpy.ops.render.render(write_still=True)
    im = bpy.data.images.load(tmp); im.scale(SIDE, SIDE); im.filepath_raw = dest; im.file_format = 'PNG'; im.save(); os.remove(tmp)
    print('IRIS', name, 'meshes', [o.name for o in stays], 'outside', [o.name for o in objs if o not in stays])
if __name__ == '__main__' and '--' in sys.argv:
    try: command_line(sys.argv[sys.argv.index('--') + 1:])
    except (import_piece.Error, IndexError, ValueError) as e: print('NOT IMPORTED:', e); sys.exit(1)
