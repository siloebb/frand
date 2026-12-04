"""Creates two example backdrops in bevy_app/assets/backdrops. Does not need Blender: python3 backdrops.py
Only creates what is missing. For another backdrop, just put a PNG or JPG in that folder."""
import math, os, random, struct, zlib
FOLDER = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'bevy_app', 'assets', 'backdrops'); L, A = 1600, 1000
def save(name, f):      # f(x, y) -> (r, g, b) from 0 to 1
    src_file = os.path.join(FOLDER, name + '.png')
    if os.path.exists(src_file): return
    os.makedirs(FOLDER, exist_ok=True)
    ls = b''.join(b'\0' + bytes(round(255 * min(max(c, 0), 1)) for x in range(L) for c in f(x, y)) for y in range(A))
    b = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    open(src_file, 'wb').write(b'\x89PNG\r\n\x1a\n' + b(b'IHDR', struct.pack('>2I5B', L, A, 8, 2, 0, 0, 0)) + b(b'sRGB', b'\0') + b(b'IDAT', zlib.compress(ls, 9)) + b(b'IEND', b'')); print('BACKDROP', name)
def blend(a, b, t): return tuple(p + (q - p) * t for p, q in zip(a, b))
def dots(x, y):      # alternating rows
    k = 100; j = y // k; dx = (x + (j % 2) * k / 2) % k - k / 2; dy = y % k - k / 2
    return blend((1, .86, .80), (1, .95, .91), min(max(24.5 - math.hypot(dx, dy), 0), 1))
random.seed(7); CEU = {}
for _ in range(170):
    cx, cy, r = random.uniform(0, L), random.uniform(0, A * .85), random.choice((1.2, 1.2, 1.6, 2.4))
    for x in range(int(cx - 8), int(cx + 9)):
        for y in range(int(cy - 8), int(cy + 9)): CEU[x, y] = max(CEU.get((x, y), 0), math.exp(-((x - cx) ** 2 + (y - cy) ** 2) / r ** 2))
def stars(x, y):
    c = blend((.04, .05, .18), (.30, .24, .46), y / A); d = math.hypot(x - 1230, y - 230); c = blend(c, (.75, .78, 1), .28 * math.exp(-max(d - 95, 0) / 90))
    return blend(blend(c, (1, 1, .95), CEU.get((x, y), 0)), (1, .97, .85), min(max(95 - d, 0), 1))
save('dots', dots); save('stars', stars)
