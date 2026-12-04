"""Soft parts of the body: each gets a bone on each side that lags a little behind the body and comes back (the sway is the same as the clothes', see springs.py).
In blender/bodies/<body>.json, for the left side:
  "soft": {"breast": {"root": place of the bone (inside the body), "tip": where it points, "radius": [x, z], "front": [y where it starts to count, y where it counts whole],
                      "weight": how much of the skin goes with the bone at the tip, "size": [smallest, largest], "motion": [smallest, largest], "spring": {freq, damping, cone}}}
It becomes two controls: "breast" (size) and "breast_motion" (how much it sways)."""
import bpy, math
from mathutils import Vector
P, MARK = 'mixamorig:', 'soft_'
LIMIT = 4      # bones per point
def soft(x): x = min(max(x, 0), 1); return x * x * (3 - 2 * x)
def is_soft(n): return n.split(':')[-1].startswith(MARK)
def bone(name, side): return f'{P}{MARK}{name}_{side}'

def weigh(orig, cfg):
    """Hands part of the torso's weights to the new bones, on the base mesh. Whole in the middle third, so it grows round and not pointed. Arms and shoulders keep theirs. Returns what each bone follows: the mix of torso bones that was there."""
    follows, M = {}, orig.matrix_world
    for name, c in cfg.items():
        for side, sx in (('L', 1), ('R', -1)):
            new = orig.vertex_groups.new(name=bone(name, side)); tip = Vector(c['tip']); tip.x *= sx; mix = {}
            torso = {g.index: g.name for g in orig.vertex_groups if g.name.split(':')[-1].startswith('Spine')}
            for v in orig.data.vertices:
                p = M @ v.co; d = math.hypot((p.x - tip.x) / c['radius'][0], (p.z - tip.z) / c['radius'][1]); a, b = c['front']
                m = c['weight'] * soft((1 - d) * 1.5) * soft((a - p.y) / (a - b)) if d < 1 else 0
                w = {g.group: g.weight for g in v.groups if g.weight > 0}; has = sum(w.get(i, 0) for i in torso)
                if m < .01 or has <= 0: continue
                for i in torso:
                    if i in w: mix[torso[i]] = mix.get(torso[i], 0) + w[i] * m; w[i] *= 1 - m
                w[new.index] = has * m; top = sorted(w.items(), key=lambda x: -x[1])[:LIMIT]; t = sum(x for _, x in top) / sum(w.values())
                for g in orig.vertex_groups:
                    if g.index in w or any(x.group == g.index for x in v.groups): g.remove([v.index])
                for i, x in top: orig.vertex_groups[i].add([v.index], x / t, 'REPLACE')
            t = sum(mix.values()); assert t > 0, f'{name}: no skin near the tip'; top = sorted(mix.items(), key=lambda x: -x[1])[:3]; t = sum(x for _, x in top); follows[bone(name, side)] = {n.split(':')[-1]: x / t for n, x in top}
            print('SOFT', bone(name, side), 'follows', {n: round(x, 2) for n, x in follows[bone(name, side)].items()})
    return follows
def springs(cfg, follows):
    """In the format of springs.py, with the control that says how much it sways."""
    r = {}
    for name, c in cfg.items():
        chains = []
        for side, sx in (('L', 1), ('R', -1)):
            b = bone(name, side); f = {P + n: x for n, x in follows[b].items()}; at = lambda k: Vector((c[k][0] * sx, *c[k][1:]))
            chains.append([dict(bone=b, pos=at('root'), follows=f, radius=0), dict(bone=b + '_tip', pos=at('tip'), follows=f, radius=0)])
        r['body__' + name] = dict(**c['spring'], motion=name + '_motion', chains=chains)
    return r
def controls(cfg): return {k: dict(min=a, max=b) for name, c in cfg.items() for k, (a, b) in ((name, c['size']), (name + '_motion', c['motion']))}
def scale(cfg): return {bone(name, side): [[name]] * 3 for name in cfg for side in 'LR'}
def finish(arm, cfg):
    """The controls, in Blender. After springs.prepare."""
    m = bpy.data.objects['Measures']
    for k, x in controls(cfg).items(): m[k] = 1.0; m.id_properties_ui(k).update(min=x['min'], max=x['max'], soft_min=x['min'], soft_max=x['max'], default=1.0)
    for n, axes in scale(cfg).items():
        for i, (k,) in enumerate(axes):
            d = arm.driver_add(f'pose.bones["{n}"].scale', i).driver; d.type = 'SCRIPTED'; v = d.variables.new(); v.name = k; v.type = 'SINGLE_PROP'; v.targets[0].id = m; v.targets[0].data_path = f'["{k}"]'; d.expression = k
def table(arm, cfg):
    import json
    ss = [m for n, m in json.loads(arm['springs']).items() if n.startswith('body__')]
    return dict(controls=controls(cfg), scale=scale(cfg), springs=ss) if ss else {}
