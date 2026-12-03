"""Ossos de mola (spring bones) das roupas soltas. Nascem aqui; o balanco e calculado ao vivo no motor (bevy_teste/src/mola.rs).

Cada corrente desce da parte presa ao corpo ate a barra. Cada junta tem um lugar de repouso: a mistura dos ossos do corpo em "segue".
No Blender a junta fica sempre no repouso (restricao Armature). No motor ela tenta voltar para la, com atraso."""
import bpy, json
from medidas import ESCALA

def preparar(arm, molas, colisores):
    """molas: {peca: dict(freq, amortece, cone, correntes=[[dict(osso, pos, segue, raio)]])}. raio: grossura da mecha ali, para o braco encostar por fora. Chamar depois de medidas.preparar."""
    inv = arm.matrix_world.inverted(); forma = lambda n: n + '_forma' if n + '_forma' in ESCALA else n
    juntas = [(j, c[k + 1] if k + 1 < len(c) else None, c[k - 1]) for m in molas.values() for c in m['correntes'] for k, j in enumerate(c)]
    for ob in bpy.data.objects: ob.select_set(False)
    bpy.context.view_layer.objects.active = arm; arm.select_set(True)
    bpy.ops.object.mode_set(mode='EDIT'); eb = arm.data.edit_bones
    for j, prox, ant in juntas:
        b = eb.new(j['osso']); b.head = inv @ j['pos']; d = (prox['pos'] - j['pos']) if prox else (j['pos'] - ant['pos']) * .3
        b.tail = inv @ (j['pos'] + d); b.parent = None      # sem pai: com a raiz de pai, a escala dela entraria duas vezes
    bpy.ops.object.mode_set(mode='OBJECT')
    for j, _, _ in juntas:
        c = arm.pose.bones[j['osso']].constraints.new('ARMATURE')
        for n, w in j['segue'].items():
            t = c.targets.new(); t.target = arm; t.subtarget = forma(n); t.weight = w
    arm['molas'] = json.dumps({n: {**{k: v for k, v in m.items() if k != 'correntes'},
        'correntes': [[dict(osso=j['osso'], raio=round(j.get('raio', .004), 4), segue={forma(n_): round(w, 5) for n_, w in j['segue'].items()}) for j in c] for c in m['correntes']]} for n, m in molas.items()})
    arm['colisores'] = json.dumps(colisores)

def tabela(arm): return dict(molas=json.loads(arm['molas']), colisores=json.loads(arm['colisores']))
