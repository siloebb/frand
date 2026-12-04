"""Writes .frand files: a zip with a fixed date inside, so the same content always gives the same file. Does not need bpy.
Where they live, inside app/assets/frand (FRAND=folder changes it):
  bases/<base>.frand    base.json (bodies, regions, slots, animations) and bodies/<body>.glb (skeleton, skin split in regions)
"""
import json, os, zipfile

FORMAT = 1
FIRST = ('base.json',)
FOLDER = os.environ.get('FRAND') or os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'app', 'assets', 'frand')

def read(path):
    if not os.path.exists(path): return {}
    with zipfile.ZipFile(path) as z: return {n: z.read(n) for n in z.namelist()}

def write(path, files):
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True); tmp = path + '.tmp'
    with zipfile.ZipFile(tmp, 'w') as z:
        for n in sorted(files, key=lambda n: (n not in FIRST, n)):
            i = zipfile.ZipInfo(n, (1980, 1, 1, 0, 0, 0)); i.external_attr = 0o644 << 16
            i.compress_type = zipfile.ZIP_STORED if n.endswith('.png') else zipfile.ZIP_DEFLATED
            z.writestr(i, files[n], compresslevel=9)
    os.replace(tmp, path)

def text(j):
    return (json.dumps(j, ensure_ascii=False, indent=1) + '\n').encode()
