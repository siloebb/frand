"""Cria os desenhos de fabrica da iris e da pupila, em blender/desenhos/<pasta>/<nome>.png. Nao precisa do Blender: python3 desenhos.py
Sao brancos com transparencia: quem da a cor e o campo da parte. Um PNG colorido posto na pasta tambem serve (cor do desenho branca = cores originais).
So cria o que falta: nao mexe em desenho que ja existe."""
import math, os, struct, zlib
PASTA = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'desenhos'); N, SS = 256, 3
def png(arq, alfa):
    linhas = b''.join(b'\0' + b''.join(bytes((255, 255, 255, a)) for a in l) for l in alfa)
    bloco = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    open(arq, 'wb').write(b'\x89PNG\r\n\x1a\n' + bloco(b'IHDR', struct.pack('>2I5B', N, N, 8, 6, 0, 0, 0)) + bloco(b'sRGB', b'\0') + bloco(b'IDAT', zlib.compress(linhas, 9)) + bloco(b'IEND', b''))
def faz(pasta, nome, f):      # f(x, y) de -1 a 1 (y para cima) -> de 0 a 1
    arq = os.path.join(PASTA, pasta, nome + '.png')
    if os.path.exists(arq): return
    os.makedirs(os.path.dirname(arq), exist_ok=True); v = lambda k: ((k + .5) / (N * SS)) * 2 - 1
    png(arq, [[round(255 * sum(min(max(f(v(i * SS + a), -v(j * SS + b)), 0), 1) for a in range(SS) for b in range(SS)) / SS ** 2) for i in range(N)] for j in range(N)]); print('DESENHO', pasta, nome)
def polar(x, y): return math.hypot(x, y), math.atan2(x, y)      # angulo 0 = para cima
def estrela(x, y, n, fora, dentro):
    r, a = polar(x, y); p = math.pi / n; a = abs((a + p) % (2 * p) - p)      # dobra na ponta: entre (fora, 0) e (dentro, p)
    x0, y0, x1, y1 = 0, fora, dentro * math.sin(p), dentro * math.cos(p); px, py = r * math.sin(a), r * math.cos(a)
    return ((x1 - x0) * (py - y0) - (y1 - y0) * (px - x0)) < 0
def coracao(x, y, k): x, y = x / k * 1.15, y / k * 1.15 + .12; return (x * x + y * y - .8) ** 3 - x * x * y ** 3 * 1.6 < 0
def faixa(r, meio, larg): return abs(r - meio) < larg
def raios(x, y):
    r, a = polar(x, y); s = .5 + .3 * math.sin(a * 17) + .2 * math.sin(a * 29 + 1.3) + .15 * math.sin(a * 7 + .4)
    return .7 * min(max(s * 1.6 - .55, 0), 1) * min(max((r - .30 - .12 * s) / .12, 0), 1) * min(max((.97 - r) / .10, 0), 1)
def petalas(x, y): r, a = polar(x, y); t = .5 + .5 * math.cos(a * 8); return .75 * (r < .38 + .50 * t ** .7 and r > .34) * (1 - .5 * (r < .30 + .42 * t ** .7))
def espiral(x, y): r, a = polar(x, y); d = (r * 3.2 - a / (2 * math.pi)) % 1; return .8 * (d < .36) * (.12 < r < .95)
def brilhos(x, y):
    for cx, cy, k in ((-.50, .30, .20), (.52, .46, .13), (.60, -.18, .22), (-.62, -.28, .12), (.05, .74, .16), (.16, -.66, .17), (-.28, -.72, .10), (-.24, .62, .09), (.34, .10, .08)):
        if estrela(x - cx, y - cy, 4, k, k * .30): return 1
    return 0
for nome, f in dict(raios=raios, petalas=petalas, espiral=espiral, brilhos=brilhos, aneis=lambda x, y: .75 * (faixa(math.hypot(x, y), .82, .035) or faixa(math.hypot(x, y), .64, .055)),
                    estrela=lambda x, y: .85 * estrela(x, y, 5, .95, .46), coracao=lambda x, y: .85 * coracao(x, y, .92)).items(): faz('iris', nome, f)
for nome, f in dict(redonda=lambda x, y: math.hypot(x, y) < .96, gato=lambda x, y: abs(y) < .98 and abs(x) < .40 * (1 - (y / .98) ** 2) ** .9, fenda=lambda x, y: abs(x) < .98 and abs(y) < .30 * (1 - abs(x / .98) ** 3), estrela=lambda x, y: estrela(x, y, 5, .98, .44),
                    coracao=lambda x, y: coracao(x, y, .95), losango=lambda x, y: abs(x) / .62 + abs(y) / .97 < 1, cruz=lambda x, y: (abs(x) < .26 and abs(y) < .94) or (abs(y) < .26 and abs(x) < .94)).items(): faz('pupila', nome, f)
