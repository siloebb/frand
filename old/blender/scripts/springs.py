"""Spring bones of loose clothes. They are born here; the sway is computed live in the engine (bevy_app/src/spring.rs).

Each chain goes down from the part attached to the body to the hem. Each joint has a resting place: the mix of the body bones in "follows".
In Blender the joint always stays at rest (Armature constraint). In the engine it tries to get back there, with a delay."""
import bpy, json
from measures import SCALE

def prepare(arm, springs, colliders, soft={}):
    """springs: {piece: dict(freq, damping, cone, chains=[[dict(bone, pos, follows, radius)]])}. radius: thickness of the lock there, so the arm touches it from outside. Call after measures.prepare.
    soft: what the body's soft bones follow. Clothes follow that, and not the soft bone itself: only one thing sways."""
    for j in (j for m in springs.values() for c in m['chains'] for j in c):
        f = {}
        for n, w in j['follows'].items():
            for k, x in ({n: 1} if n not in soft else {'mixamorig:' + k: x for k, x in soft[n].items()}).items(): f[k] = f.get(k, 0) + w * x
        j['follows'] = f
    inv = arm.matrix_world.inverted(); shape = lambda n: n + '_shape' if n + '_shape' in SCALE else n
    joints = [(j, c[k + 1] if k + 1 < len(c) else None, c[k - 1]) for m in springs.values() for c in m['chains'] for k, j in enumerate(c)]
    for ob in bpy.data.objects: ob.select_set(False)
    bpy.context.view_layer.objects.active = arm; arm.select_set(True)
    bpy.ops.object.mode_set(mode='EDIT'); eb = arm.data.edit_bones
    for j, prox, ant in joints:
        b = eb.new(j['bone']); b.head = inv @ j['pos']; d = (prox['pos'] - j['pos']) if prox else (j['pos'] - ant['pos']) * .3
        b.tail = inv @ (j['pos'] + d); b.parent = None      # no parent: with the root as parent, its scale would count twice
    bpy.ops.object.mode_set(mode='OBJECT')
    for j, _, _ in joints:
        c = arm.pose.bones[j['bone']].constraints.new('ARMATURE')
        for n, w in j['follows'].items():
            t = c.targets.new(); t.target = arm; t.subtarget = shape(n); t.weight = w
    arm['springs'] = json.dumps({n: {**{k: v for k, v in m.items() if k != 'chains'},
        'chains': [[dict(bone=j['bone'], radius=round(j.get('radius', .004), 4), follows={shape(n_): round(w, 5) for n_, w in j['follows'].items()}) for j in c] for c in m['chains']]} for n, m in springs.items()})
    arm['colliders'] = json.dumps(colliders)

def table(arm): return dict(springs=json.loads(arm['springs']), colliders=json.loads(arm['colliders']))
