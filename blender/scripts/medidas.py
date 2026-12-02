"""Controles de corpo (altura, cabeca, bracos, pernas...), so com ossos. Vale para qualquer motor.

Como funciona
- raiz: osso novo no chao. Cuida da altura total e mantem os pes no chao quando a perna muda.
- X_forma: filho de X, sem filhos, com o peso que era de X. Engrossa/estica a pele sem entortar os ossos seguintes.
- comprimento: afasta o osso seguinte (posicao dele em relacao ao pai).
- cabeca, mao e pe: escala igual nos tres eixos, no proprio osso.
A animacao nao e alterada: ela gira os ossos; aqui so mexemos em escala e distancia.

Eixos do osso: Y = ao longo. No tronco, X = frente/tras e Z = largura.
Cada canal e a MULTIPLICACAO dos controles listados (1 = como a base)."""
import bpy
P = 'mixamorig:'
CONTROLES = {  # nome: (minimo, maximo)
    'altura': (.7, 1.3), 'cabeca': (.7, 1.4), 'pescoco': (.6, 1.6), 'ombro': (.8, 1.3), 'tronco': (.8, 1.3), 'barriga': (.75, 1.4), 'quadril': (.8, 1.3),
    'braco_comp': (.7, 1.4), 'braco_gross': (.7, 1.4), 'mao': (.7, 1.5), 'perna_comp': (.7, 1.4), 'perna_gross': (.75, 1.35), 'pe': (.75, 1.5)}
ESCALA, DESLOCA = {}, {}
def esc(osso, x=(), y=(), z=()): ESCALA[P + osso] = [list(x), list(y), list(z)]
def des(osso, x=(), y=(), z=()): DESLOCA[P + osso] = [list(x), list(y), list(z)]
t, q, o, g, b, c = ['tronco'], ['quadril'], ['ombro'], ['barriga'], ['braco_gross'], ['braco_comp']
esc('Head', *[['cabeca']] * 3); esc('Neck_forma', y=['pescoco']); des('Head', y=['pescoco'])
esc('Hips_forma', x=q, z=q)
for k in ('Spine', 'Spine1'): esc(k + '_forma', x=g, y=t, z=g)
esc('Spine2_forma', y=t, z=o); des('Spine1', y=t); des('Spine2', y=t); des('Neck', y=t)
for s in ('Left', 'Right'):
    des(s + 'Shoulder', y=t, z=o); esc(s + 'Shoulder_forma', y=o); des(s + 'Arm', *[o] * 3)
    for k in ('Arm', 'ForeArm'): esc(f'{s}{k}_forma', x=b, y=c, z=b)
    des(s + 'ForeArm', *[c] * 3); des(s + 'Hand', *[c] * 3); esc(s + 'Hand', *[['mao']] * 3)
    des(s + 'UpLeg', z=q)
    for k in ('UpLeg', 'Leg'): esc(f'{s}{k}_forma', x=['perna_gross'], y=['perna_comp'], z=['perna_gross'])
    des(s + 'Leg', *[['perna_comp']] * 3); des(s + 'Foot', *[['perna_comp']] * 3); esc(s + 'Foot', *[['pe']] * 3)
RAIZ, QUADRIL = 'raiz', P + 'Hips'

def alturas(arm):
    """Altura do quadril = fixo + perna * perna_comp + pe * pe."""
    z = lambda n: arm.data.bones[P + n].head_local.z
    coxa, tornozelo, h = (z('LeftUpLeg') + z('RightUpLeg')) / 2, (z('LeftFoot') + z('RightFoot')) / 2, z('Hips')
    return dict(total=h, fixo=h - coxa, perna=coxa - tornozelo, pe=tornozelo)
def tabela(arm):
    return dict(controles={k: dict(min=a, max=b) for k, (a, b) in CONTROLES.items()}, escala=ESCALA, desloca=DESLOCA,
                raiz=dict(osso=RAIZ, quadril=QUADRIL, **alturas(arm)))

def preparar(arm, malhas):
    """Cria raiz e ossos de forma, passa os pesos para eles e liga tudo ao objeto "Medidas". Parado, nada muda de lugar."""
    sc = bpy.context.scene; formas = [n[:-6] for n in ESCALA if n.endswith('_forma')]
    for ob in bpy.data.objects: ob.select_set(False)
    bpy.context.view_layer.objects.active = arm; arm.select_set(True)
    bpy.ops.object.mode_set(mode='EDIT'); eb = arm.data.edit_bones
    for n in DESLOCA: eb[n].use_connect = False
    r = eb.new(RAIZ); r.head = (0, 0, 0); r.tail = (0, 0, .08); r.use_deform = False
    eb[QUADRIL].parent = r
    for n in formas:
        o_ = eb[n]; f = eb.new(n + '_forma'); f.head, f.tail, f.roll = o_.head, o_.tail, o_.roll; f.length *= .5; f.parent = o_; f.use_connect = False
    bpy.ops.object.mode_set(mode='OBJECT')
    for n in formas:
        bo = arm.data.bones; bo[n].use_deform = False; dif = bo[n].matrix_local.inverted() @ bo[n + '_forma'].matrix_local
        assert max(abs(dif[i][j] - (i == j)) for i in range(4) for j in range(4)) < 1e-4, f'osso de forma torto: {n}'
    for m in malhas:
        for n in formas:
            if n in m.vertex_groups: m.vertex_groups[n].name = n + '_forma'
    m = bpy.data.objects.new('Medidas', None); sc.collection.objects.link(m); m.empty_display_size = .05; m.hide_viewport = True
    for k, (a, b) in CONTROLES.items():
        m[k] = 1.0; m.id_properties_ui(k).update(min=a, max=b, soft_min=a, soft_max=b, default=1.0)
    def liga(osso, canal, i, expr, nomes):
        d = arm.driver_add(f'pose.bones["{osso}"].{canal}', i).driver; d.type = 'SCRIPTED'
        for k in sorted(set(nomes)):
            v = d.variables.new(); v.name = k; v.type = 'SINGLE_PROP'; v.targets[0].id = m; v.targets[0].data_path = f'["{k}"]'
        d.expression = expr
    for n, eixos in ESCALA.items():
        for i, ks in enumerate(eixos):
            if ks: liga(n, 'scale', i, '*'.join(ks), ks)
    for n, eixos in DESLOCA.items():   # no Blender o deslocamento e medido nos eixos do proprio osso
        bo = arm.data.bones[n]; rel = bo.parent.matrix_local.inverted() @ bo.matrix_local; pos, inv = rel.translation, rel.to_3x3().inverted()
        for i in range(3):
            tr = [(inv[i][j] * pos[j], ks) for j, ks in enumerate(eixos) if ks and abs(inv[i][j] * pos[j]) > 1e-6]
            if tr: liga(n, 'location', i, '+'.join(f'({k:.7f})*({"*".join(ks)}-1)' for k, ks in tr), [x for _, ks in tr for x in ks])
    h = alturas(arm); f = f"({h['fixo']:.7f}+{h['perna']:.7f}*perna_comp+{h['pe']:.7f}*pe)"
    for i in range(3):
        liga(RAIZ, 'scale', i, f"altura*{f}/{h['total']:.7f}", ['altura', 'perna_comp', 'pe'])
        liga(QUADRIL, 'scale', i, f"{h['total']:.7f}/{f}", ['perna_comp', 'pe'])
