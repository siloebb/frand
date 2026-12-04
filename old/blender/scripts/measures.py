"""Body controls (height, head, arms, legs...), with bones only. Works for any engine.

How it works
- root: new bone on the ground. Handles total height and keeps the feet on the ground when the leg changes.
- X_shape: child of X, without children, with the weight that was X's. Thickens/stretches the skin without bending the next bones.
- length: moves the next bone away (its position relative to the parent).
- head, hand and foot: equal scale on the three axes, on the bone itself.
The animation is not changed: it rotates the bones; here we only change scale and distance.

Bone axes: Y = along. On the torso, X = front/back and Z = width.
Each channel is the PRODUCT of the listed controls (1 = like the base)."""
import bpy
P = 'mixamorig:'
CONTROLS = {  # name: (minimum, maximum)
    'height': (.7, 1.3), 'head': (.7, 1.4), 'neck': (.6, 1.6), 'shoulder': (.8, 1.3), 'torso': (.8, 1.3), 'belly': (.75, 1.4), 'hips': (.8, 1.3),
    'arm_length': (.7, 1.4), 'arm_thick': (.7, 1.4), 'hand': (.7, 1.5), 'leg_length': (.7, 1.4), 'leg_thick': (.75, 1.35), 'foot': (.75, 1.5)}
SCALE, SHIFT = {}, {}
def scl(bone, x=(), y=(), z=()): SCALE[P + bone] = [list(x), list(y), list(z)]
def des(bone, x=(), y=(), z=()): SHIFT[P + bone] = [list(x), list(y), list(z)]
t, q, o, g, b, c = ['torso'], ['hips'], ['shoulder'], ['belly'], ['arm_thick'], ['arm_length']
scl('Head', *[['head']] * 3); scl('Neck_shape', y=['neck']); des('Head', y=['neck'])
scl('Hips_shape', x=q, z=q)
for k in ('Spine', 'Spine1'): scl(k + '_shape', x=g, y=t, z=g)
scl('Spine2_shape', y=t, z=o); des('Spine1', y=t); des('Spine2', y=t); des('Neck', y=t)
for s in ('Left', 'Right'):
    des(s + 'Shoulder', y=t, z=o); scl(s + 'Shoulder_shape', y=o); des(s + 'Arm', *[o] * 3)
    for k in ('Arm', 'ForeArm'): scl(f'{s}{k}_shape', x=b, y=c, z=b)
    des(s + 'ForeArm', *[c] * 3); des(s + 'Hand', *[c] * 3); scl(s + 'Hand', *[['hand']] * 3)
    des(s + 'UpLeg', z=q)
    for k in ('UpLeg', 'Leg'): scl(f'{s}{k}_shape', x=['leg_thick'], y=['leg_length'], z=['leg_thick'])
    des(s + 'Leg', *[['leg_length']] * 3); des(s + 'Foot', *[['leg_length']] * 3); scl(s + 'Foot', *[['foot']] * 3)
ROOT, HIPS = 'root', P + 'Hips'

def heights(arm):
    """Hip height = fixed + leg * leg_length + foot * foot."""
    z = lambda n: arm.data.bones[P + n].head_local.z
    thigh, ankle, h = (z('LeftUpLeg') + z('RightUpLeg')) / 2, (z('LeftFoot') + z('RightFoot')) / 2, z('Hips')
    return dict(total=h, fixed=h - thigh, leg=thigh - ankle, foot=ankle)
def table(arm):
    return dict(controls={k: dict(min=a, max=b) for k, (a, b) in CONTROLS.items()}, scale=SCALE, shift=SHIFT,
                root=dict(bone=ROOT, hips=HIPS, **heights(arm)))

def prepare(arm, meshes):
    """Creates the root and shape bones, hands them the weights and links everything to the "Measures" object. When idle, nothing moves."""
    sc = bpy.context.scene; shapes = [n[:-6] for n in SCALE if n.endswith('_shape')]
    for ob in bpy.data.objects: ob.select_set(False)
    bpy.context.view_layer.objects.active = arm; arm.select_set(True)
    bpy.ops.object.mode_set(mode='EDIT'); eb = arm.data.edit_bones
    for n in SHIFT: eb[n].use_connect = False
    r = eb.new(ROOT); r.head = (0, 0, 0); r.tail = (0, 0, .08); r.use_deform = False
    eb[HIPS].parent = r
    for n in shapes:
        o_ = eb[n]; f = eb.new(n + '_shape'); f.head, f.tail, f.roll = o_.head, o_.tail, o_.roll; f.length *= .5; f.parent = o_; f.use_connect = False
    bpy.ops.object.mode_set(mode='OBJECT')
    for n in shapes:
        bo = arm.data.bones; bo[n].use_deform = False; dif = bo[n].matrix_local.inverted() @ bo[n + '_shape'].matrix_local
        assert max(abs(dif[i][j] - (i == j)) for i in range(4) for j in range(4)) < 1e-4, f'crooked shape bone: {n}'
    for m in meshes:
        for n in shapes:
            if n in m.vertex_groups: m.vertex_groups[n].name = n + '_shape'
    m = bpy.data.objects.new('Measures', None); sc.collection.objects.link(m); m.empty_display_size = .05; m.hide_viewport = True
    for k, (a, b) in CONTROLS.items():
        m[k] = 1.0; m.id_properties_ui(k).update(min=a, max=b, soft_min=a, soft_max=b, default=1.0)
    def on(bone, channel, i, expr, names):
        d = arm.driver_add(f'pose.bones["{bone}"].{channel}', i).driver; d.type = 'SCRIPTED'
        for k in sorted(set(names)):
            v = d.variables.new(); v.name = k; v.type = 'SINGLE_PROP'; v.targets[0].id = m; v.targets[0].data_path = f'["{k}"]'
        d.expression = expr
    for n, axes in SCALE.items():
        for i, ks in enumerate(axes):
            if ks: on(n, 'scale', i, '*'.join(ks), ks)
    for n, axes in SHIFT.items():   # in Blender the shift is measured on the bone's own axes
        bo = arm.data.bones[n]; rel = bo.parent.matrix_local.inverted() @ bo.matrix_local; pos, inv = rel.translation, rel.to_3x3().inverted()
        for i in range(3):
            tr = [(inv[i][j] * pos[j], ks) for j, ks in enumerate(axes) if ks and abs(inv[i][j] * pos[j]) > 1e-6]
            if tr: on(n, 'location', i, '+'.join(f'({k:.7f})*({"*".join(ks)}-1)' for k, ks in tr), [x for _, ks in tr for x in ks])
    h = heights(arm); f = f"({h['fixed']:.7f}+{h['leg']:.7f}*leg_length+{h['foot']:.7f}*foot)"
    for i in range(3):
        on(ROOT, 'scale', i, f"height*{f}/{h['total']:.7f}", ['height', 'leg_length', 'foot'])
        on(HIPS, 'scale', i, f"{h['total']:.7f}/{f}", ['leg_length', 'foot'])
