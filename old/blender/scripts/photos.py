"""Blender -b parts_male.blend -P photos.py  -> makes blender/photos/*.png (does not save the .blend)"""
import bpy, os, sys, numpy as np
from mathutils import Vector
HERE = os.path.dirname(os.path.abspath(__file__)); PHOTOS = os.environ.get('PHOTOS') or os.path.join(HERE, '..', 'photos'); sys.path.insert(0, HERE)
import pieces_panel as pp
sc = bpy.context.scene; sc.render.engine = 'BLENDER_WORKBENCH'
sh = sc.display.shading; sh.light = 'STUDIO'; sh.color_type = 'TEXTURE'; sh.show_cavity = False; sh.show_specular_highlight = False;
sc.render.film_transparent = False; sc.view_settings.view_transform = 'Standard'
sc.world = sc.world or bpy.data.worlds.new('w'); sh.background_type = 'VIEWPORT'; sh.background_color = (.82, .84, .88)
cam = bpy.data.cameras.new('cam'); co = bpy.data.objects.new('cam', cam); sc.collection.objects.link(co); sc.camera = co; cam.type = 'ORTHO'
fc = bpy.data.curves.new('rot', 'FONT'); ro = bpy.data.objects.new('rot', fc); sc.collection.objects.link(ro); fc.align_x = 'CENTER'
mt = bpy.data.materials.new('rot'); mt.diffuse_color = (.05, .05, .08, 1); fc.materials.append(mt); ro.parent = co
def tile(target, direction, scale, text, w=420, h=420):
    sc.render.resolution_x, sc.render.resolution_y = w, h
    d = Vector(direction).normalized(); co.location = Vector(target) + d * 3; co.rotation_euler = (-d).to_track_quat('-Z', 'Y').to_euler(); cam.ortho_scale = scale
    k = scale / max(w, h); fc.body = text; fc.size = 30 * k; ro.location = (0, -(h / 2 - 16) * k, -1)
    p = os.path.join(bpy.app.tempdir, 't.png'); sc.render.filepath = p; bpy.ops.render.render(write_still=True)
    im = bpy.data.images.load(p, check_existing=False); a = np.array(im.pixels[:]).reshape(h, w, 4); bpy.data.images.remove(im); return a
def save(name, lines):
    L = max(sum(t.shape[1] for t in l) for l in lines); ln = []
    for l in lines:
        a = np.concatenate(l, axis=1); f = np.ones((a.shape[0], L, 4)); f[..., :3] = (.82, .84, .88); f[:, :a.shape[1]] = a; ln.append(f)
    A = np.concatenate(ln[::-1], axis=0); im = bpy.data.images.new(name, A.shape[1], A.shape[0]); im.pixels = A.ravel().tolist()
    im.filepath_raw = os.path.join(PHOTOS, name + '.png'); im.file_format = 'PNG'; im.save()
def default():
    for o in pp.clothes(): o['active'] = False
    for b in pp.order(): pp.swap(b, pp.variants(b)[0])
sc.frame_set(1); default(); pp.colorize(True)
SCL = 1.1
a = [tile((0, 0, .5), d, SCL, t, 560, 900) for d, t in (((0, -1, 0), 'front'), ((1, -.0, 0), 'side'), ((0, 1, 0), 'back'))]
pp.split_up(True); a.append(tile((0, 0, .47), (0.35, -1, .05), 1.35, 'separated', 760, 900)); pp.split_up(False)
save('1_parts_colored', [a])
F = {'nose': ((0, 0, .77), (.65, -1, .1), .42), 'eye': ((0, 0, .8), (0, -1, 0), .38), 'mouth': ((0, 0, .72), (.25, -1, 0), .30), 'ear': ((0, 0, .79), (.75, -.6, .1), .46), 'hand': ((.19, 0, .36), (.35, -1, .1), .30), 'foot': ((0, 0, .1), (.7, -1, .25), .36)}
def face_base(): default(); pp.swap('eye', 'round'); pp.swap('mouth', 'smile'); pp.swap('nose', 'anime')
lines = []
for b in pp.order():
    l = []
    for v in pp.variants(b):
        default()
        if b in ('nose', 'mouth', 'ear', 'eye'): face_base()
        pp.swap(b, v); l.append(tile(*F[b], f"{b}: {v.replace('_', ' ')}"))
        if b == 'ear' and v == 'default': l.append(tile((0, .02, .77), (.6, .8, .1), .42, 'ear: default (back)'))
    lines.append(l)
save('2_swaps', lines)
pp.colorize(False); lines = []
COMB = [('A', dict(nose='anime', eye='round', mouth='smile', ear='default', hand='default', foot='default')),
        ('B', dict(nose='ball', eye='angry', mouth='neutral', ear='default', hand='hook', foot='hoof')),
        ('C', dict(nose='long_rectangular', eye='almond', mouth='open_O', ear='robot', hand='ball', foot='block')),
        ('D', dict(nose='anime', eye='almond', mouth='smile', ear='elf', hand='big', foot='big'))]
def wear(c): [pp.swap(b, v) for b, v in c.items()]
for part in (False, True):
    pp.colorize(part); sc.frame_set(1); l = []
    for n, c in COMB: wear(c); l.append(tile((0, 0, .5), (.25, -1, .05), 1.12, f'{n}', 560, 800))
    lines.append(l)
save('3_combos', lines)
pp.colorize(False); l = []
for (n, c), q in zip(COMB, (16, 46, 16, 46)): wear(c); sc.frame_set(q); l.append(tile((0, 0, .5), (.45, -1, .05), 1.2, f'{n}, frame {q}', 560, 800))
save('4_animation', [l])
# 12: body controls
import measures
face_base(); pp.swap('eye', 'anime'); pp.swap('mouth', 'neutral'); pp.colorize(False); pp.animate('body'); C = measures.CONTROLS
def body(name, q=1, d=(.35, -1, .05), **v): sc.frame_set(q); pp.measure(**v); return tile((0, 0, .55), d, 1.5, name, 300, 400)
ks = list(C); lines = [[x for k in ks[i:i + 4] for x in (body(k + ' min', **{k: C[k][0]}), body(k + ' max', **{k: C[k][1]}))] for i in range(0, len(ks), 4)]
save('12_body_controls', lines)
KINDS = dict(normal={}, child=dict(height=.75, head=1.3, leg_length=.8, arm_length=.85), high=dict(height=1.1, head=.8, leg_length=1.4, arm_length=1.25, torso=1.15),
    strong=dict(shoulder=1.3, arm_thick=1.4, leg_thick=1.3, belly=1.15, hand=1.3, foot=1.2), fat=dict(belly=1.4, hips=1.25, leg_thick=1.3, arm_thick=1.25, leg_length=.85),
    thin=dict(belly=.75, hips=.85, leg_thick=.75, arm_thick=.7, shoulder=.85))
save('13_body_kinds', [[body(n, q, d, **v) for n, v in KINDS.items()] for q, d in ((1, (.35, -1, .05)), (16, (.35, -1, .05)), (46, (1, -.35, .05)))])
# 14: clothes
LOOKS = [dict(shirt='tshirt', pants='pants', footwear='shoe'), dict(shirt='long_sleeve', pants='skirt', footwear='boot'), dict(shirt='tank_top', pants='shorts', footwear='boot', glove='glove'), dict(shirt='long_sleeve', pants='pants', footwear='boot', glove='glove')]
lines = []
for l in LOOKS:
    for b in pp.clothing_list(): pp.wear(b, l.get(b, 'none'), False)
    pp.build()
    lines.append([body('front', 1, (.3, -1, .05)), body('back', 1, (-.3, 1, .1)), body('walking', 16, (.45, -1, .05)), body('strong', 16, (.45, -1, .05), **KINDS['strong']), body('fat', 46, (.45, -1, .05), **KINDS['fat'])])
save('14_clothes', lines); pp.undress()
# 15: expressions and eyebrows
pp.measure(); pp.animate('idle'); sc.frame_set(1); pp.swap('eye', 'anime'); pp.swap('mouth', 'neutral'); pp.wear('eyebrow', 'normal'); Z_ = .79 if pp.current_body() == 'male' else .805; lines = [[], []]
for i, (n, v) in enumerate(pp.expressions()['presets'].items()): pp.express(v); lines[i // 5].append(tile((0, 0, Z_), (.15, -1, .02), .36, n, 300, 300))
pp.express({}); lines.append([])
for v in pp.variants('eyebrow')[:5]: pp.wear('eyebrow', v); lines[2].append(tile((0, 0, Z_), (.15, -1, .02), .36, 'eyebrow ' + v, 300, 300))
save('15_expressions', lines); pp.undress()
pp.measure(); pp.animate('everything')
# proof that the seam test is not empty
pp.split_up(True); bpy.context.view_layer.update(); dg = bpy.context.evaluated_depsgraph_get(); sc.frame_set(1); dg.update(); body = bpy.data.objects['Body']
A = [v.co.copy() for v in body.evaluated_get(dg).data.vertices]; sc.frame_set(16); dg = bpy.context.evaluated_depsgraph_get()
B = body.evaluated_get(dg).data.vertices; print('MOTION_MAX_BODY', round(max((a - b.co).length for a, b in zip(A, B)), 4))
default(); o = bpy.data.objects['foot_L__hoof']; pp.swap('foot', 'hoof'); pp.split_up(True); [setattr(x, 'location', (0, 0, 0)) for x in pp.pieces()]
def slit():
    dg = bpy.context.evaluated_depsgraph_get(); ev = [v.co for v in o.evaluated_get(dg).data.vertices][:17]; cb = [v.co for v in body.evaluated_get(dg).data.vertices]
    return max(min((p - c).length for c in cb) for p in ev)
bpy.context.view_layer.update(); print('SLIT_NORMAL', round(slit(), 6))
for v in range(17): o.vertex_groups['mixamorig:LeftFoot'].add([v], 1.0, 'REPLACE'); o.vertex_groups['mixamorig:LeftLeg_shape'].remove([v])
o.data.update(); bpy.context.view_layer.update(); print('SLIT_WITH_WEIGHT_WRONG_FROM_PURPOSE', round(slit(), 6))
