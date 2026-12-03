"""Painel lateral (tecla N, aba "Pecas") para trocar partes, cores e separar as pecas."""
import bpy, bmesh, functools, json, os
from mathutils import Vector
PELE_PADRAO = (.90, .50, .32)
# ---------- partes: tudo sai de blender/partes/*.json (ver partes.py); montar_partes.py deixa o resumo pronto na cena ----------
@functools.lru_cache(maxsize=8)
def _json(t): return json.loads(t)
def info(): return _json(bpy.context.scene.get('partes', '{}'))
def ordem(): return [b for b, p in info().items() if not p['roupa']]
def lista_roupas(): return [b for b, p in info().items() if p['roupa']]
def base(slot): return slot.split('_')[0]
def slots(b): return [b + '_E', b + '_D'] if info()[b]['lados'] else [b]
def todos_slots(): return [s for b in info() for s in slots(b)]
def pecas(b=None): return [o for o in bpy.data.objects if 'slot' in o and 'roupa' not in o and (b is None or base(o['slot']) == b)]
def roupas(b=None): return [o for o in bpy.data.objects if 'roupa' in o and (b is None or o['roupa'] == b)]
def variantes(b): return list(info()[b]['variantes'])
def peca(slot): return next((o['variante'] for o in bpy.data.objects if o.get('slot') == slot and o.get('ativa')), 'nenhuma')
def vestida(b): return peca(slots(b)[0])
def nome_de(b, v): return info()[b]['variantes'].get(v, {}).get('nome') or v.replace('_', ' ')
def trocar(b, variante, lado=None, remontar=True):
    """lado: None = os dois, 'E' ou 'D'."""
    for s in slots(b):
        if lado and not s.endswith('_' + lado): continue
        antes = peca(s); por_peca(s, variante)
        velho = {d['id']: d['padrao'] for d in campos(b, antes)}      # o que estava de fabrica continua de fabrica na peca nova
        for d in campos(b, variante):
            if igual(valor(s, d['id']), de_fabrica_de(dict(d, padrao=velho.get(d['id'], d['padrao'])))): por_valor(s, d['id'], de_fabrica_de(d))
    if remontar: pintar(); montar()
def por_peca(slot, variante):
    for o in bpy.data.objects:
        if o.get('slot') == slot: o['ativa'] = o['variante'] == variante
def vestir(b, variante, remontar=True): trocar(b, variante, None, remontar)
def penteados(): return _json(bpy.context.scene.get('penteados', '{}'))
def pentear(nome):
    for b, v in penteados()[nome].items(): trocar(b, v, None, False)
    pintar(); montar()
def despir():
    for o in roupas(): o['ativa'] = False
    pintar(); montar()
def mascara():      # numero com as roupas vestidas, para comparar com o mapa "cobre" do corpo
    return sum(1 << i for i, n in enumerate(bpy.context.scene.get('mascara', '').split(',')) if n and bpy.data.objects[n].get('ativa'))
def coberto(): return {c for o in roupas() if o.get('ativa') for c in o['cobre'].split(',') if c}      # pele que fica escondida sob a roupa
# ---------- campos: cores e numeros que cada peca deixa mudar ----------
TRAVA = [0]      # > 0: mudando varias coisas de uma vez, so pinta no fim
def campos(b, variante):
    vs = info()[b]['variantes']
    return vs[variante]['campos'] if variante in vs else [d for d in vs[next(iter(vs))]['campos'] if d['id'] == 'cor']      # sem peca, a cor continua guardada
def todos_campos(b):
    r = {}
    for v in info()[b]['variantes'].values():
        for d in v['campos']: r.setdefault(d['id'], d)
    return r
def rna(slot, k): return 'frand_p_' + (slot + '__' + k).replace('-', '_').replace('.', '_')
def valor(slot, k):
    """Valor atual: cor (linear), numero, ou None quando a cor opcional esta desligada."""
    sc, d = bpy.context.scene, todos_campos(base(slot))[k]
    if d['tipo'] == 'numero': return round(getattr(sc, rna(slot, k)), 3)
    if d['tipo'] == 'desenho': return getattr(sc, rna(slot, k))
    if d['tipo'] == 'cor_opcional' and not getattr(sc, rna(slot, k) + '_liga'): return None
    return tuple(getattr(sc, rna(slot, k)))
def por_valor(slot, k, v):
    sc, d = bpy.context.scene, todos_campos(base(slot))[k]; TRAVA[0] += 1
    if d['tipo'] == 'cor_opcional': setattr(sc, rna(slot, k) + '_liga', v is not None)
    if d['tipo'] == 'numero': setattr(sc, rna(slot, k), float(v))
    elif d['tipo'] == 'desenho': setattr(sc, rna(slot, k), v)
    else: setattr(sc, rna(slot, k), v if v is not None else de_hexa(d['liga']))
    TRAVA[0] -= 1
def de_fabrica_de(d): return d['padrao'] if d['tipo'] in ('numero', 'desenho') or d['padrao'] is None else de_hexa(d['padrao'])
def igual(a, b): return hexa(a) == hexa(b) if isinstance(a, tuple) and isinstance(b, tuple) else a == b
def cor_de(slot, k, voltas=4):
    """A cor que aparece: a do campo ou, desligada, a que ele segue. None = o pedaco some."""
    v = valor(slot, k); d = next((x for x in campos(base(slot), peca(slot)) if x['id'] == k), todos_campos(base(slot))[k]); segue = d.get('segue')
    if v is not None or not segue or not voltas: return v
    if segue == 'pele': sc = bpy.context.scene; return tuple(bpy.data.materials['parte_' + base(slot)]['cor_parte'] if sc.get('por_parte') else sc.get('pele', PELE_PADRAO))
    b, _, k2 = segue.partition('.'); alvo = slot if not b else next((s for s in slots(b) if s[-2:] == slot[-2:]), slots(b)[0])
    return cor_de(alvo, k2, voltas - 1)
def desligados():      # materiais de pedaco opcional que nao aparece
    return {f'tecido_{s}+{m}' for s in todos_slots() for d in campos(base(s), peca(s)) if d['tipo'] == 'cor_opcional' and not d['paleta'] and cor_de(s, d['id']) is None for m in d['alvos']}
def pinta_mat(m, c):
    m.diffuse_color = (*c, 1)
    for n in (m.node_tree.nodes if m.node_tree else []):
        if n.type == 'BSDF_PRINCIPLED': n.inputs['Base Color'].default_value = (*c, 1)
        if n.name == 'tinta': [i for i in n.inputs if i.type == 'RGBA'][1].default_value = (*c, 1)      # peca com imagem: a cor tinge
def pintar():
    pals = _json(bpy.context.scene.get('paletas', '{}'))
    for s in todos_slots():
        b = base(s); vals, chapado = {}, {}
        for d in campos(b, peca(s)):
            if d['canal'] == 'movimento': continue      # o balanco e do motor
            v = valor(s, d['id']) if d['tipo'] in ('numero', 'desenho') else cor_de(s, d['id']); vals[d['id']] = v
            if v is None or d['canal'] == 'pintura': continue
            for m in d['alvos']:
                if d['paleta']: chapado[m] = v
                else: pinta_mat(bpy.data.materials['tecido_' + s + ('' if m == 'tecido' else '+' + m)], v)
        if vals and 'paleta_' + s in bpy.data.images: pintar_paleta(s, pals[b], vals, chapado)
def ponto_a_ponto(im):
    import numpy as np
    a = np.empty(im.size[0] * im.size[1] * 4, 'f4'); im.pixels.foreach_get(a); return a.reshape(im.size[1], im.size[0], 4)
def camada(c, vals, w, h):
    """Uma camada de pintura: cor (h, w, 3), o quanto cobre (h, w, 1) e o brilho. A mesma conta esta no Bevy (partes.rs)."""
    import numpy as np
    sr = lambda v: np.array([srgb(q) for q in v], 'f4'); X, Y = np.meshgrid((np.arange(w) + .5) / w * 2 - 1, (np.arange(h) + .5) / h * 2 - 1); um = np.ones((h, w, 1), 'f4'); br = vals.get(c.get('brilho'), 0)
    if 'degrade' in c:
        a, z = sr(vals[c['degrade'][0]]), sr(vals[c['degrade'][1]]); t = np.clip(((Y + 1) / 2 - .15) / .7, 0, 1); t = (t * t * (3 - 2 * t))[..., None]; return a + (z - a) * t, um, br
    cor = sr(vals[c['cor']])
    if 'desenho' not in c:
        x, y, rx, ry = c.get('elipse') or c['fora']; d = (1 - np.sqrt(((X - x) / rx) ** 2 + ((Y - y) / ry) ** 2)) * min(rx * w, ry * h) / 2
        return cor, np.clip((d if 'elipse' in c else -d) + .5, 0, 1)[..., None], br
    nome = vals[c['desenho']]
    if nome == 'nenhum': return cor, um * 0, 0
    pasta = todos_desenhos()[c['desenho']]; D = ponto_a_ponto(bpy.data.images[f'desenho_{pasta}_{nome}']); H, W = D.shape[:2]; x, y, rx, ry = c['em']; e = vals[c['escala']] if 'escala' in c else 1
    u, v = (X - x) / (rx * e), (Y - y) / (ry * e); fora = (np.abs(u) > 1) | (np.abs(v) > 1); px, py = np.clip((u + 1) / 2 * W - .5, 0, W - 1), np.clip((v + 1) / 2 * H - .5, 0, H - 1)
    i, j = px.astype(int), py.astype(int); i2, j2 = np.minimum(i + 1, W - 1), np.minimum(j + 1, H - 1); fx, fy = (px - i)[..., None], (py - j)[..., None]
    q = (D[j, i] * (1 - fx) + D[j, i2] * fx) * (1 - fy) + (D[j2, i] * (1 - fx) + D[j2, i2] * fx) * fy
    return q[..., :3] * cor, np.where(fora[..., None], 0, q[..., 3:]), br
def todos_desenhos(): return {d['id']: d['pasta'] for b in info() for d in todos_campos(b).values() if d['tipo'] == 'desenho'}
def pintar_paleta(s, pal, vals, chapado):
    import numpy as np
    L = pal['lado']; cor, luz = np.ones((L, L, 3), 'f4'), np.zeros((L, L, 1), 'f4')
    for m, v in chapado.items(): x, y, w, h = pal['celas'][m]; cor[y:y + h, x:x + w] = [srgb(q) for q in v]
    for m, cs in pal['pinturas'].items():
        if m not in pal['celas']: continue
        x, y, w, h = pal['celas'][m]
        for c in cs:
            if any(k not in vals or vals[k] is None for k in c_usa(c)): continue
            k, a, br = camada(c, vals, w, h); r = (slice(y, y + h), slice(x, x + w)); cor[r] += (k - cor[r]) * a; luz[r] += (br - luz[r]) * a
    li = np.where(cor <= .04045, cor / 12.92, ((cor + .055) / 1.055) ** 2.4) * luz; br = np.where(li <= .0031308, 12.92 * li, 1.055 * np.maximum(li, 1e-9) ** (1 / 2.4) - .055)
    for n, a in (('paleta_', cor), ('brilho_', br)): im = bpy.data.images[n + s]; im.pixels.foreach_set(np.concatenate([a, np.ones((L, L, 1))], 2).astype('f4').ravel()); im.update(); im.pack()
    for n in bpy.data.materials['paleta_' + s].node_tree.nodes:
        if n.type == 'BSDF_PRINCIPLED': n.inputs['Emission Strength'].default_value = 1 if luz.max() > 0 else 0
def c_usa(c): return [x for k in ('degrade', 'desenho', 'cor', 'escala', 'brilho') if k in c for x in (c[k] if isinstance(c[k], list) else [c[k]])]
def de_fabrica():
    for b, p in info().items():
        for s in slots(b):
            por_peca(s, p['padrao'])
            for k, d in todos_campos(b).items(): por_valor(s, k, de_fabrica_de(d))
            for d in campos(b, p['padrao']): por_valor(s, d['id'], de_fabrica_de(d))
    pintar(); montar()
# na ficha, o que um lado (ou a parte toda) tem: {"peca": ..., "iris": {"cima": ...}}. So o que nao esta de fabrica
def escreve_parte(s):
    j = dict(peca=peca(s))
    for d in campos(base(s), peca(s)):
        v, p = valor(s, d['id']), de_fabrica_de(d)
        if igual(v, p): continue
        *gs, k = d['id'].split('.'); x = j
        for g in gs: x = x.setdefault(g, {})
        x[k] = hexa(v) if isinstance(v, tuple) else v
    return j
def escreve_partes():
    r = {}
    for b, p in info().items():
        if p['opcional'] and peca(b) == 'nenhuma': continue
        js = [escreve_parte(s) for s in slots(b)]
        if all(x == js[0] for x in js): r[b] = js[0]
        else: r.update(zip(slots(b), js))
    return r
def junta(a, b): return {**a, **{k: junta(a[k], v) if isinstance(v, dict) and isinstance(a.get(k), dict) else v for k, v in b.items()}}
def ids(j, antes=''): return [x for k, v in j.items() for x in (ids(v, antes + k + '.') if isinstance(v, dict) else [antes + k])]
def le_partes(j, avisos):
    obj = lambda x: x if isinstance(x, dict) else {}
    avisos += [f"parte '{k}' nao existe" for k in j if k not in info() and k not in todos_slots()]
    for b, p in info().items():
        for s in slots(b):
            x = junta(obj(j.get(b)), obj(j.get(s))) if s != b else obj(j.get(b)); v = x.pop('peca', p['padrao']) if 'peca' in x and (x := dict(x)) else p['padrao']
            if v not in p['variantes'] and not (v == 'nenhuma' and p['roupa']): avisos.append(f"{s} '{v}' nao existe"); v = p['padrao']
            por_peca(s, v); cs = {d['id']: d for d in campos(b, v)}
            for k, d in todos_campos(b).items(): por_valor(s, k, de_fabrica_de(d))
            avisos += [f"'{s}.{k}' nao vale para {v}" for k in ids(x) if k not in cs]
            for k, d in cs.items():
                y, tem = x, True
                for q in k.split('.'):
                    if not isinstance(y, dict) or q not in y: tem = False; break
                    y = y[q]
                val = de_fabrica_de(d)
                if tem and y is None and d['tipo'] == 'cor_opcional': val = None
                elif tem and d['tipo'] == 'numero':
                    if isinstance(y, bool) or not isinstance(y, (int, float)): avisos.append(f'{s}.{k} com erro')
                    else:
                        if not d['min'] <= y <= d['max']: avisos.append(f'{s}.{k} fora da faixa')
                        val = min(max(y, d['min']), d['max'])
                elif tem and d['tipo'] == 'desenho':
                    if y in d['opcoes']: val = y
                    else: avisos.append(f'{s}.{k} com erro')
                elif tem:
                    try: val = de_hexa(y)
                    except ValueError: avisos.append(f'{s}.{k} com erro')
                por_valor(s, k, val)
def montar():
    """Cola o corpo e as pecas ativas numa malha so ("Personagem"), soldando as bordas.
    Sem isso o Blender recalcula a luz de cada peca sozinha e a emenda aparece ao dobrar."""
    corpo = bpy.data.objects['Corpo']; some = coberto(); partes = [corpo] + [o for o in pecas() if o.get('ativa') and base(o['slot']) not in some]; fora = desligados()
    indice, nor, mats, chaves = {}, [], [], {}
    bm = bmesh.new(); dl = bm.verts.layers.deform.verify(); uvl = bm.loops.layers.uv.new('UVMap'); vs = []
    for o in partes:
        me = o.data; n = [Vector() for _ in me.vertices]; mapa = []
        cob, msc = me.uv_layers.get('cobre'), mascara()
        fica = [p for p in me.polygons if me.materials[p.material_index].name.replace('parte_', '') not in some and me.materials[p.material_index].name not in fora and not (cob and int(cob.data[p.loop_start].uv[0]) & msc)]; usa = {i for p in fica for i in p.vertices}
        for l, c in zip(me.loops, me.corner_normals): n[l.vertex_index] += c.vector
        for v in me.vertices:
            if v.index not in usa: mapa.append(None); continue
            k = tuple(v.co)                      # a borda da peca tem exatamente a mesma posicao da borda do corpo
            if k not in indice:
                indice[k] = len(vs); bv = bm.verts.new(v.co); vs.append(bv); nor.append(n[v.index].normalized())
                for g in v.groups: bv[dl][g.group] = g.weight
            mapa.append(indice[k])
        if me.shape_keys:
            for kb in me.shape_keys.key_blocks[1:]:
                basis = me.shape_keys.key_blocks[0].data
                chaves.setdefault(kb.name, {}).update({mapa[i]: d.co.copy() for i, d in enumerate(kb.data) if mapa[i] is not None and (d.co - basis[i].co).length > 1e-7})
        uv = me.uv_layers.active.data
        for p in fica:
            m = me.materials[p.material_index]
            if m not in mats: mats.append(m)
            f = bm.faces.new([vs[mapa[i]] for i in p.vertices]); f.smooth = True; f.material_index = mats.index(m)
            for lp, li in zip(f.loops, p.loop_indices): lp[uvl].uv = uv[li].uv
    novo = bpy.data.meshes.new('Personagem'); bm.to_mesh(novo); bm.free()
    for m in mats: novo.materials.append(m)
    novo.normals_split_custom_set_from_vertices(nor)
    ob = bpy.data.objects.get('Personagem')
    if ob is None:
        ob = bpy.data.objects.new('Personagem', novo); bpy.context.scene.collection.objects.link(ob)
        ob.parent = corpo.parent; ob.matrix_parent_inverse = corpo.matrix_parent_inverse
        ob.modifiers.new('Armature', 'ARMATURE').object = corpo.parent
    else:
        velho = ob.data; ob.data = novo; bpy.data.meshes.remove(velho)
    # os nomes dos grupos moram na malha: malha nova = recriar, senao ela solta dos ossos
    for g in corpo.vertex_groups:
        if g.name not in ob.vertex_groups: ob.vertex_groups.new(name=g.name)
    # shape keys das pecas (piscar, boca) passam para a malha colada
    if chaves:
        ob.shape_key_add(name='Basis', from_mix=False)
        for nome, ds in chaves.items():
            kb = ob.shape_key_add(name=nome, from_mix=False)
            for i, co in ds.items(): kb.data[i].co = co
    for o in [ob] + pecas() + roupas(): ligar(o)
    mostrar()
def expressoes(): return json.loads(bpy.context.scene.get('expressoes', '{"controles": [], "fala": [], "prontas": {}}'))
def controles(): return expressoes()['controles']
def da_expressao(k): return not k.startswith('piscar') and k not in expressoes()['fala']      # os outros sao da animacao de piscar e falar
def mistura(nome, ks, fala):
    """Como uma shape key segue os controles: {variavel: controle} e a conta. A mesma conta esta no Bevy (expressao.rs)."""
    g, L = nome.split('_')[0], nome[-2:]
    if g == 'olho':        # palpebras: juntas nao passam de 1, e somem enquanto o olho pisca
        irmas = [k for k in ks if k.startswith('olho_') and k.endswith(L)]; v = {f'v{i}': k for i, k in enumerate(irmas)}; soma = '+'.join(v); v |= {'p': 'piscar' + L, 'f': 'olho_feliz' + L}
        return v, f"v{irmas.index(nome)}/max(1,{soma})*(1-p*(1-f))"
    if g == 'boca' and nome not in fala:        # boca da expressao: perde forca enquanto fala
        irmas = [k for k in ks if k.startswith('boca_') and k not in fala]; v = {f'v{i}': k for i, k in enumerate(irmas)}; f = {f'f{i}': k for i, k in enumerate(fala)}
        return {**v, **f}, f"v{irmas.index(nome)}/max(1,{'+'.join(v)})*(1-.6*min(1,{'+'.join(f)}))"
    if g == 'piscar' and 'olho_feliz' + L in ks: return {'p': nome, 'f': 'olho_feliz' + L}, 'p*(1-f)'      # olho feliz ja esta fechado: nao pisca
    return {'v': nome}, 'v'
def ligar(o):
    """Cada shape key segue o controle de mesmo nome no objeto "Rosto" (driver simples, sem Python)."""
    sk, r = o.data.shape_keys, bpy.data.objects.get('Rosto')
    if not sk or not r or (sk.animation_data and sk.animation_data.drivers): return
    ks, fala = controles(), expressoes()['fala']
    for kb in sk.key_blocks[1:]:
        if kb.name not in r: continue
        d = kb.driver_add('value').driver; vs, conta = mistura(kb.name, ks, fala)
        for n, k in vs.items():
            v = d.variables.new(); v.name = n; v.type = 'SINGLE_PROP'; v.targets[0].id = r; v.targets[0].data_path = f'["{k}"]'
        if conta == 'v': d.type = 'AVERAGE'
        else: d.type = 'SCRIPTED'; d.expression = conta; assert d.is_simple_expression, conta
def rosto_atual():      # so a expressao: piscar e falar sao passageiros
    r = bpy.data.objects['Rosto']; return {k: round(r[k], 3) for k in controles() if da_expressao(k) and r[k] > .0005}
def expressar(v):
    r = bpy.data.objects['Rosto']
    for k in controles():
        if da_expressao(k): r[k] = float(v.get(k, 0))
    r.update_tag(); bpy.context.view_layer.update()
MODOS = {'tudo': ('corpo', 'piscar', 'boca'), 'corpo': ('corpo',), 'piscar': ('piscar',), 'boca': ('boca',), 'rosto': ('piscar', 'boca'), 'parado': ()}
def curvas(acao):
    return [f for cam in acao.layers for st in cam.strips for cb in st.channelbags for f in cb.fcurves]
def ligar_acao(o, nome):
    ad = o.animation_data_create()
    if ad.action is None or ad.action.name != nome: ad.action = bpy.data.actions[nome]
    if ad.action_slot is None and len(ad.action_suitable_slots): ad.action_slot = ad.action_suitable_slots[0]
def ativos(): return MODOS.get(bpy.context.scene.get('anim', 'tudo'), ())
def animar(modo):
    """Escolhe o que se mexe. O que fica de fora volta para a posicao parada."""
    antes = ativos(); sc = bpy.context.scene; sc['anim'] = modo; agora = ativos()
    esq, r = bpy.data.objects['Esqueleto'], bpy.data.objects['Rosto']
    bpy.data.actions['teste_juntas'].use_fake_user = True
    if 'corpo' in agora: ligar_acao(esq, 'teste_juntas')
    elif esq.animation_data and esq.animation_data.action:
        esq.animation_data.action = None
        for pb in esq.pose.bones: pb.matrix_basis.identity()
    ligar_acao(r, 'teste_rosto')
    for f in curvas(r.animation_data.action):
        grupo = 'piscar' if 'piscar' in f.data_path else 'boca'
        f.mute = grupo not in agora
    for k in controles():
        if da_expressao(k): continue
        g = k.split('_')[0]
        if g in antes and g not in agora: r[k] = 0.0
    r.animation_data.action.update_tag(); r.update_tag(); sc.frame_set(sc.frame_current)
def animar_rosto(sim):      # usado pelos scripts de foto e teste
    c = 'corpo' in ativos(); animar(('tudo' if c else 'rosto') if sim else ('corpo' if c else 'parado'))
def por(**v):
    r = bpy.data.objects['Rosto']
    for k in controles(): r[k] = float(v.get(k, 0))
    r.update_tag(); bpy.context.view_layer.update()
GRUPOS_CORPO = (('Geral', ('altura', 'cabeca', 'pescoco')), ('Tronco', ('ombro', 'tronco', 'barriga', 'quadril')),
                ('Bracos', ('braco_comp', 'braco_gross', 'mao')), ('Pernas', ('perna_comp', 'perna_gross', 'pe')))
NOMES_CORPO = {'braco_comp': 'comprimento', 'braco_gross': 'grossura', 'perna_comp': 'comprimento', 'perna_gross': 'grossura', 'tronco': 'comprimento do tronco'}
def medir(**v):
    """medir(cabeca=1.2, perna_comp=.8): o que nao for citado volta para 1."""
    m = bpy.data.objects['Medidas']
    for k in [k for _, ks in GRUPOS_CORPO for k in ks]: m[k] = float(v.get(k, 1))
    m.update_tag(); bpy.context.view_layer.update()
def mostrar():
    sep = bool(bpy.context.scene.get('separado'))
    for o in pecas(): o.hide_viewport = o.hide_render = not (sep and o.get('ativa'))
    for o in roupas(): o.hide_viewport = o.hide_render = sep or not o.get('ativa')
    for n, ver in (('Corpo', sep), ('Personagem', not sep)):
        o = bpy.data.objects[n]; o.hide_viewport = o.hide_render = not ver
def colorir(por_parte):
    bpy.context.scene['por_parte'] = bool(por_parte)
    PELE = bpy.context.scene.get('pele', PELE_PADRAO)
    for m in bpy.data.materials:
        if 'cor_parte' in m: pinta_mat(m, m['cor_parte'] if por_parte else PELE)
    pintar()
DIR = {'nariz': (0, -.16, 0), 'olho': (.05, -.12, .05), 'boca': (0, -.16, -.05), 'orelha': (.12, 0, 0), 'mao': (.10, 0, -.08), 'pe': (.05, 0, -.14)}
def separar(sim):
    bpy.context.scene['separado'] = sim; mostrar()
    for o in pecas():
        b, _, lado = o['slot'].partition('_'); d = Vector(DIR[b]); d.x *= -1 if lado == 'D' else 1
        o.location = d if sim else (0, 0, 0)
# ---------- ficha: o personagem num arquivo (o Bevy le e escreve o mesmo formato, ver ficha.rs) ----------
def corpo_atual(): return bpy.context.scene.get('corpo', 'masculino')
def pasta(): return os.environ.get('PERSONAGENS') or os.path.normpath(os.path.join(os.path.dirname(bpy.data.filepath), '..', 'personagens'))
def nome_limpo(n): return ''.join(c for c in n.strip() if c.isalnum() or c in ' -_')[:40].strip()
def fichas():
    try: return sorted(f[:-5] for f in os.listdir(pasta()) if f.endswith('.json') and not f.startswith('.'))
    except OSError: return []
def srgb(x): return 12.92 * x if x <= .0031308 else 1.055 * x ** (1 / 2.4) - .055
def linear(x): return x / 12.92 if x <= .04045 else ((x + .055) / 1.055) ** 2.4
def hexa(cor): return '#' + ''.join('%02X' % round(min(max(srgb(c), 0), 1) * 255) for c in cor)
def de_hexa(h):
    h = str(h).lstrip('#')
    if len(h) != 6: raise ValueError(h)
    return tuple(linear(int(h[i:i + 2], 16) / 255) for i in (0, 2, 4))
def faixa(k):
    d = bpy.data.objects['Medidas'].id_properties_ui(k).as_dict(); return d['min'], d['max']
def escreve_ficha():
    m, do_corpo = bpy.data.objects['Medidas'], [k for _, ks in GRUPOS_CORPO for k in ks]
    cor = bpy.context.scene.get('pele', PELE_PADRAO)
    j = dict(versao=2, corpo=corpo_atual(), pele=hexa(cor), partes=escreve_partes(), rosto=rosto_atual(), medidas={k: round(m[k], 3) for k in do_corpo if abs(m[k] - 1) > .0005})
    return json.dumps(j, indent=2, sort_keys=True, ensure_ascii=False) + '\n'
def le_ficha(txt):
    """Aplica a ficha. O que faltar fica no padrao; o que nao existir e ignorado e volta na lista de avisos."""
    try: j = json.loads(txt)
    except ValueError as e: raise ValueError(f'arquivo com erro: {e}')
    if not isinstance(j, dict) or j.get('versao') != 2: raise ValueError('versao desconhecida')
    c_ = j.get('corpo', 'masculino')
    if c_ != corpo_atual(): raise ValueError(f"esta ficha usa o corpo '{c_}'; esta cena e do corpo '{corpo_atual()}'")
    avisos, med = [], j.get('medidas', {})
    le_partes(j.get('partes', {}), avisos)
    medidas_, do_corpo = {}, [k for _, ks in GRUPOS_CORPO for k in ks]
    for k, x in med.items():
        if k not in do_corpo or isinstance(x, bool) or not isinstance(x, (int, float)): avisos.append(f"medida '{k}' nao vale"); continue
        a, z = faixa(k)
        if not a - 1e-6 <= x <= z + 1e-6: avisos.append(f'{k} fora da faixa')
        medidas_[k] = min(max(x, a), z)
    cor = PELE_PADRAO
    if 'pele' in j:
        try: cor = de_hexa(j['pele'])
        except ValueError: avisos.append('cor da pele com erro')
    cara = {}
    for k, x in j.get('rosto', {}).items():
        if k not in controles() or not da_expressao(k) or isinstance(x, bool) or not isinstance(x, (int, float)): avisos.append(f"rosto '{k}' nao vale"); continue
        if not 0 <= x <= 1: avisos.append(f'{k} fora da faixa')
        cara[k] = min(max(x, 0), 1)
    expressar(cara); sc = bpy.context.scene; pp_ = sc.get('por_parte', False)
    if hasattr(sc, 'frand_pele'): sc.frand_pele = cor       # o quadradinho de cor do painel acompanha
    sc['pele'] = cor; montar(); medir(**medidas_); colorir(pp_); return avisos
def salvar_ficha(nome):
    n = nome_limpo(nome)
    if not n: raise ValueError('escreva um nome')
    os.makedirs(pasta(), exist_ok=True); tmp = os.path.join(pasta(), f'.{n}.tmp')
    with open(tmp, 'w', encoding='utf-8') as f: f.write(escreve_ficha())
    os.replace(tmp, os.path.join(pasta(), n + '.json')); return n
def carregar_ficha(nome):
    with open(os.path.join(pasta(), nome + '.json'), encoding='utf-8') as f: return le_ficha(f.read())
def mudou_pele(sc, c):
    sc['pele'] = tuple(sc.frand_pele); colorir(False)
class FRAND_OT_salvar(bpy.types.Operator):
    bl_idname = 'frand.salvar'; bl_label = 'Salvar ficha'
    def execute(self, c):
        try: self.report({'INFO'}, 'Salvo: ' + salvar_ficha(c.scene.frand_nome))
        except (ValueError, OSError) as e: self.report({'ERROR'}, f'Nao salvou: {e}'); return {'CANCELLED'}
        return {'FINISHED'}
class FRAND_OT_carregar(bpy.types.Operator):
    bl_idname = 'frand.carregar'; bl_label = 'Carregar ficha'; bl_options = {'REGISTER', 'UNDO'}
    nome: bpy.props.StringProperty()
    def execute(self, c):
        try: av = carregar_ficha(self.nome)
        except (ValueError, OSError) as e: self.report({'ERROR'}, f'Nao carregou: {e}'); return {'CANCELLED'}
        c.scene.frand_nome = self.nome
        if av: self.report({'WARNING'}, '; '.join(av))
        return {'FINISHED'}
class FRAND_OT_trocar(bpy.types.Operator):
    bl_idname = 'frand.trocar'; bl_label = 'Trocar peca'; bl_options = {'REGISTER', 'UNDO'}
    base: bpy.props.StringProperty(); variante: bpy.props.StringProperty()
    def execute(self, c): trocar(self.base, self.variante, lado_da_tela(self.base)); return {'FINISHED'}
class FRAND_OT_pentear(bpy.types.Operator):
    bl_idname = 'frand.pentear'; bl_label = 'Penteado pronto'; bl_options = {'REGISTER', 'UNDO'}
    nome: bpy.props.StringProperty()
    def execute(self, c): pentear(self.nome); return {'FINISHED'}
class FRAND_OT_expressar(bpy.types.Operator):
    bl_idname = 'frand.expressar'; bl_label = 'Expressao pronta'; bl_options = {'REGISTER', 'UNDO'}
    nome: bpy.props.StringProperty()
    def execute(self, c): expressar(expressoes()['prontas'][self.nome]); return {'FINISHED'}
class FRAND_OT_cor(bpy.types.Operator):
    bl_idname = 'frand.cor'; bl_label = 'Cores'; bl_options = {'REGISTER', 'UNDO'}
    partes: bpy.props.BoolProperty()
    def execute(self, c): colorir(self.partes); return {'FINISHED'}
class FRAND_OT_separar(bpy.types.Operator):
    bl_idname = 'frand.separar'; bl_label = 'Separar'; bl_options = {'REGISTER', 'UNDO'}
    sim: bpy.props.BoolProperty()
    def execute(self, c): separar(self.sim); return {'FINISHED'}
class FRAND_OT_animar(bpy.types.Operator):
    bl_idname = 'frand.animar'; bl_label = 'Tocar animacao'; bl_options = {'REGISTER', 'UNDO'}
    modo: bpy.props.StringProperty()
    def execute(self, c):
        tocando = bool(c.screen and c.screen.is_animation_playing)
        if self.modo == 'parado':
            if tocando: bpy.ops.screen.animation_cancel(restore_frame=False)
            c.scene.frame_set(1); animar('parado')
        else:
            animar(self.modo)
            if c.screen and not tocando: bpy.ops.screen.animation_play()
        return {'FINISHED'}
class FRAND_OT_medir(bpy.types.Operator):
    bl_idname = 'frand.medir'; bl_label = 'Corpo normal'; bl_options = {'REGISTER', 'UNDO'}
    def execute(self, c): medir(); return {'FINISHED'}
class FRAND_OT_props(bpy.types.Operator):
    bl_idname = 'frand.props'; bl_label = 'De fabrica'; bl_options = {'REGISTER', 'UNDO'}
    base: bpy.props.StringProperty()
    def execute(self, c):
        for s in mexe(self.base):
            for d in campos(self.base, peca(s)): por_valor(s, d['id'], de_fabrica_de(d))
        pintar(); montar(); return {'FINISHED'}
# ---------- importar peca (ver importar_peca.py) ----------
def importador():
    import sys; d = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, d) if d not in sys.path else None
    import importar_peca; return importar_peca
class FRAND_OT_abrir_modelo(bpy.types.Operator):
    bl_idname = 'frand.abrir_modelo'; bl_label = 'Trazer arquivo'; bl_description = 'Traz um .glb, .fbx, .obj ou .blend para a cena'; bl_options = {'REGISTER', 'UNDO'}
    filepath: bpy.props.StringProperty(subtype='FILE_PATH'); filter_glob: bpy.props.StringProperty(default='*.glb;*.gltf;*.fbx;*.obj;*.blend', options={'HIDDEN'})
    def invoke(self, c, e): c.window_manager.fileselect_add(self); return {'RUNNING_MODAL'}
    def execute(self, c):
        imp = importador()
        try: novos = imp.abrir(self.filepath)
        except (imp.Erro, RuntimeError) as e: self.report({'ERROR'}, str(e)); return {'CANCELLED'}
        for o in c.selected_objects: o.select_set(False)
        for o in novos: o.select_set(True)
        c.view_layer.objects.active = next(o for o in novos if o.type == 'MESH'); self.report({'INFO'}, 'Ponha a peca no lugar e clique em Guardar'); return {'FINISHED'}
class FRAND_OT_guardar_peca(bpy.types.Operator):
    bl_idname = 'frand.guardar_peca'; bl_label = 'Guardar como peca'; bl_description = 'Guarda as malhas selecionadas como uma peca do personagem'
    def execute(self, c):
        imp, sc = importador(), c.scene; meus = {'Corpo', 'Personagem', 'Rosto', 'Medidas', 'Esqueleto'}
        objs = [o for o in c.selected_objects if o.type == 'MESH' and o.name not in meus and 'slot' not in o]
        if not objs: self.report({'ERROR'}, 'Selecione as malhas da peca'); return {'CANCELLED'}
        if c.mode != 'OBJECT': bpy.ops.object.mode_set(mode='OBJECT')
        try: av = imp.guardar(objs, sc.frand_imp_parte, nome_da_peca(sc.frand_imp_nome), sc.frand_imp_nome, sc.frand_imp_osso.strip() or None, None, sc.frand_imp_esconde, sc.frand_imp_troca, balanca={'SOZINHO': None, 'NAO': False, 'BAIXO': sc.frand_imp_solto}[sc.frand_imp_balanca])
        except imp.Erro as e: self.report({'ERROR'}, str(e)); return {'CANCELLED'}
        for a in av: self.report({'WARNING'}, a)
        self.report({'INFO'}, 'Guardada. Agora rode blender/atualizar.sh'); return {'FINISHED'}
class FRAND_OT_exportar_frand(bpy.types.Operator):
    bl_idname = 'frand.exportar_frand'; bl_label = 'Exportar .frand'; bl_description = 'Guarda as malhas selecionadas num arquivo .frand, pronto para importar no app sem o Blender. Leva uns 10 segundos'
    filepath: bpy.props.StringProperty(subtype='FILE_PATH'); filter_glob: bpy.props.StringProperty(default='*.frand', options={'HIDDEN'})
    def invoke(self, c, e): self.filepath = (nome_da_peca(c.scene.frand_imp_nome) or 'peca') + '.frand'; c.window_manager.fileselect_add(self); return {'RUNNING_MODAL'}
    def execute(self, c):
        import tempfile, shutil
        importador(); import frand; sc = c.scene; meus = {'Corpo', 'Personagem', 'Rosto', 'Medidas', 'Esqueleto'}
        objs = [o for o in c.selected_objects if o.type == 'MESH' and o.name not in meus and 'slot' not in o]
        if not objs: self.report({'ERROR'}, 'Selecione as malhas da peca'); return {'CANCELLED'}
        if c.mode != 'OBJECT': bpy.ops.object.mode_set(mode='OBJECT')
        ficha = dict(nome=sc.frand_imp_nome.strip(), slot=sc.frand_imp_parte, feita_para=next(k for k, j in frand.tipos().items() if j.get('modelo') == corpo_atual()), mostra_pele=not sc.frand_imp_esconde)
        if sc.frand_imp_osso.strip(): ficha['prende'] = sc.frand_imp_osso.strip()
        if sc.frand_imp_balanca != 'SOZINHO': ficha['balanca'] = False if sc.frand_imp_balanca == 'NAO' else {'parte_de_baixo': round(sc.frand_imp_solto, 3)}
        saida = bpy.path.ensure_ext(bpy.path.abspath(self.filepath), '.frand'); tmp = tempfile.mkdtemp(); sel, at = list(c.selected_objects), c.view_layer.objects.active
        try: orig = os.path.join(tmp, 'original.glb'); modelo = os.path.join(tmp, 'modelo.blend'); bpy.data.libraries.write(modelo, set(objs), path_remap='ABSOLUTE', fake_user=True); frand.grava_original(objs, orig); avisos, _ = frand.empacotar(modelo, orig, ficha, saida)
        except frand.Erro as e: self.report({'ERROR'}, str(e)); return {'CANCELLED'}
        finally:
            shutil.rmtree(tmp, ignore_errors=True)
            for o in bpy.data.objects: o.select_set(o in sel)
            c.view_layer.objects.active = at
        for a in avisos: self.report({'WARNING'}, a)
        self.report({'INFO'}, f'Pronto: {saida}'); return {'FINISHED'}
def nome_da_peca(t): return importador().limpo(t).replace('-', '_')
# ---------- o painel se monta sozinho com o que cada parte e cada peca tem ----------
def rna_lado(b): return 'frand_lado_' + b.replace('-', '_')
def lado_da_tela(b):      # None = os dois lados juntos
    x = getattr(bpy.context.scene, rna_lado(b), 'DOIS') if info()[b]['lados'] else 'DOIS'; return None if x == 'DOIS' else x
def mexe(b): return [s for s in slots(b) if not lado_da_tela(b) or s.endswith('_' + lado_da_tela(b))]
def desenha_parte(l, sc, b):
    p = info()[b]; bx = l.box(); rw = bx.row(); rw.label(text=p['nome'])
    if p['lados']: bx.row(align=True).prop(sc, rna_lado(b), expand=True)
    s = mexe(b)[0]; at = peca(s); g = bx.grid_flow(columns=2, align=True, even_columns=True)
    for v in (['nenhuma'] if p['roupa'] else []) + variantes(b): op = g.operator('frand.trocar', text=nome_de(b, v), depress=at == v); op.base = b; op.variante = v
    cs = campos(b, at)
    if not cs or at not in p['variantes']: return
    col = bx.column(align=True); grupo = []
    for d in cs:
        if d['grupo'] != grupo: grupo = d['grupo']; col.label(text=' > '.join(grupo))
        rw = col.row(align=True); k = d['id']
        if d['tipo'] == 'cor_opcional': rw.prop(sc, rna(s, k) + '_liga', text=d['nome']); q = rw.row(); q.enabled = getattr(sc, rna(s, k) + '_liga'); q.prop(sc, rna(s, k), text='')
        else: rw.prop(sc, rna(s, k), text=d['nome'] + (' (so no jogo)' if d['canal'] == 'movimento' else ''), slider=d['tipo'] == 'numero')
    bx.operator('frand.props', icon='LOOP_BACK').base = b
class FRAND_PT_pecas(bpy.types.Panel):
    bl_label = 'Pecas'; bl_space_type = 'VIEW_3D'; bl_region_type = 'UI'; bl_category = 'Pecas'
    def draw(self, c):
        l = self.layout
        bx = l.box(); bx.label(text='Ficha do personagem'); r = bx.row(align=True); n = nome_limpo(c.scene.frand_nome); fs = fichas()
        r.prop(c.scene, 'frand_nome', text=''); r.operator('frand.salvar', text='Salvar por cima' if n in fs else 'Salvar', icon='FILE_TICK')
        g = bx.grid_flow(columns=2, align=True, even_columns=True)
        for f in fs: g.operator('frand.carregar', text=f, icon='USER').nome = f
        l.prop(c.scene, 'frand_pele', text='Cor da pele')
        r = l.row(align=True)
        o = r.operator('frand.cor', text='Cor por parte'); o.partes = True
        o = r.operator('frand.cor', text='Pele'); o.partes = False
        r = l.row(align=True)
        o = r.operator('frand.separar', text='Separar'); o.sim = True
        o = r.operator('frand.separar', text='Encaixar'); o.sim = False
        bx = l.box(); bx.label(text='Tocar animacao'); atual = c.scene.get('anim', 'tudo')
        g = bx.grid_flow(columns=2, align=True, even_columns=True)
        for m, tx in (('piscar', 'So piscar'), ('boca', 'So falar'), ('rosto', 'Piscar e falar'), ('corpo', 'So corpo'), ('tudo', 'Tudo')):
            g.operator('frand.animar', text=tx, icon='PLAY', depress=atual == m).modo = m
        bx.operator('frand.animar', text='Parar', icon='PAUSE', depress=atual == 'parado').modo = 'parado'
        r = bpy.data.objects.get('Rosto')
        if r:
            bx = l.box(); bx.label(text='Expressao'); ex = expressoes(); at = rosto_atual()
            g = bx.grid_flow(columns=3, align=True, even_columns=True)
            for n, p in ex['prontas'].items(): g.operator('frand.expressar', text=n, depress=p == at).nome = n
            bx = l.box(); bx.label(text='Mexer no rosto (piscar e fala: so se nao estiver tocando)')
            for g_ in ('piscar', 'boca', 'olhar', 'olho', 'sobr'):
                col = bx.column(align=True)
                for k in ex['controles']:
                    if k.startswith(g_): rw = col.row(); rw.enabled = da_expressao(k) or g_ not in ativos(); rw.prop(r, f'["{k}"]', text=k.replace('_', ' '), slider=True)
        m = bpy.data.objects.get('Medidas')
        if m:
            bx = l.box(); bx.label(text='Corpo')
            for nome, ks in GRUPOS_CORPO:
                col = bx.column(align=True); col.label(text=nome)
                for k in ks: col.prop(m, f'["{k}"]', text=NOMES_CORPO.get(k, k), slider=True)
            bx.operator('frand.medir', icon='LOOP_BACK')
        bx = l.box(); bx.label(text='Importar peca', icon='IMPORT'); sc = c.scene
        bx.operator('frand.abrir_modelo', icon='FILE_FOLDER'); col = bx.column(align=True)
        for k in ('parte', 'nome', 'osso', 'esconde', 'troca', 'balanca') + (('solto',) if sc.frand_imp_balanca == 'BAIXO' else ()): col.prop(sc, 'frand_imp_' + k)
        bx.operator('frand.exportar_frand', icon='EXPORT'); bx.operator('frand.guardar_peca', icon='FILE_TICK')
        for tx in ('Guardar como peca: depois, rode blender/atualizar.sh', 'Esta cena e refeita: guarde o modelo', 'original em outro arquivo'): bx.label(text=tx)
        for aba in dict.fromkeys(p['aba'] for p in info().values()):
            l.label(text=aba)
            if any(b in pr for b in info() if info()[b]['aba'] == aba for pr in penteados().values()):
                bx = l.box(); bx.label(text='Penteados prontos', icon='STRANDS'); g = bx.grid_flow(columns=3, align=True, even_columns=True)
                for n, pr in penteados().items(): g.operator('frand.pentear', text=n, depress=all(vestida(b) == v for b, v in pr.items())).nome = n
            for b, p in info().items():
                if p['aba'] == aba: desenha_parte(l, c.scene, b)
CLASSES = (FRAND_OT_abrir_modelo, FRAND_OT_guardar_peca, FRAND_OT_exportar_frand, FRAND_OT_props, FRAND_OT_expressar, FRAND_OT_pentear, FRAND_OT_salvar, FRAND_OT_carregar, FRAND_OT_trocar, FRAND_OT_cor, FRAND_OT_separar, FRAND_OT_animar, FRAND_OT_medir, FRAND_PT_pecas)
def ao_mudar(slot, k):      # o Blender so aceita funcao de 2 argumentos e que nao devolve nada
    def f(sc, c):
        if TRAVA[0]: return
        b = base(slot); v = valor(slot, k)
        for s in mexe(b):
            if s != slot and slot in mexe(b): por_valor(s, k, v)
        d = todos_campos(b)[k]; pintar()
        if d['tipo'] == 'cor_opcional' and not d.get('segue'): montar()      # o pedaco aparece ou some
    return f
def register():
    S, P = bpy.types.Scene, bpy.props
    for b, p in info().items():
        if p['lados']: setattr(S, rna_lado(b), P.EnumProperty(name='Lado', items=[('DOIS', 'Os dois', ''), ('E', 'Esquerdo', 'Lado esquerdo do personagem'), ('D', 'Direito', 'Lado direito do personagem')]))
        for s in slots(b):
            for k, d in todos_campos(b).items():
                if d['tipo'] == 'numero': setattr(S, rna(s, k), P.FloatProperty(name=d['nome'], min=d['min'], max=d['max'], default=d['padrao'], update=ao_mudar(s, k)))
                elif d['tipo'] == 'desenho': setattr(S, rna(s, k), P.EnumProperty(name=d['nome'], items=[(x, x.replace('_', ' '), '') for x in d['opcoes']], default=d['padrao'], update=ao_mudar(s, k)))
                else: setattr(S, rna(s, k), P.FloatVectorProperty(name=d['nome'], subtype='COLOR', min=0, max=1, default=de_hexa(d['padrao'] or d['liga']), update=ao_mudar(s, k)))
                if d['tipo'] == 'cor_opcional': setattr(S, rna(s, k) + '_liga', P.BoolProperty(name=d['nome'], default=d['padrao'] is not None, update=ao_mudar(s, k)))
    S.frand_imp_parte = P.EnumProperty(name='Parte', items=[(b, p['nome'], '') for b, p in importador().partes_do_projeto().items() if b not in ('olho', 'boca', 'sobrancelha')])
    S.frand_imp_nome = P.StringProperty(name='Nome', description='Nome da peca'); S.frand_imp_osso = P.StringProperty(name='Osso', description='Vazio: o normal da parte. "corpo": veste o corpo. Ou um osso: Head, Spine2, LeftHand')
    S.frand_imp_esconde = P.BoolProperty(name='Esconder a pele de baixo', default=True, description='Desligue em saia larga ou roupa transparente'); S.frand_imp_troca = P.BoolProperty(name='Trocar, se ja existir')
    S.frand_imp_balanca = P.EnumProperty(name='Balanco', items=[('SOZINHO', 'Decide sozinho', 'Cabelo que cai e saia balancam. Grupo de vertices "balanca" na malha manda em tudo'), ('NAO', 'Nao balanca', ''), ('BAIXO', 'Parte de baixo', 'Escolha quanto da altura fica solto')])
    S.frand_imp_solto = P.FloatProperty(name='Quanto solta', min=.05, max=1, default=.8, subtype='FACTOR')
    bpy.types.Scene.frand_nome = bpy.props.StringProperty(name='Nome', description='Nome da ficha')
    bpy.types.Scene.frand_pele = bpy.props.FloatVectorProperty(name='Cor da pele', subtype='COLOR', min=0, max=1, default=PELE_PADRAO, update=mudou_pele)
    for k in CLASSES:
        try: bpy.utils.unregister_class(getattr(bpy.types, k.__name__))
        except Exception: pass
        bpy.utils.register_class(k)
if __name__ in ('__main__', 'painel_pecas') or __name__.startswith('painel_pecas'): register()
