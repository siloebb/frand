"""Deixa o .glb leve, sem mudar nada do que aparece.
- cada malha fica so com os ossos que usa (o esqueleto continua um so)
- a animacao fica so com giros de ossos e o andar do quadril; o que sobra no arquivo sem uso e jogado fora"""
import json, struct
TAM = {5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4}; NUM = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT3': 9, 'MAT4': 16}

def enxuga(arq, quadril):
    d = open(arq, 'rb').read(); n = struct.unpack('<I', d[12:16])[0]; j = json.loads(d[20:20 + n]); b = bytearray(d[28 + n:28 + n + struct.unpack('<I', d[20 + n:24 + n])[0]])
    A, V = j['accessors'], j['bufferViews']
    def lugar(a): v = V[a['bufferView']]; assert 'byteStride' not in v; return v.get('byteOffset', 0) + a.get('byteOffset', 0)
    def le(i): a = A[i]; o, t = lugar(a), TAM[a['componentType']] * NUM[a['type']]; return bytes(b[o:o + t * a['count']])
    def novo(dados, **k):
        V.append(dict(buffer=0, byteOffset=len(b), byteLength=len(dados))); b.extend(dados + b'\0' * (-len(dados) % 4)); A.append(dict(bufferView=len(V) - 1, **k)); return len(A) - 1
    def le_ossos(i): a = A[i]; assert a['componentType'] in (5121, 5123), a; return struct.unpack(f"<{a['count'] * 4}{'B' if a['componentType'] == 5121 else 'H'}", le(i))      # mais de 255 ossos no esqueleto: numeros maiores
    # animacao
    for a in j.get('animations', []):
        a['channels'] = [c for c in a['channels'] if not j['nodes'][c['target']['node']]['name'].startswith('mola_') and (c['target']['path'] == 'rotation' or (c['target']['path'] == 'translation' and j['nodes'][c['target']['node']]['name'] == quadril))]
        usa = sorted({c['sampler'] for c in a['channels']}); a['samplers'] = [a['samplers'][s] for s in usa]
        for c in a['channels']: c['sampler'] = usa.index(c['sampler'])
    # um conjunto de ossos por malha
    peles, prontas = [], {}
    for no in j['nodes']:
        if 'mesh' not in no or 'skin' not in no: continue
        if no['mesh'] in prontas: no['skin'] = prontas[no['mesh']]; continue
        sk, ps = j['skins'][no['skin']], j['meshes'][no['mesh']]['primitives']; jw = [(p['attributes']['JOINTS_0'], p['attributes']['WEIGHTS_0']) for p in ps]
        usa = set()
        for ji, wi in set(jw):
            assert A[wi]['componentType'] == 5126; w = struct.unpack(f"<{A[wi]['count'] * 4}f", le(wi))
            usa |= {q for q, x in zip(le_ossos(ji), w) if x > 0}
        usa = sorted(usa); assert len(usa) < 256, (no['name'], len(usa), 'ossos demais numa malha'); pos = {q: k for k, q in enumerate(usa)}; troca = {}
        for ji, wi in set(jw):      # osso sem peso vira 0
            w = struct.unpack(f"<{A[wi]['count'] * 4}f", le(wi)); troca[ji] = novo(bytes(pos[q] if x > 0 else 0 for q, x in zip(le_ossos(ji), w)), componentType=5121, count=A[ji]['count'], type='VEC4')
        for p in ps: p['attributes']['JOINTS_0'] = troca[p['attributes']['JOINTS_0']]
        ib = le(sk['inverseBindMatrices']); ibm = novo(b''.join(ib[q * 64:q * 64 + 64] for q in usa), componentType=5126, count=len(usa), type='MAT4')
        peles.append({**sk, 'joints': [sk['joints'][q] for q in usa], 'inverseBindMatrices': ibm, 'name': no['name']}); no['skin'] = prontas[no['mesh']] = len(peles) - 1
    j['skins'] = peles
    # so o que ainda e usado
    refs = []
    for m in j['meshes']:
        for p in m['primitives']:
            refs += [(p['attributes'], k) for k in p['attributes']] + [(t, k) for t in p.get('targets', []) for k in t] + ([(p, 'indices')] if 'indices' in p else [])
    refs += [(s, 'inverseBindMatrices') for s in j['skins']] + [(s, k) for a in j.get('animations', []) for s in a['samplers'] for k in ('input', 'output')]
    ac = sorted({o[k] for o, k in refs}); na = {x: i for i, x in enumerate(ac)}
    for o, k in refs: o[k] = na[o[k]]
    j['accessors'] = [A[x] for x in ac]; imgs = [i for i in j.get('images', []) if 'bufferView' in i]; donos = [(a, 'bufferView') for a in j['accessors'] if 'bufferView' in a]
    for a in j['accessors']:
        if 'sparse' in a: donos += [(a['sparse']['indices'], 'bufferView'), (a['sparse']['values'], 'bufferView')]
    donos += [(i, 'bufferView') for i in imgs]; bv = sorted({o[k] for o, k in donos}); nb = {x: i for i, x in enumerate(bv)}; fim = bytearray(); vs = []
    for x in bv:
        v = dict(V[x]); o = v.get('byteOffset', 0); dados = b[o:o + v['byteLength']]; v['byteOffset'] = len(fim); fim.extend(dados); fim.extend(b'\0' * (-len(fim) % 4)); vs.append(v)
    for o, k in donos: o[k] = nb[o[k]]
    j['bufferViews'] = vs; j['buffers'] = [dict(byteLength=len(fim))]
    t = json.dumps(j, separators=(',', ':')).encode(); t += b' ' * (-len(t) % 4)
    open(arq, 'wb').write(struct.pack('<4sII', b'glTF', 2, 28 + len(t) + len(fim)) + struct.pack('<I4s', len(t), b'JSON') + t + struct.pack('<I4s', len(fim), b'BIN\0') + fim)
    return {p['name']: len(p['joints']) for p in peles}

def so_a_peca(arq):
    """Tira do arquivo de uma peca os ossos que ela nao usa. O esqueleto inteiro mora no corpo."""
    d = open(arq, 'rb').read(); n = struct.unpack('<I', d[12:16])[0]; j = json.loads(d[20:20 + n]); N = j['nodes']; pai = {c: i for i, x in enumerate(N) for c in x.get('children', [])}
    fica = {i for i, x in enumerate(N) if 'mesh' in x} | {q for s in j['skins'] for q in s['joints']}
    for i in list(fica):
        while i in pai: i = pai[i]; fica.add(i)
    novo = {x: k for k, x in enumerate(sorted(fica))}
    for x in N:
        if 'children' in x: x['children'] = [novo[c] for c in x['children'] if c in novo]
        if not x.get('children', [1]): del x['children']
    for s in j['skins']: s['joints'] = [novo[q] for q in s['joints']]; s.pop('skeleton', None)
    for s in j['scenes']: s['nodes'] = [novo[q] for q in s['nodes'] if q in novo]
    j['nodes'] = [N[x] for x in sorted(fica)]; t = json.dumps(j, separators=(',', ':')).encode(); t += b' ' * (-len(t) % 4); resto = d[20 + n:]
    open(arq, 'wb').write(struct.pack('<4sII', b'glTF', 2, 20 + len(t) + len(resto)) + struct.pack('<I4s', len(t), b'JSON') + t + resto)
