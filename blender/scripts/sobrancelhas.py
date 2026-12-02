"""Sobrancelha: uma faixa gordinha sobre o rosto, nos dois lados, com shape keys para subir, franzir e entristecer.
A receita mora em blender/expressoes.json. Tudo e medido a partir do centro do olho, entao serve em qualquer corpo.
  meia: metade do comprimento   arco: quanto o meio sobe   inclina: quanto a ponta de fora sobe
  grossa: [dentro, meio, fora]  pico: onde fica o alto do arco (-1 dentro, 1 fora)
"""
from mathutils import Vector
import numpy as np
N, PERFIL = 18, ((-1, -.0012), (-.8, .0022), (0, .0040), (.8, .0022), (1, -.0012))      # (altura na faixa, distancia da pele)
def fazer(rosto, peso, centros, receita, rec):
    """Devolve pontos, faces, pesos, uvs e {chave: pontos}. centros: {'E': (x, z), 'D': (x, z)} dos olhos."""
    def lado(L, dz=(0, 0), dx=(0, 0), curva=0):
        sx = 1 if L == 'E' else -1; cx, cz = centros[L]; ps = []
        for i in range(N + 1):
            u = -1 + 2 * i / N; k = (u + 1) / 2
            pk = rec['pico']; v = (u - pk) / (1 + pk) if u < pk else (u - pk) / (1 - pk)      # arco que vale 1 no pico e 0 nas pontas
            z = cz + receita['altura'] + rec['arco'] * (1 - v * v) + rec['inclina'] * u + dz[0] + (dz[1] - dz[0]) * k + curva * (1 - u * u)
            x = cx + sx * (rec['meia'] * u + dx[0] + (dx[1] - dx[0]) * k)
            g = float(np.interp(u, (-1, 0, 1), rec['grossa'])) / 2
            ponta = max(.0, 1 - max(0, abs(u) - .86) / .14 * .75); g *= ponta      # pontas arredondadas
            for h, prof in PERFIL:
                q = Vector((x, 0, z + h * g)); ps.append(rosto(q, prof * (.35 + .65 * ponta) if prof > 0 else prof))
        return ps
    pts = lado('E') + lado('D'); nc = len(PERFIL); faces = []; uvs = []
    for b, inverte in ((0, False), ((N + 1) * nc, True)):
        for i in range(N):
            for j in range(nc - 1):
                f = [b + i * nc + j, b + (i + 1) * nc + j, b + (i + 1) * nc + j + 1, b + i * nc + j + 1]; f = f[::-1] if inverte else f
                faces.append((f, 'tecido_sobrancelha')); uvs.append([((q - b) // nc / N, (q - b) % nc / (nc - 1)) for q in f])
    chaves = {}
    for nome, c in receita['chaves'].items():
        for L in 'ED':
            m = lado(L, c.get('z', (0, 0)), c.get('x', (0, 0)), c.get('curva', 0))
            chaves[f'{nome}_{L}'] = (m + pts[len(m):]) if L == 'E' else (pts[:len(m)] + m)
    return pts, faces, [peso(p) for p in pts], uvs, chaves
