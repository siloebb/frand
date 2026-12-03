"""Monta um arquivo .frand: um zip com a peca ja ajustada a todos os corpos. Quem importa no app nao precisa do Blender.
Blender -b --factory-startup -P blender/scripts/frand.py -- modelo.glb ficha.json saida.frand     (ou pelo painel: Exportar .frand)

A ficha.json diz o que a peca e:
  {"nome": "Capa", "slot": "costas", "feita_para": "male_body"}                o minimo
  "id": "capa"                          codigo da peca; sem isso, sai do nome
  "serve_em": ["human_body"]            tipos de corpo em que ela vai
  "balanca": false | {"parte_de_baixo": 0.85}      sem isso, decide sozinho
  "prende", "cobre", "mostra_pele", "assenta", "tamanho", "gira", "move"     como as opcoes de importar_peca.py
  "campos": [{"material": "Barra", "nome": "Barra dourada", "padrao": "#E0B020"}]      muda o nome ou a cor de fabrica do campo desse material

Dentro do .frand: peca.json, original.glb, foto.png e, para cada corpo, <corpo>.glb e (se precisar) <corpo>.json."""
import bpy, json, os, re, shutil, subprocess, sys, tempfile, zipfile
AQUI = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, AQUI) if AQUI not in sys.path else None
FORMATO = 1
CHAVES = {'nome', 'id', 'slot', 'feita_para', 'serve_em', 'balanca', 'prende', 'cobre', 'mostra_pele', 'assenta', 'tamanho', 'gira', 'move', 'campos'}
class Erro(Exception): pass
def tipos():
    d = os.path.join(AQUI, '..', 'tipos_de_corpo'); r = {}
    for f in os.listdir(d):
        if f.endswith('.json'):
            with open(os.path.join(d, f), encoding='utf-8') as a: r[f[:-5]] = json.load(a)
    return r
def codigo(t):
    import importar_peca; return importar_peca.limpo(t).replace('-', '_')
def opcoes(f):
    r = ['--titulo', f['nome']]
    if f.get('prende'): r += ['--prende', f['prende']]
    if 'cobre' in f: r += ['--cobre', ','.join(f['cobre']) or 'nada']
    if f.get('mostra_pele'): r += ['--mostra-pele']
    if f.get('assenta'): r += ['--assenta']
    b = f.get('balanca')
    if b is False: r += ['--balanca', 'nao']
    elif isinstance(b, dict): r += ['--balanca', str(b['parte_de_baixo'])]
    if f.get('tamanho', 1) != 1: r += ['--escala', str(f['tamanho'])]
    for k in ('gira', 'move'):
        if k in f: r += ['--' + k, *map(str, f[k])]
    return r
def grava_original(objs, arq):
    """objs da cena em um .glb, com as imagens dentro. O grupo de vertices "balanca" vai como atributo, porque o .glb perde os grupos."""
    for o in bpy.data.objects: o.select_set(False)
    criados = []
    for o in objs:
        o.hide_set(False); o.select_set(True); g = o.vertex_groups.get('balanca')
        if g and '_balanca' not in o.data.attributes:
            a = o.data.attributes.new('_balanca', 'FLOAT', 'POINT'); criados.append(o)
            for v in o.data.vertices: a.data[v.index].value = max((x.weight for x in v.groups if x.group == g.index), default=0)
    chaves = any(o.data.shape_keys for o in objs)      # o .glb nao guarda as chaves se aplicar os modificadores
    try: bpy.ops.export_scene.gltf(filepath=arq, use_selection=True, export_yup=True, export_apply=not chaves, export_skins=False, export_morph=chaves, export_animations=False, export_attributes=True, export_extras=False)
    finally:
        for o in criados: o.data.attributes.remove(o.data.attributes['_balanca'])
def empacotar(modelo, original, ficha, saida):
    """modelo: de onde a peca e ajustada. original: o mesmo modelo em .glb, que vai guardado no pacote (o .glb corta as faces em triangulos, e isso muda um pouco o balanco). Devolve (avisos, id)."""
    if not isinstance(ficha, dict) or set(ficha) - CHAVES: raise Erro('a ficha tem campo que nao conheco: ' + ', '.join(sorted(set(ficha) - CHAVES)) if isinstance(ficha, dict) else 'a ficha esta errada')
    for k in ('nome', 'slot', 'feita_para'):
        if not isinstance(ficha.get(k), str) or not ficha[k].strip(): raise Erro(f'falta "{k}" na ficha')
    T = tipos(); feita = T.get(ficha['feita_para'], {}).get('modelo')
    if not feita: raise Erro(f"feita_para: use um destes: {', '.join(sorted(k for k, j in T.items() if 'modelo' in j))}")
    pid = ficha.get('id') or codigo(ficha['nome']); tmp = tempfile.mkdtemp()
    try:
        env = dict(os.environ, BLENDER=bpy.app.binary_path, PECAS=f'{tmp}/pecas', ASSETS=f'{tmp}/assets', TRABALHO=f'{tmp}/obra'); os.makedirs(f'{tmp}/pecas'); os.makedirs(f'{tmp}/obra')
        p = subprocess.run([os.path.join(AQUI, '..', 'importar.sh'), feita, modelo, ficha['slot'], pid, *opcoes(ficha)], env=env, capture_output=True, text=True, encoding='utf-8')
        ls = p.stdout.splitlines(); erro = next((l[5:] for l in ls if l.startswith('ERRO ')), None)
        if erro or not any(l.startswith('PRONTO') for l in ls): raise Erro(erro or 'o ajuste parou no meio')
        pasta = f"{tmp}/assets/pecas/{ficha['slot']}/{pid}"
        with open(f'{pasta}/peca.json', encoding='utf-8') as a: j = json.load(a)
        with open(f"{tmp}/pecas/{ficha['slot']}/{pid}.json", encoding='utf-8') as a: mats = json.load(a)['materiais']
        j = dict(formato=FORMATO, **{**j, 'feita_para': ficha['feita_para'], 'serve_em': ficha.get('serve_em', ['human_body'])})
        if 'balanca' in ficha: j['balanca'] = ficha['balanca']
        # de que material veio cada campo
        por_id = {('cor' if i == 0 else m['id']): m['nome'] for i, m in enumerate(mats) if not m.get('pele')}
        for c in j['campos']:
            if c['id'] in por_id: c['material'] = por_id[c['id']]
        for x in ficha.get('campos', []):
            c = next((c for c in j['campos'] if c.get('material', '').lower() == str(x.get('material', '')).lower()), None)
            if not c: raise Erro(f"campos: nao achei o material '{x.get('material')}'. Os que existem: {', '.join(c['material'] for c in j['campos'] if 'material' in c)}")
            if 'nome' in x: c['nome'] = x['nome']
            if 'padrao' in x:
                if not re.fullmatch(r'#[0-9A-Fa-f]{6}', x['padrao']): raise Erro(f"campos: a cor {x['padrao']} esta errada (use #RRGGBB)")
                c['padrao'] = x['padrao'].upper()
        with open(f'{pasta}/peca.json', 'w', encoding='utf-8') as a: json.dump(j, a, indent=1, ensure_ascii=False); a.write('\n')
        shutil.copy(original, f'{pasta}/original.glb')
        f = subprocess.run([bpy.app.binary_path, '-b', '--factory-startup', f'{tmp}/obra/{feita}.blend', '-P', os.path.join(AQUI, 'frand.py'), '--', '--foto', ficha['slot'], pid, f'{pasta}/foto.png'], capture_output=True, text=True)
        avisos = [l[6:] for l in ls if l.startswith('AVISO ')] + ([] if os.path.exists(f'{pasta}/foto.png') else ['nao consegui tirar a foto'])
        novo = saida + '.tmp'
        with zipfile.ZipFile(novo, 'w', zipfile.ZIP_DEFLATED) as z:
            for n in sorted(os.listdir(pasta), key=lambda n: (n != 'peca.json', n)): z.write(os.path.join(pasta, n), n)
        os.replace(novo, saida); return avisos, pid
    finally: shutil.rmtree(tmp, ignore_errors=True)
def foto(slot, peca, saida):
    from mathutils import Vector
    import painel_pecas as pp
    sc = bpy.context.scene; pp.animar('corpo'); pp.separar(False); pp.medir(); sc.frame_set(1); pp.expressar({}); pp.de_fabrica(); pp.colorir(False); pp.vestir(slot, peca)
    sc.render.engine = 'BLENDER_WORKBENCH'; sh = sc.display.shading; sh.light = 'STUDIO'; sh.color_type = 'TEXTURE'; sh.show_specular_highlight = False; sh.background_type = 'VIEWPORT'; sh.background_color = (.82, .84, .88); sc.view_settings.view_transform = 'Standard'
    cam = bpy.data.cameras.new('cam'); co = bpy.data.objects.new('cam', cam); sc.collection.objects.link(co); sc.camera = co; cam.type = 'ORTHO'
    ps = [o.matrix_world @ v.co for s in pp.slots(slot) for o in [bpy.data.objects[f'{s}__{peca}']] for v in o.data.vertices]
    a, z = (Vector([f(p[i] for p in ps) for i in range(3)]) for f in (min, max)); d = Vector((.6, 1, .15) if slot == 'costas' else (.45, -1, .12)).normalized()
    co.location = (a + z) / 2 + d * 3; co.rotation_euler = (-d).to_track_quat('-Z', 'Y').to_euler(); cam.ortho_scale = max((z - a).length * 1.05, .3)
    sc.render.resolution_x = sc.render.resolution_y = 256; sc.render.resolution_percentage = 100; sc.render.film_transparent = False; sc.render.use_stamp = False; sc.render.image_settings.file_format = 'PNG'; sc.render.filepath = saida
    for k in ('use_stamp_date', 'use_stamp_time', 'use_stamp_render_time', 'use_stamp_frame', 'use_stamp_camera', 'use_stamp_scene', 'use_stamp_filename'): setattr(sc.render, k, False)      # nada sobre o computador de quem fez
    bpy.ops.render.render(write_still=True)
def linha_de_comando(a):
    if a[:1] == ['--foto']: foto(*a[1:]); return
    if len(a) != 3: raise Erro('uso: modelo ficha.json saida.frand')
    modelo, fic, saida = map(os.path.abspath, a)
    if not saida.endswith('.frand'): raise Erro('a saida tem de terminar em .frand')
    try:
        with open(fic, encoding='utf-8') as f: ficha = json.load(f)
    except (OSError, ValueError) as e: raise Erro(f'a ficha nao abriu: {e}')
    tmp = tempfile.mkdtemp()
    try:
        original = modelo
        if not modelo.lower().endswith('.glb'):      # qualquer outro formato vira um .glb, com as imagens dentro
            import importar_peca
            bpy.ops.wm.read_factory_settings(use_empty=True)
            try: novos = importar_peca.abrir(modelo)
            except importar_peca.Erro as e: raise Erro(str(e))
            original = f'{tmp}/original.glb'; grava_original([o for o in novos if o.type == 'MESH'], original)
        elif not os.path.isfile(modelo): raise Erro(f'nao achei o arquivo {modelo}')
        avisos, pid = empacotar(modelo, original, ficha, saida)
    finally: shutil.rmtree(tmp, ignore_errors=True)
    for x in avisos: print('AVISO', x)
    print('FRAND', pid, saida, os.path.getsize(saida), 'bytes')
if __name__ == '__main__' and '--' in sys.argv:
    try: linha_de_comando(sys.argv[sys.argv.index('--') + 1:])
    except Erro as e: print('NAO EMPACOTOU:', e); sys.exit(1)
