"""Makes the .glb light, without changing anything visible.
- each mesh keeps only the bones it uses (still a single skeleton)
- the animation keeps only bone rotations and the hip travel; what is left unused in the file is thrown away"""
import json, struct
TAM = {5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4}; NUM = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT3': 9, 'MAT4': 16}

def slim(src_file, hips):
    d = open(src_file, 'rb').read(); n = struct.unpack('<I', d[12:16])[0]; j = json.loads(d[20:20 + n]); b = bytearray(d[28 + n:28 + n + struct.unpack('<I', d[20 + n:24 + n])[0]])
    A, V = j['accessors'], j['bufferViews']
    def place(a): v = V[a['bufferView']]; assert 'byteStride' not in v; return v.get('byteOffset', 0) + a.get('byteOffset', 0)
    def read(i): a = A[i]; o, t = place(a), TAM[a['componentType']] * NUM[a['type']]; return bytes(b[o:o + t * a['count']])
    def new_one(data, **k):
        V.append(dict(buffer=0, byteOffset=len(b), byteLength=len(data))); b.extend(data + b'\0' * (-len(data) % 4)); A.append(dict(bufferView=len(V) - 1, **k)); return len(A) - 1
    def read_bones(i): a = A[i]; assert a['componentType'] in (5121, 5123), a; return struct.unpack(f"<{a['count'] * 4}{'B' if a['componentType'] == 5121 else 'H'}", read(i))      # more than 255 bones in the skeleton: larger numbers
    # animation
    for a in j.get('animations', []):
        a['channels'] = [c for c in a['channels'] if not j['nodes'][c['target']['node']]['name'].startswith(('spring_', 'mixamorig:soft_')) and (c['target']['path'] == 'rotation' or (c['target']['path'] == 'translation' and j['nodes'][c['target']['node']]['name'] == hips))]
        uses = sorted({c['sampler'] for c in a['channels']}); a['samplers'] = [a['samplers'][s] for s in uses]
        for c in a['channels']: c['sampler'] = uses.index(c['sampler'])
    # one set of bones per mesh
    skins, presets = [], {}
    for no in j['nodes']:
        if 'mesh' not in no or 'skin' not in no: continue
        if no['mesh'] in presets: no['skin'] = presets[no['mesh']]; continue
        sk, ps = j['skins'][no['skin']], j['meshes'][no['mesh']]['primitives']; jw = [(p['attributes']['JOINTS_0'], p['attributes']['WEIGHTS_0']) for p in ps]
        uses = set()
        for ji, wi in set(jw):
            assert A[wi]['componentType'] == 5126; w = struct.unpack(f"<{A[wi]['count'] * 4}f", read(wi))
            uses |= {q for q, x in zip(read_bones(ji), w) if x > 0}
        uses = sorted(uses); assert len(uses) < 256, (no['name'], len(uses), 'too many bones in one mesh'); pos = {q: k for k, q in enumerate(uses)}; swap = {}
        for ji, wi in set(jw):      # a bone without weight becomes 0
            w = struct.unpack(f"<{A[wi]['count'] * 4}f", read(wi)); swap[ji] = new_one(bytes(pos[q] if x > 0 else 0 for q, x in zip(read_bones(ji), w)), componentType=5121, count=A[ji]['count'], type='VEC4')
        for p in ps: p['attributes']['JOINTS_0'] = swap[p['attributes']['JOINTS_0']]
        ib = read(sk['inverseBindMatrices']); ibm = new_one(b''.join(ib[q * 64:q * 64 + 64] for q in uses), componentType=5126, count=len(uses), type='MAT4')
        skins.append({**sk, 'joints': [sk['joints'][q] for q in uses], 'inverseBindMatrices': ibm, 'name': no['name']}); no['skin'] = presets[no['mesh']] = len(skins) - 1
    j['skins'] = skins
    # only what is still used
    refs = []
    for m in j['meshes']:
        for p in m['primitives']:
            refs += [(p['attributes'], k) for k in p['attributes']] + [(t, k) for t in p.get('targets', []) for k in t] + ([(p, 'indices')] if 'indices' in p else [])
    refs += [(s, 'inverseBindMatrices') for s in j['skins']] + [(s, k) for a in j.get('animations', []) for s in a['samplers'] for k in ('input', 'output')]
    ac = sorted({o[k] for o, k in refs}); na = {x: i for i, x in enumerate(ac)}
    for o, k in refs: o[k] = na[o[k]]
    j['accessors'] = [A[x] for x in ac]; imgs = [i for i in j.get('images', []) if 'bufferView' in i]; owners = [(a, 'bufferView') for a in j['accessors'] if 'bufferView' in a]
    for a in j['accessors']:
        if 'sparse' in a: owners += [(a['sparse']['indices'], 'bufferView'), (a['sparse']['values'], 'bufferView')]
    owners += [(i, 'bufferView') for i in imgs]; bv = sorted({o[k] for o, k in owners}); nb = {x: i for i, x in enumerate(bv)}; end = bytearray(); vs = []
    for x in bv:
        v = dict(V[x]); o = v.get('byteOffset', 0); data = b[o:o + v['byteLength']]; v['byteOffset'] = len(end); end.extend(data); end.extend(b'\0' * (-len(end) % 4)); vs.append(v)
    for o, k in owners: o[k] = nb[o[k]]
    j['bufferViews'] = vs; j['buffers'] = [dict(byteLength=len(end))]
    t = json.dumps(j, separators=(',', ':')).encode(); t += b' ' * (-len(t) % 4)
    open(src_file, 'wb').write(struct.pack('<4sII', b'glTF', 2, 28 + len(t) + len(end)) + struct.pack('<I4s', len(t), b'JSON') + t + struct.pack('<I4s', len(end), b'BIN\0') + end)
    return {p['name']: len(p['joints']) for p in skins}

def only_the_piece(src_file):
    """Removes from a piece's file the bones it does not use. The whole skeleton lives in the body."""
    d = open(src_file, 'rb').read(); n = struct.unpack('<I', d[12:16])[0]; j = json.loads(d[20:20 + n]); N = j['nodes']; parent = {c: i for i, x in enumerate(N) for c in x.get('children', [])}
    stays = {i for i, x in enumerate(N) if 'mesh' in x} | {q for s in j['skins'] for q in s['joints']}
    for i in list(stays):
        while i in parent: i = parent[i]; stays.add(i)
    new_one = {x: k for k, x in enumerate(sorted(stays))}
    for x in N:
        if 'children' in x: x['children'] = [new_one[c] for c in x['children'] if c in new_one]
        if not x.get('children', [1]): del x['children']
    for s in j['skins']: s['joints'] = [new_one[q] for q in s['joints']]; s.pop('skeleton', None)
    for s in j['scenes']: s['nodes'] = [new_one[q] for q in s['nodes'] if q in new_one]
    j['nodes'] = [N[x] for x in sorted(stays)]; t = json.dumps(j, separators=(',', ':')).encode(); t += b' ' * (-len(t) % 4); rest = d[20 + n:]
    open(src_file, 'wb').write(struct.pack('<4sII', b'glTF', 2, 20 + len(t) + len(rest)) + struct.pack('<I4s', len(t), b'JSON') + t + rest)

def no_springs(src_file):
    """Removes from the body's file the bones of the clothes that sway: each piece brings its own."""
    d = open(src_file, 'rb').read(); n = struct.unpack('<I', d[12:16])[0]; j = json.loads(d[20:20 + n]); N = j['nodes']
    stays = [i for i, x in enumerate(N) if not x.get('name', '').startswith('spring_')]; new_one = {x: k for k, x in enumerate(stays)}
    for x in N:
        if 'children' in x: x['children'] = [new_one[c] for c in x['children'] if c in new_one]
        if not x.get('children', [1]): del x['children']
    for s in j['skins']:
        s['joints'] = [new_one[q] for q in s['joints']]
        if 'skeleton' in s: s['skeleton'] = new_one[s['skeleton']]
    for a in j.get('animations', []):
        for c in a['channels']: c['target']['node'] = new_one[c['target']['node']]
    for s in j['scenes']: s['nodes'] = [new_one[q] for q in s['nodes'] if q in new_one]
    j['nodes'] = [N[x] for x in stays]; t = json.dumps(j, separators=(',', ':')).encode(); t += b' ' * (-len(t) % 4); rest = d[20 + n:]
    open(src_file, 'wb').write(struct.pack('<4sII', b'glTF', 2, 20 + len(t) + len(rest)) + struct.pack('<I4s', len(t), b'JSON') + t + rest)
