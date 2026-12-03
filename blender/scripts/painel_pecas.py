"""Painel lateral (tecla N, aba "Pecas") para trocar partes, cores e separar as pecas."""
import bpy, bmesh, json, os
from mathutils import Vector
PELE_PADRAO = (.90, .50, .32)
CABELO = ['cabelo-base', 'cabelo-frente', 'cabelo-lados', 'cabelo-tras']
ROUPAS = CABELO + ['sobrancelha', 'camisa', 'calca', 'calcado', 'luva']
ORDEM = ['nariz', 'olho', 'boca', 'orelha', 'mao', 'pe']
def pecas(base=None): return [o for o in bpy.data.objects if 'slot' in o and (base is None or o['slot'].split('_')[0] == base)]
def variantes(base):
    v = []
    for o in pecas(base):
        if o['variante'] not in v: v.append(o['variante'])
    return sorted(v, key=lambda n: (n not in ('padrao', 'liso', 'lisa'), n))
def roupas(base=None): return [o for o in bpy.data.objects if 'roupa' in o and (base is None or o['roupa'] == base)]
def variantes_roupa(base): return sorted({o['variante'] for o in roupas(base)})
def vestida(base): return next((o['variante'] for o in roupas(base) if o.get('ativa')), 'nenhuma')
def vestir(base, variante, remontar=True):
    for o in roupas(base): o['ativa'] = o['variante'] == variante
    if remontar: montar()
def grupo(b): return 'cabelo' if b in CABELO else b      # o cabelo todo tem um seletor de cor so
def penteados(): return json.loads(bpy.context.scene.get('penteados', '{}'))
def pentear(nome):
    for b, v in penteados()[nome].items(): vestir(b, v, False)
    montar()
def despir():
    for o in roupas(): o['ativa'] = False
    montar()
def mascara():      # numero com as roupas vestidas, para comparar com o mapa "cobre" do corpo
    return sum(1 << i for i, n in enumerate(bpy.context.scene.get('mascara', '').split(',')) if n and bpy.data.objects[n].get('ativa'))
def coberto(): return {c for o in roupas() if o.get('ativa') for c in o['cobre'].split(',') if c}      # pele que fica escondida sob a roupa
def cor_roupa(base, cor=None):
    m = bpy.data.materials['tecido_' + base]
    if cor is not None:
        m.diffuse_color = (*cor, 1)
        for n in (m.node_tree.nodes if m.node_tree else []):
            if n.type == 'BSDF_PRINCIPLED': n.inputs['Base Color'].default_value = (*cor, 1)
    if cor is not None: pintar_props(base)      # a segunda cor pode estar seguindo esta
    return tuple(m.diffuse_color[:3])
# ---------- propriedades: cores e numeros que cada parte deixa mudar (blender/propriedades.json) ----------
def propriedades(): return json.loads(bpy.context.scene.get('propriedades', '{}'))
def rna(b, k): return f'frand_p_{b}_{k}'
def prop(b, k):
    """Valor atual: cor (linear), numero, ou None quando a cor opcional esta desligada."""
    sc, d = bpy.context.scene, propriedades()[b][k]
    if d['tipo'] == 'numero': return round(getattr(sc, rna(b, k)), 3)
    if d['tipo'] == 'cor_opcional' and not getattr(sc, rna(b, k) + '_liga'): return None
    return tuple(getattr(sc, rna(b, k)))
def por_prop(b, k, v):
    sc, d = bpy.context.scene, propriedades()[b][k]
    if d['tipo'] == 'cor_opcional': setattr(sc, rna(b, k) + '_liga', v is not None)
    if d['tipo'] == 'numero': setattr(sc, rna(b, k), float(v))
    else: setattr(sc, rna(b, k), v if v is not None else de_hexa(d['liga']))
def prop_padrao(d): return d['padrao'] if d['tipo'] == 'numero' or d['padrao'] is None else de_hexa(d['padrao'])
def pintar_props(quem=None):
    for b, ps in propriedades().items():
        if quem and b != quem: continue
        rampas = {}
        for k, d in ps.items():
            v = prop(b, k); canal = d.get('canal', 'cor')
            if canal == 'movimento': continue      # o balanco e do motor
            if v is None: v = tuple(bpy.data.materials[d['segue']].diffuse_color[:3])
            for nm in d['material'].split(','):
                m = bpy.data.materials[nm]; nos = [n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED'] if m.node_tree else []
                if canal in ('cima', 'baixo'): rampas.setdefault(nm, {})[canal] = v
                elif canal == 'brilho':
                    for n in nos:
                        n.inputs['Emission Strength'].default_value = v
                        if not n.inputs['Emission Color'].is_linked: n.inputs['Emission Color'].default_value = m.diffuse_color
                else:
                    m.diffuse_color = (*v, 1)
                    for n in nos:
                        n.inputs['Base Color'].default_value = (*v, 1)
                        if not n.inputs['Emission Color'].is_linked: n.inputs['Emission Color'].default_value = (*v, 1)
        for nm, r in rampas.items():      # degrade: a mesma conta esta no Bevy (propriedade.rs)
            a, z = [srgb(x) for x in r['baixo']], [srgb(x) for x in r['cima']]; px = []
            for y in range(64):
                t = min(max(((y + .5) / 64 - .15) / .7, 0), 1); t = t * t * (3 - 2 * t); px += [*(a[i] + (z[i] - a[i]) * t for i in range(3)), 1.0] * 4
            im = bpy.data.images['rampa_' + nm]; im.pixels = px; im.update(); im.pack(); bpy.data.materials[nm].diffuse_color = (*((x + y) / 2 for x, y in zip(r['baixo'], r['cima'])), 1)
def escreve_props():      # so o que nao esta de fabrica
    j = {}
    for b, ps in propriedades().items():
        for k, d in ps.items():
            v, p = prop(b, k), prop_padrao(d); x, y = (hexa(v), hexa(p)) if isinstance(v, tuple) and isinstance(p, tuple) else (v, p)
            if x != y: j.setdefault(b, {})[k] = hexa(v) if isinstance(v, tuple) else v
    return j
def le_props(j, avisos):
    defs = propriedades(); avisos += [f"propriedade '{b}.{k}' nao existe" for b, x in j.items() for k in (x if isinstance(x, dict) else [''])  if k not in defs.get(b, {})]
    for b, ps in defs.items():
        for k, d in ps.items():
            v = prop_padrao(d); x = j[b].get(k) if isinstance(j.get(b), dict) else None
            if x is not None:
                if d['tipo'] == 'numero':
                    if isinstance(x, bool) or not isinstance(x, (int, float)): avisos.append(f'{b}.{k} com erro')
                    else:
                        if not d['min'] <= x <= d['max']: avisos.append(f'{b}.{k} fora da faixa')
                        v = min(max(x, d['min']), d['max'])
                else:
                    try: v = de_hexa(x)
                    except ValueError: avisos.append(f'{b}.{k} com erro')
            por_prop(b, k, v)
def montar():
    """Cola o corpo e as pecas ativas numa malha so ("Personagem"), soldando as bordas.
    Sem isso o Blender recalcula a luz de cada peca sozinha e a emenda aparece ao dobrar."""
    corpo = bpy.data.objects['Corpo']; some = coberto(); partes = [corpo] + [o for o in pecas() if o.get('ativa') and o['slot'].split('_')[0] not in some]
    indice, nor, mats, chaves = {}, [], [], {}
    bm = bmesh.new(); dl = bm.verts.layers.deform.verify(); uvl = bm.loops.layers.uv.new('UVMap'); vs = []
    for o in partes:
        me = o.data; n = [Vector() for _ in me.vertices]; mapa = []
        cob, msc = me.uv_layers.get('cobre'), mascara()
        fica = [p for p in me.polygons if me.materials[p.material_index].name.replace('parte_', '') not in some and not (cob and int(cob.data[p.loop_start].uv[0]) & msc)]; usa = {i for p in fica for i in p.vertices}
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
                base = me.shape_keys.key_blocks[0].data
                chaves.setdefault(kb.name, {}).update({mapa[i]: d.co.copy() for i, d in enumerate(kb.data) if mapa[i] is not None and (d.co - base[i].co).length > 1e-7})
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
def trocar(base, variante):
    for o in pecas(base): o['ativa'] = o['variante'] == variante
    montar()
def colorir(por_parte):
    bpy.context.scene['por_parte'] = bool(por_parte)
    PELE = bpy.context.scene.get('pele', PELE_PADRAO)
    for m in bpy.data.materials:
        if 'cor_parte' in m:
            c = (*(m['cor_parte'] if por_parte else PELE), 1); m.diffuse_color = c
            for n in (m.node_tree.nodes if m.node_tree else []):
                if n.type == 'BSDF_PRINCIPLED': n.inputs['Base Color'].default_value = c
DIR = {'nariz': (0, -.16, 0), 'olho': (.05, -.12, .05), 'boca': (0, -.16, -.05), 'orelha': (.12, 0, 0), 'mao': (.10, 0, -.08), 'pe': (.05, 0, -.14)}
def separar(sim):
    bpy.context.scene['separado'] = sim; mostrar()
    for o in pecas():
        b, _, lado = o['slot'].partition('_'); d = Vector(DIR[b]); d.x *= -1 if lado == 'D' else 1
        o.location = d if sim else (0, 0, 0)
# ---------- ficha: o personagem num arquivo (o Bevy le e escreve o mesmo formato, ver ficha.rs) ----------
def corpo_atual(): return bpy.context.scene.get('corpo', 'masculino')
PECAS_PADRAO = dict(nariz='anime', olho='anime', boca='neutra', orelha='padrao', mao='padrao', pe='padrao')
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
    j = dict(versao=1, corpo=corpo_atual(), pele=hexa(cor),
             pecas={b: next(o['variante'] for o in pecas(b) if o.get('ativa')) for b in ORDEM},
             roupas={b: dict(peca=vestida(b), cor=hexa(cor_roupa(b))) for b in ROUPAS if roupas(b)},
             rosto=rosto_atual(), propriedades=escreve_props(), medidas={k: round(m[k], 3) for k in do_corpo if abs(m[k] - 1) > .0005})
    return json.dumps(j, indent=2, sort_keys=True, ensure_ascii=False) + '\n'
def le_ficha(txt):
    """Aplica a ficha. O que faltar fica no padrao; o que nao existir e ignorado e volta na lista de avisos."""
    try: j = json.loads(txt)
    except ValueError as e: raise ValueError(f'arquivo com erro: {e}')
    if not isinstance(j, dict) or j.get('versao') != 1: raise ValueError('versao desconhecida')
    c_ = j.get('corpo', 'masculino')
    if c_ != corpo_atual(): raise ValueError(f"esta ficha usa o corpo '{c_}'; esta cena e do corpo '{corpo_atual()}'")
    avisos, quer, med = [], j.get('pecas', {}), j.get('medidas', {})
    avisos += [f"encaixe '{k}' nao existe" for k in quer if k not in ORDEM]
    for b in ORDEM:
        v = quer.get(b, PECAS_PADRAO[b])
        if v not in variantes(b): avisos.append(f"{b} '{v}' nao existe"); v = PECAS_PADRAO[b]
        for o in pecas(b): o['ativa'] = o['variante'] == v
    valor, do_corpo = {}, [k for _, ks in GRUPOS_CORPO for k in ks]
    for k, x in med.items():
        if k not in do_corpo or isinstance(x, bool) or not isinstance(x, (int, float)): avisos.append(f"medida '{k}' nao vale"); continue
        a, z = faixa(k)
        if not a - 1e-6 <= x <= z + 1e-6: avisos.append(f'{k} fora da faixa')
        valor[k] = min(max(x, a), z)
    cor = PELE_PADRAO
    if 'pele' in j:
        try: cor = de_hexa(j['pele'])
        except ValueError: avisos.append('cor da pele com erro')
    rp = j.get('roupas', {}); avisos += [f"roupa '{k}' nao existe" for k in rp if k not in ROUPAS]
    for b in ROUPAS:
        if not roupas(b): continue
        padrao, f = roupas(b)[0]['padrao'], rp.get(b, {}); v = f.get('peca', padrao)
        if v != 'nenhuma' and v not in variantes_roupa(b): avisos.append(f"{b} '{v}' nao existe"); v = padrao
        vestir(b, v, False); cr = tuple(bpy.data.materials['tecido_' + b]['cor_padrao'])
        if 'cor' in f:
            try: cr = de_hexa(f['cor'])
            except ValueError: avisos.append(f'cor de {b} com erro')
        cor_roupa(b, cr)
        # mexer no seletor do cabelo pinta as quatro partes: so a primeira mexe nele; as outras se pintam depois
        if b == CABELO[0] or grupo(b) == b: setattr(bpy.context.scene, 'frand_cor_' + grupo(b), cr)
    cara = {}
    for k, x in j.get('rosto', {}).items():
        if k not in controles() or not da_expressao(k) or isinstance(x, bool) or not isinstance(x, (int, float)): avisos.append(f"rosto '{k}' nao vale"); continue
        if not 0 <= x <= 1: avisos.append(f'{k} fora da faixa')
        cara[k] = min(max(x, 0), 1)
    expressar(cara); le_props(j.get('propriedades', {}), avisos); sc = bpy.context.scene; pp_ = sc.get('por_parte', False)
    if hasattr(sc, 'frand_pele'): sc.frand_pele = cor       # o quadradinho de cor do painel acompanha
    sc['pele'] = cor; montar(); medir(**valor); colorir(pp_); return avisos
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
    def execute(self, c): trocar(self.base, self.variante); return {'FINISHED'}
class FRAND_OT_vestir(bpy.types.Operator):
    bl_idname = 'frand.vestir'; bl_label = 'Vestir'; bl_options = {'REGISTER', 'UNDO'}
    base: bpy.props.StringProperty(); variante: bpy.props.StringProperty()
    def execute(self, c): vestir(self.base, self.variante); return {'FINISHED'}
class FRAND_OT_pentear(bpy.types.Operator):
    bl_idname = 'frand.pentear'; bl_label = 'Penteado pronto'; bl_options = {'REGISTER', 'UNDO'}
    nome: bpy.props.StringProperty()
    def execute(self, c): pentear(self.nome); return {'FINISHED'}
class FRAND_OT_expressar(bpy.types.Operator):
    bl_idname = 'frand.expressar'; bl_label = 'Expressao pronta'; bl_options = {'REGISTER', 'UNDO'}
    nome: bpy.props.StringProperty()
    def execute(self, c): expressar(expressoes()['prontas'][self.nome]); return {'FINISHED'}
class FRAND_OT_cor_igual(bpy.types.Operator):
    bl_idname = 'frand.cor_igual'; bl_label = 'Cor do cabelo'; bl_options = {'REGISTER', 'UNDO'}
    def execute(self, c): c.scene.frand_cor_sobrancelha = cor_roupa(CABELO[0]); return {'FINISHED'}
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
        for k, d in propriedades()[self.base].items(): por_prop(self.base, k, prop_padrao(d))
        return {'FINISHED'}
def desenha_props(bx, sc, b):
    ps = propriedades().get(b)
    if not ps: return
    col = bx.column(align=True)
    for k, d in ps.items():
        rw = col.row(align=True)
        if d['tipo'] == 'cor_opcional':
            rw.prop(sc, rna(b, k) + '_liga', text=d['nome']); s = rw.row(); s.enabled = getattr(sc, rna(b, k) + '_liga'); s.prop(sc, rna(b, k), text='')
        else: rw.prop(sc, rna(b, k), text=d['nome'] + (' (so no jogo)' if d.get('canal') == 'movimento' else ''), slider=d['tipo'] == 'numero')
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
        for b in ROUPAS:
            if not roupas(b): continue
            if b == CABELO[0]:
                bx = l.box(); rw = bx.row(); rw.label(text='Cabelo', icon='STRANDS'); rw.prop(c.scene, 'frand_cor_cabelo', text='')
                g = bx.grid_flow(columns=3, align=True, even_columns=True); veste = {x: vestida(x) for x in CABELO}
                for n, p in penteados().items(): g.operator('frand.pentear', text=n, depress=p == veste).nome = n
                desenha_props(bx, c.scene, 'cabelo')
            if b in CABELO: bx.label(text=b.split('-')[1])
            elif b == 'sobrancelha': bx = l.box(); rw = bx.row(); rw.label(text='Sobrancelha'); rw.prop(c.scene, 'frand_cor_' + b, text=''); bx.operator('frand.cor_igual', icon='STRANDS')
            else: bx = l.box(); rw = bx.row(); rw.label(text='Roupa: ' + b, icon='MATCLOTH'); rw.prop(c.scene, 'frand_cor_' + b, text='')
            g = bx.grid_flow(columns=2, align=True, even_columns=True); at = vestida(b)
            for v in ['nenhuma'] + variantes_roupa(b):
                op = g.operator('frand.vestir', text=v.replace('_', ' '), depress=at == v); op.base = b; op.variante = v
            desenha_props(bx, c.scene, b)
        for b in ORDEM:
            bx = l.box(); bx.label(text=b.capitalize())
            g = bx.grid_flow(columns=2, align=True, even_columns=True)
            for v in variantes(b):
                at = any(o['variante'] == v and o.get('ativa') for o in pecas(b))
                op = g.operator('frand.trocar', text=v.replace('_', ' '), depress=at); op.base = b; op.variante = v
            desenha_props(bx, c.scene, b)
CLASSES = (FRAND_OT_props, FRAND_OT_expressar, FRAND_OT_cor_igual, FRAND_OT_pentear, FRAND_OT_vestir, FRAND_OT_salvar, FRAND_OT_carregar, FRAND_OT_trocar, FRAND_OT_cor, FRAND_OT_separar, FRAND_OT_animar, FRAND_OT_medir, FRAND_PT_pecas)
def ao_mudar_cor(b):      # o Blender so aceita funcao de 2 argumentos e que nao devolve nada
    def muda(sc, c):
        for x in ROUPAS:
            if grupo(x) == b and roupas(x): cor_roupa(x, tuple(getattr(sc, 'frand_cor_' + b)))
    return muda
def register():
    for b in ROUPAS:
        m = bpy.data.materials.get('tecido_' + b)
        if b in CABELO[1:]: continue
        setattr(bpy.types.Scene, 'frand_cor_' + grupo(b), bpy.props.FloatVectorProperty(name='Cor', subtype='COLOR', min=0, max=1, default=tuple(m['cor_padrao']) if m else (.5, .5, .5),
            update=ao_mudar_cor(grupo(b))))
    def muda(b):
        def f(sc, c): pintar_props(b)
        return f
    for b, ps in propriedades().items():
        for k, d in ps.items():
            if d['tipo'] == 'numero': setattr(bpy.types.Scene, rna(b, k), bpy.props.FloatProperty(name=d['nome'], min=d['min'], max=d['max'], default=d['padrao'], update=muda(b)))
            else: setattr(bpy.types.Scene, rna(b, k), bpy.props.FloatVectorProperty(name=d['nome'], subtype='COLOR', min=0, max=1, default=de_hexa(d['padrao'] or d['liga']), update=muda(b)))
            if d['tipo'] == 'cor_opcional': setattr(bpy.types.Scene, rna(b, k) + '_liga', bpy.props.BoolProperty(name=d['nome'], default=d['padrao'] is not None, update=muda(b)))
    bpy.types.Scene.frand_nome = bpy.props.StringProperty(name='Nome', description='Nome da ficha')
    bpy.types.Scene.frand_pele = bpy.props.FloatVectorProperty(name='Cor da pele', subtype='COLOR', min=0, max=1, default=PELE_PADRAO, update=mudou_pele)
    for k in CLASSES:
        try: bpy.utils.unregister_class(getattr(bpy.types, k.__name__))
        except Exception: pass
        bpy.utils.register_class(k)
if __name__ in ('__main__', 'painel_pecas') or __name__.startswith('painel_pecas'): register()
