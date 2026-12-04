"""Eyebrow: a plump band over the face, on both sides, with shape keys to raise, frown and sadden.
The recipe lives in blender/parts/eyebrow.json; the expressions (keys), in blender/expressions.json. All is measured from the eye center, so it works on any body.
  half: half of the length   arc: how much the middle rises   tilt: how much the outer tip rises
  thick: [inner, middle, outer]  peak: where the top of the arc is (-1 inner, 1 outer)
"""
from mathutils import Vector
import numpy as np
N, BORDER = 18, .0017      # columns; thickness of the border (the second color)
PROFILE = ((-1, 0, -.0012), (-1, 0, .0016), (-1, 1, .0028), (0, 0, .0040), (1, -1, .0028), (1, 0, .0016), (1, 0, -.0012))      # (height on the band, how many borders inwards, distance from the skin)
def make(face, weight, centers, recipe, rec):
    """Returns points, faces, weights, uvs and {key: points}. centers: {'L': (x, z), 'R': (x, z)} of the eyes."""
    def side(L, dz=(0, 0), dx=(0, 0), curve=0):
        sx = 1 if L == 'L' else -1; cx, cz = centers[L]; ps = []
        for i in range(N + 1):
            u = -1 + 2 * i / N
            if i in (1, N - 1): u = (1 if i > 1 else -1) * (1 - BORDER / rec['half'])      # the first and last columns are border
            k = (u + 1) / 2
            pk = rec['pico']; v = (u - pk) / (1 + pk) if u < pk else (u - pk) / (1 - pk)      # arc worth 1 at the peak and 0 at the tips
            z = cz + recipe['height'] + rec['arc'] * (1 - v * v) + rec['tilt'] * u + dz[0] + (dz[1] - dz[0]) * k + curve * (1 - u * u)
            x = cx + sx * (rec['half'] * u + dx[0] + (dx[1] - dx[0]) * k)
            g = float(np.interp(u, (-1, 0, 1), rec['thick'])) / 2
            tip = max(.0, 1 - max(0, abs(u) - .86) / .14 * .75); g *= tip      # rounded tips
            bd = min(BORDER, g * .55)
            for h, b, depth in PROFILE:
                q = Vector((x, 0, z + h * g + b * bd)); ps.append(face(q, depth * (.35 + .65 * tip) if depth > 0 else depth))
        return ps
    pts = side('L') + side('R'); nc = len(PROFILE); faces = []; uvs = []
    for b, invert in ((0, False), ((N + 1) * nc, True)):
        for i in range(N):
            for j in range(nc - 1):
                f = [b + i * nc + j, b + (i + 1) * nc + j, b + (i + 1) * nc + j + 1, b + i * nc + j + 1]; f = f[::-1] if invert else f
                faces.append((f, 'border' if j in (0, 1, nc - 3, nc - 2) or i in (0, N - 1) else 'fabric_eyebrow')); uvs.append([((q - b) // nc / N, (q - b) % nc / (nc - 1)) for q in f])
    keys = {}
    for name, c in recipe['keys'].items():
        for L in 'LR':
            m = side(L, c.get('z', (0, 0)), c.get('x', (0, 0)), c.get('curve', 0))
            keys[f'{name}_{L}'] = (m + pts[len(m):]) if L == 'L' else (pts[:len(m)] + m)
    return pts, faces, [weight(p) for p in pts], uvs, keys
