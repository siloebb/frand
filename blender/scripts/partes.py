"""Le blender/partes/*.json: um arquivo por parte do corpo, roupa ou cabelo. Nao depende do Blender.

Cada arquivo diz como a parte aparece no painel (nome, aba, ordem, lados), as pecas que existem ("variantes") e o que da para mudar ("campos").
Um campo e:
  um controle    {"nome", "tipo", "padrao", ...}     tipo: cor, cor_opcional (pode ficar desligada) ou numero (com min e max)
  um grupo       {"nome", "campos": {...}}           grupos dentro de grupos, quantos quiser: olho > iris > cor
  um padrao      "movimento"                         copia de _padroes.json; {"usa": "movimento", "padrao": 2} copia e muda so o que quiser
Os campos da parte valem para todas as pecas dela. A peca pode ter "campos" proprios: somam, mudam os da parte, ou tiram (null).
  material  o que o campo pinta (mais de um: separe com virgula). "tecido" = a cor principal da roupa ou do cabelo
  canal     cor (normal), cima e baixo (degrade), brilho ou movimento
  segue     desligada, copia outra cor: "cabelo-base.cor", ".cor" (da mesma parte) ou "pele". Sem "segue", o pedaco some quando desligado
Campo que a peca nao tem como usar (sem aquele material, sem mola) nao aparece."""
import json, os
TIPOS, CANAIS = ('cor', 'cor_opcional', 'numero'), ('cor', 'cima', 'baixo', 'brilho', 'movimento')
def carregar(pasta):
    def le(f):
        with open(os.path.join(pasta, f), encoding='utf-8') as a: return json.load(a)
    ps = {f[:-5]: le(f) for f in sorted(os.listdir(pasta)) if f.endswith('.json') and not f.startswith('_')}
    for b, p in ps.items(): assert '_' not in b and '.' not in b, f'nome de parte sem _ nem ponto: {b}'; assert p['padrao'] == 'nenhuma' or p['padrao'] in p['variantes'], b
    return le('_padroes.json'), dict(sorted(ps.items(), key=lambda x: x[1]['ordem']))
def junta(a, b):
    """b por cima de a; null tira."""
    if not isinstance(a, dict) or not isinstance(b, dict): return b
    r = dict(a)
    for k, v in b.items():
        if v is None and isinstance(a.get(k), dict): r.pop(k)
        else: r[k] = junta(a[k], v) if k in a else v
    return r
def abre(c, padroes):      # troca os "usa" pelo padrao
    r = {}
    for k, x in c.items():
        if isinstance(x, str): x = {'usa': x}
        if x is None: r[k] = None; continue
        if 'usa' in x: x = {**padroes['campos'][x['usa']], **{q: v for q, v in x.items() if q != 'usa'}}
        if 'campos' in x: x = {**x, 'campos': abre(x['campos'], padroes)}
        r[k] = x
    return r
def campos(padroes, parte, variante=None, tem=lambda d: True):
    """Lista achatada: [{id: 'iris.cima', grupo: ['Iris'], nome, tipo, ...}]. tem(campo) diz se a peca consegue usar."""
    c = abre(parte.get('campos', {}), padroes)
    if variante: c = junta(c, abre(parte['variantes'][variante].get('campos', {}), padroes))
    r = []
    def anda(cs, ids, gs):
        for k, x in cs.items():
            if x is None: continue
            assert '.' not in k and (ids or k != 'peca'), f'nome reservado: {k}'      # "peca" e o nome da peca na ficha
            if 'campos' in x: anda(x['campos'], ids + [k], gs + [x['nome']]); continue
            d = dict(x, id='.'.join(ids + [k]), grupo=gs); d.setdefault('canal', 'cor'); assert d['tipo'] in TIPOS and d['canal'] in CANAIS, d
            if tem(d): r.append(d)
    anda(c, [], []); assert len({d['id'] for d in r}) == len(r); return r
def materiais(d): return [m for m in d.get('material', '').split(',') if m]
