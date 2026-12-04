"""Exports one body of a base, already split in regions (anatomy.py), as .glb, and says what is in it.
Blender -b --factory-startup bases/<base>/anatomy_<body>.blend -P export_body.py -- out.glb out.json
out.json: regions (in order), animations and height. Each region is a material 'region_<name>' of one skinned mesh.
"""
import bpy, sys, json, re

ARGS = sys.argv[sys.argv.index('--') + 1:]
GLB, INFO = ARGS[0], ARGS[1]
for o in list(bpy.data.objects):
    if o.type not in ('ARMATURE', 'MESH'): bpy.data.objects.remove(o)
arm = next(o for o in bpy.data.objects if o.type == 'ARMATURE')
body = next(o for o in bpy.data.objects if o.type == 'MESH')
arm.name, body.name, body.data.name = 'Skeleton', 'Body', 'Body'
arm.data.pose_position = 'POSE'
# animations: plain names ("Armature|walk.001" -> "walk"), the body still at the start
names = []
for a in list(bpy.data.actions):      # renaming reorders the list: walk a copy
    a.name = re.sub(r'\.\d+$', '', a.name.split('|')[-1]); a.use_fake_user = True; names.append(a.name)
if arm.animation_data: arm.animation_data.action = None
for b in arm.pose.bones: b.location, b.rotation_quaternion, b.rotation_euler, b.scale = (0, 0, 0), (1, 0, 0, 0), (0, 0, 0), (1, 1, 1)
regions = [m.name[len('region_'):] for m in body.data.materials if m and m.name.startswith('region_')]
height = max((body.matrix_world @ v.co).z for v in body.data.vertices)
bpy.ops.export_scene.gltf(filepath=GLB, export_format='GLB', export_yup=True, export_apply=False, export_skins=True,
                          export_animations=True, export_animation_mode='ACTIONS', export_morph=False, export_cameras=False,
                          export_lights=False, export_extras=False, export_texcoords=False)
with open(INFO, 'w') as f: json.dump({'regions': regions, 'animations': sorted(names), 'height': round(height, 4)}, f)
print('EXPORTED', GLB, len(regions), 'regions', sorted(names))
