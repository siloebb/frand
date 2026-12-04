"""Reads and writes .frand files: a zip with a fixed date inside, so the same content always gives the same file. Does not need bpy.
Blender -b --factory-startup -P blender/scripts/frand_file.py -- --join out.frand a.frand [b.frand]     joins the files of several into one
Blender -b --factory-startup -P blender/scripts/frand_file.py -- --pack folder out.frand                turns a folder into a .frand

Where they live, inside bevy_app/assets/frand:
  bodies/<kind>.frand            body.json (what it inherits and its slots) and, if it has them:
                                   body.glb         skeleton, skin and body animation
                                   character.json   parts, fields, colors, expressions, controls (goes along to whoever inherits)
                                   sockets.json     where each sewn piece is sewn
                                   drawings/*/*.png iris, pupil and fabric pattern
  characters/<name>.frand        (folder of the project) sheet.json, photo.png, credits.txt and pieces/<slot>/<piece>.frand: whole, only the ones that are not from the factory. See character.rs
  pieces/<slot>/<piece>.frand    piece.json, <body>.glb for each body, <body>.json (sway and hidden skin) and, if it came from a model, original.glb and photo.png"""
import json, os, sys, zipfile
FORMAT = 1
FIRST = ('body.json', 'piece.json', 'sheet.json')
FOLDER = os.environ.get('FRAND') or os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'bevy_app', 'assets', 'frand')
def read(path):
    if not os.path.exists(path): return {}
    with zipfile.ZipFile(path) as z: return {n: z.read(n) for n in z.namelist()}
def write(path, files):
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True); tmp = path + '.tmp'
    with zipfile.ZipFile(tmp, 'w') as z:
        for n in sorted(files, key=lambda n: (n not in FIRST, n)):
            i = zipfile.ZipInfo(n, (1980, 1, 1, 0, 0, 0)); i.compress_type = zipfile.ZIP_STORED if n.endswith('.png') else zipfile.ZIP_DEFLATED; i.external_attr = 0o644 << 16; z.writestr(i, files[n], compresslevel=9)
    os.replace(tmp, path)
def update(path, new, remove=lambda n: False):
    """Changes only what is in `new`; a name with None, or that `remove` accepts, leaves."""
    files = {n: d for n, d in read(path).items() if not remove(n)} | new; write(path, {n: d for n, d in files.items() if d is not None})
def text(j, short=False): return (json.dumps(j, ensure_ascii=False, **(dict(separators=(',', ':')) if short else dict(indent=1))) + '\n').encode()
def sheet(path):
    """The piece.json of a .frand, or {}."""
    d = read(path).get('piece.json'); return json.loads(d) if d else {}
def character(txt, used):
    """The files of a character. txt: its sheet; used: {(slot, piece)}. The app does the same (character.rs, "pack")."""
    files, credits = {'sheet.json': txt.encode('utf-8')}, []
    for slot, piece in sorted(used):
        p = os.path.join(FOLDER, 'pieces', slot, piece + '.frand'); j = sheet(p)
        if j.get('credit'): credits.append(f"{slot}/{piece}: {j['credit']}\n")
        if not j or j.get('origin') == 'factory': continue
        with open(p, 'rb') as f: files[f'pieces/{slot}/{piece}.frand'] = f.read()
    if credits: files['credits.txt'] = ''.join(credits).encode('utf-8')
    return files
def command_line(a):
    if a[0] == '--join':
        files = {}
        for p in a[2:]: files |= read(p)
        assert 'piece.json' in files or 'body.json' in files, 'nothing to join'
        write(a[1], files)
    elif a[0] == '--pack':
        files = {}
        for n in sorted(os.listdir(a[1])):
            if not n.startswith('.'):
                with open(os.path.join(a[1], n), 'rb') as f: files[n] = f.read()
        assert 'piece.json' in files, f'{a[1]}: there is no piece.json'
        j = json.loads(files['piece.json']); j.setdefault('file_format', FORMAT); files['piece.json'] = text(j); write(a[2], files)
    else: raise SystemExit('use --join or --pack')
    print('FRAND', a[1 if a[0] == '--join' else 2])
if __name__ == '__main__' and '--' in sys.argv: command_line(sys.argv[sys.argv.index('--') + 1:])
