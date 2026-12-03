"""Cria dois fundos de exemplo em bevy_teste/assets/fundos. Nao precisa do Blender: python3 fundos.py
So cria o que falta. Para ter outro fundo, basta por um PNG ou JPG nessa pasta."""
import math, os, random, struct, zlib
PASTA = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'bevy_teste', 'assets', 'fundos'); L, A = 1600, 1000
def salva(nome, f):      # f(x, y) -> (r, g, b) de 0 a 1
    arq = os.path.join(PASTA, nome + '.png')
    if os.path.exists(arq): return
    os.makedirs(PASTA, exist_ok=True)
    ls = b''.join(b'\0' + bytes(round(255 * min(max(c, 0), 1)) for x in range(L) for c in f(x, y)) for y in range(A))
    b = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    open(arq, 'wb').write(b'\x89PNG\r\n\x1a\n' + b(b'IHDR', struct.pack('>2I5B', L, A, 8, 2, 0, 0, 0)) + b(b'sRGB', b'\0') + b(b'IDAT', zlib.compress(ls, 9)) + b(b'IEND', b'')); print('FUNDO', nome)
def mistura(a, b, t): return tuple(p + (q - p) * t for p, q in zip(a, b))
def bolinhas(x, y):      # fileiras alternadas
    k = 100; j = y // k; dx = (x + (j % 2) * k / 2) % k - k / 2; dy = y % k - k / 2
    return mistura((1, .86, .80), (1, .95, .91), min(max(24.5 - math.hypot(dx, dy), 0), 1))
random.seed(7); CEU = {}
for _ in range(170):
    cx, cy, r = random.uniform(0, L), random.uniform(0, A * .85), random.choice((1.2, 1.2, 1.6, 2.4))
    for x in range(int(cx - 8), int(cx + 9)):
        for y in range(int(cy - 8), int(cy + 9)): CEU[x, y] = max(CEU.get((x, y), 0), math.exp(-((x - cx) ** 2 + (y - cy) ** 2) / r ** 2))
def estrelas(x, y):
    c = mistura((.04, .05, .18), (.30, .24, .46), y / A); d = math.hypot(x - 1230, y - 230); c = mistura(c, (.75, .78, 1), .28 * math.exp(-max(d - 95, 0) / 90))
    return mistura(mistura(c, (1, 1, .95), CEU.get((x, y), 0)), (1, .97, .85), min(max(95 - d, 0), 1))
salva('bolinhas', bolinhas); salva('estrelas', estrelas)
