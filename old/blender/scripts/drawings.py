"""Creates the factory drawings of iris, pupil and fabric pattern, in blender/drawings/<folder>/<name>.png. Does not need Blender: python3 drawings.py
They are white with transparency: the part's field gives the color. A colored PNG placed in the folder also works (white drawing color = original colors).
Only creates what is missing: does not touch an existing drawing."""
import math, os, struct, zlib
FOLDER = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'drawings'); N, SS = 256, 3
def png(src_file, alfa):
    lines = b''.join(b'\0' + b''.join(bytes((255, 255, 255, a)) for a in l) for l in alfa)
    block = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    open(src_file, 'wb').write(b'\x89PNG\r\n\x1a\n' + block(b'IHDR', struct.pack('>2I5B', N, N, 8, 6, 0, 0, 0)) + block(b'sRGB', b'\0') + block(b'IDAT', zlib.compress(lines, 9)) + block(b'IEND', b''))
def makes(folder, name, f):      # f(x, y) from -1 to 1 (y up) -> from 0 to 1
    src_file = os.path.join(FOLDER, folder, name + '.png')
    if os.path.exists(src_file): return
    os.makedirs(os.path.dirname(src_file), exist_ok=True); v = lambda k: ((k + .5) / (N * SS)) * 2 - 1
    png(src_file, [[round(255 * sum(min(max(f(v(i * SS + a), -v(j * SS + b)), 0), 1) for a in range(SS) for b in range(SS)) / SS ** 2) for i in range(N)] for j in range(N)]); print('DRAWING', folder, name)
def polar(x, y): return math.hypot(x, y), math.atan2(x, y)      # angle 0 = up
def star(x, y, n, outside, inside):
    r, a = polar(x, y); p = math.pi / n; a = abs((a + p) % (2 * p) - p)      # fold at the tip: between (outside, 0) and (inside, p)
    x0, y0, x1, y1 = 0, outside, inside * math.sin(p), inside * math.cos(p); px, py = r * math.sin(a), r * math.cos(a)
    return ((x1 - x0) * (py - y0) - (y1 - y0) * (px - x0)) < 0
def heart(x, y, k): x, y = x / k * 1.15, y / k * 1.15 + .12; return (x * x + y * y - .8) ** 3 - x * x * y ** 3 * 1.6 < 0
def limits(r, middle, width): return abs(r - middle) < width
def rays(x, y):
    r, a = polar(x, y); s = .5 + .3 * math.sin(a * 17) + .2 * math.sin(a * 29 + 1.3) + .15 * math.sin(a * 7 + .4)
    return .7 * min(max(s * 1.6 - .55, 0), 1) * min(max((r - .30 - .12 * s) / .12, 0), 1) * min(max((.97 - r) / .10, 0), 1)
def petals(x, y): r, a = polar(x, y); t = .5 + .5 * math.cos(a * 8); return .75 * (r < .38 + .50 * t ** .7 and r > .34) * (1 - .5 * (r < .30 + .42 * t ** .7))
def spiral(x, y): r, a = polar(x, y); d = (r * 3.2 - a / (2 * math.pi)) % 1; return .8 * (d < .36) * (.12 < r < .95)
def sparkles(x, y):
    for cx, cy, k in ((-.50, .30, .20), (.52, .46, .13), (.60, -.18, .22), (-.62, -.28, .12), (.05, .74, .16), (.16, -.66, .17), (-.28, -.72, .10), (-.24, .62, .09), (.34, .10, .08)):
        if star(x - cx, y - cy, 4, k, k * .30): return 1
    return 0
for name, f in dict(rays=rays, petals=petals, spiral=spiral, sparkles=sparkles, rings=lambda x, y: .75 * (limits(math.hypot(x, y), .82, .035) or limits(math.hypot(x, y), .64, .055)),
                    star=lambda x, y: .85 * star(x, y, 5, .95, .46), heart=lambda x, y: .85 * heart(x, y, .92)).items(): makes('iris', name, f)
for name, f in dict(round_=lambda x, y: math.hypot(x, y) < .96, cat=lambda x, y: abs(y) < .98 and abs(x) < .40 * (1 - (y / .98) ** 2) ** .9, slit=lambda x, y: abs(x) < .98 and abs(y) < .30 * (1 - abs(x / .98) ** 3), star=lambda x, y: star(x, y, 5, .98, .44),
                    heart=lambda x, y: heart(x, y, .95), diamond=lambda x, y: abs(x) / .62 + abs(y) / .97 < 1, cross=lambda x, y: (abs(x) < .26 and abs(y) < .94) or (abs(y) < .26 and abs(x) < .94)).items(): makes('pupil', name.rstrip('_'), f)

# fabric patterns: the drawing must go on from one side to the other (x and y from 0 to 1, going around)
def near(x, y, cx, cy): return ((x - cx + .5) % 1 - .5), ((y - cy + .5) % 1 - .5)      # closest copy
def wave(x, n, width): return abs((x * n) % 1 - .5) < width / 2
def flower(x, y, k): r, a = polar(x, y); return r < k * (.62 + .38 * math.cos(a * 5)) and r > k * .22
def spots(f, *places): return lambda x, y: any(f(*near(x, y, cx, cy)) for cx, cy in places)
TWO = ((.25, .25), (.75, .75)); NOISE = ((1, 2, .3), (2, -1, 1.7), (3, 1, 4.1), (-2, 3, 2.2), (1, -3, 5.0), (3, 3, .8))
def camo(x, y): s = sum(math.sin(2 * math.pi * (a * x + b * y) + p) for a, b, p in NOISE); return .85 if s > 1.1 else .4 if s < -1.2 else 0
def knit(x, y):
    u, v = (x * 6) % 1, y * 6; s = abs(u - .5) * 2      # columns of small V
    return .55 * (abs(((v - s * .55) % 1) - .5) < .30) * (.10 < s < .92)
def plaid(x, y): return 1 - (1 - .45 * wave(x, 1, .34)) * (1 - .45 * wave(y, 1, .34)) * (1 - .75 * wave(x + .5, 1, .05)) * (1 - .75 * wave(y + .5, 1, .05))
for name, f in dict(stripes=lambda x, y: wave(y, 2, .5), vertical_stripes=lambda x, y: wave(x, 2, .5), thin_stripes=lambda x, y: wave(y, 4, .22), diagonal=lambda x, y: wave(x + y, 2, .5), zigzag=lambda x, y: wave(y + abs((x * 2) % 1 - .5) * .5, 2, .42),
                    checks=lambda x, y: wave(x + .25, 1, .5) != wave(y + .25, 1, .5), gingham=lambda x, y: .5 * wave(x, 2, .5) + .5 * wave(y, 2, .5), plaid=plaid, argyle=lambda x, y: abs(near(x, y, .5, .5)[0]) + abs(near(x, y, .5, .5)[1]) < .5,
                    dots=spots(lambda x, y: math.hypot(x, y) < .13, *TWO), stars=spots(lambda x, y: star(x, y, 5, .20, .09), *TWO), hearts=spots(lambda x, y: heart(x, y, .17), *TWO), flowers=spots(lambda x, y: flower(x, y, .21), *TWO),
                    camouflage=camo, denim=lambda x, y: .22 * wave(x + y, 24, .45) + .10 * wave(y, 12, .4) * wave(x, 3, .5), knit=knit).items(): makes('pattern', name, lambda x, y, f=f: f((x + 1) / 2 % 1, (y + 1) / 2 % 1))
