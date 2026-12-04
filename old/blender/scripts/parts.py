"""Reads blender/parts/*.json: one file per body part, clothing or hair. Does not depend on Blender.

Each file says how the part appears in the panel (name, tab, order, sides), the pieces that exist ("variants") and what can be changed ("fields").
A field is:
  a control    {"name", "kind", "default", ...}     kind: color, optional_color (may be off), number (with min, max and, if it goes in steps, step) or drawing (a PNG from blender/drawings/<folder>)
  a group      {"name", "fields": {...}}             groups inside groups, as many as you like: eye > iris > color
  a default    "motion"                              copy from _defaults.json; {"uses": "motion", "default": 2} copies and changes only what you want
The part's fields apply to all its pieces. A piece may have its own "fields": they add, change the part's, or remove (null).
  material  what the field paints (more than one: separate with commas). "fabric" = the main color of the clothing or hair
  channel   color (usual) or motion
Painting: "paints": {"iris": [layers]} paints a whole area, back to front. Each layer uses fields by name:
  {"gradient": [bottom color, top color]}   {"ellipse": [x, y, width, height], "color"}   {"outside": [...], "color"} = everything around the ellipse
  {"drawing": field, "color", "at": [x, y, width, height], "scale"}   {"drawing": field, "color", "repeat": number}: side by side, as a pattern
  "fabric": [layers] goes over the main color of the part's own clothes.   "glow": number that makes the layer glow. Measures from -1 to 1
  follows   when off, copies another color: "hair-base.color", ".color" (same part) or "skin". Without "follows", the chunk vanishes when off
Imported pieces (blender/pieces, see import_piece.py) come in as variants by themselves.
optional: true on the part = only goes into the sheet when in use.
A field the piece cannot use (without that material, without a spring) does not show."""
import json, os
KINDS, CHANNELS = ('color', 'optional_color', 'number', 'drawing'), ('color', 'motion')
def imported(folder, ps):
    """Adds the pieces of blender/pieces (import_piece.py). Each material becomes a color field; with an image, the color tints the image (white = original)."""
    root = os.environ.get('PIECES') or os.path.join(folder, '..', 'pieces')
    for b in sorted(os.listdir(root)) if os.path.isdir(root) else []:
        if b not in ps: continue
        for f in sorted(os.listdir(os.path.join(root, b))):
            if not f.endswith('.json') or f.startswith('.'): continue
            with open(os.path.join(root, b, f), encoding='utf-8') as a: cfg = json.load(a)
            n = f[:-5]; assert n not in ps[b]['variants'], f'{b}/{n}: there is already a factory piece with that name'; cs, targets = {}, []
            for i, m in enumerate(cfg['materials']):
                if 'paints' in m:      # paints a field the part already has (eyelash.color)
                    d = ps[b]['fields']
                    for k in m['paints'].split('.'): d = d[k] if k in d else d['fields'][k]
                    targets.append(dict(target=d['material'], principal=False)); continue
                target = m.get('texture') or f"{n.replace('_', '-')}-{m['id']}"; principal = i == 0 and 'color' in ps[b].get('fields', {}); targets.append(dict(target=target, principal=principal))
                if m.get('skin'): continue
                if principal and 'texture' in m: cs['color'] = {'name': 'Ink', 'material': target, 'default': '#FFFFFF'}
                elif principal: cs['color'] = {} if b.startswith('hair-') or b == 'eyebrow' else {'default': m['color']}      # imported hair and eyebrows follow the hair color
                else: cs[m['id']] = {'name': m['name'], 'kind': 'color', 'default': '#FFFFFF' if 'texture' in m else m['color'], 'material': target}
            for k, x in cfg.get('defaults', {}).items():      # factory values of fields the part already has
                *gs, last = k.split('.'); d = cs
                for g in gs: d = d.setdefault(g, {}).setdefault('fields', {})
                d[last] = {'default': x}
            if 'sways' in cfg and 'motion' not in ps[b].get('fields', {}): cs['motion'] = {'uses': 'motion', 'name': 'Sway'}
            ps[b]['variants'][n] = dict(name=cfg['name'], covers=cfg.get('covers', []), fields=cs, imported=os.path.join(root, b, n), targets=targets, **({'fits': cfg['fits']} if 'fits' in cfg else {}))
def load(folder, empty=False):
    """empty_: also returns the parts that have no piece yet."""
    def read(f):
        with open(os.path.join(folder, f), encoding='utf-8') as a: return json.load(a)
    ps = {f[:-5]: read(f) for f in sorted(os.listdir(folder)) if f.endswith('.json') and not f.startswith('_')}
    imported(folder, ps)
    if not empty: ps = {b: p for b, p in ps.items() if p['variants']}
    for b, p in ps.items(): assert '_' not in b and '.' not in b, f'part name without _ or dot: {b}'; assert p['default'] == 'none' or p['default'] in p['variants'], b
    p = read('_defaults.json'); d = os.path.join(folder, '..', 'drawings'); p['drawings'] = {x: sorted(f[:-4] for f in os.listdir(os.path.join(d, x)) if f.endswith('.png')) for x in sorted(os.listdir(d)) if os.path.isdir(os.path.join(d, x))}
    return p, dict(sorted(ps.items(), key=lambda x: x[1]['order']))
def joint(a, b):
    """b over a; null removes."""
    if not isinstance(a, dict) or not isinstance(b, dict): return b
    r = dict(a)
    for k, v in b.items():
        if v is None and isinstance(a.get(k), dict): r.pop(k)
        else: r[k] = joint(a[k], v) if k in a else v
    return r
def opens(c, defaults):      # swaps the "uses" for the default
    r = {}
    for k, x in c.items():
        if isinstance(x, str): x = {'uses': x}
        if x is None: r[k] = None; continue
        if 'uses' in x: x = {**defaults['fields'][x['uses']], **{q: v for q, v in x.items() if q != 'uses'}}
        if 'fields' in x: x = {**x, 'fields': opens(x['fields'], defaults)}
        r[k] = x
    return r
def fields(defaults, part, variant=None, has=lambda d: True):
    """Flat list: [{id: 'iris.top', group: ['Iris'], name, kind, ...}]. has(field) tells if the piece can use it."""
    c = opens(part.get('fields', {}), defaults)
    if variant: c = joint(c, opens(part['variants'][variant].get('fields', {}), defaults))
    r = []
    def walk(cs, ids, gs):
        for k, x in cs.items():
            if x is None: continue
            assert '.' not in k and (ids or k != 'piece'), f'reserved name: {k}'      # "piece" is the piece's name in the sheet
            if 'fields' in x: walk(x['fields'], ids + [k], gs + [x['name']]); continue
            d = dict(x, id='.'.join(ids + [k]), group=gs); d.setdefault('channel', 'color'); d.update(dict(options=['none'] + defaults['drawings'][d['folder']]) if d['kind'] == 'drawing' else {}); assert d['kind'] != 'drawing' or d['default'] in d['options'], d; assert d['kind'] in KINDS and d['channel'] in CHANNELS, d
            if has(d): r.append(d)
    walk(c, [], []); assert len({d['id'] for d in r}) == len(r); return r
def used(layer):      # fields used by a paint layer
    return [x for k in ('gradient', 'drawing', 'color', 'scale', 'repeat', 'glow') if k in layer for x in (layer[k] if isinstance(layer[k], list) else [layer[k]])]
def paint(part):      # {area: fields that paint it}
    return {m: {x for c in cs for x in used(c)} for m, cs in part.get('paints', {}).items()}
def materials(d): return [m for m in d.get('material', '').split(',') if m]
