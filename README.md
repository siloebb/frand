# frand2: criador de personagem chibi 3D

Um personagem feito de peças que trocam: nariz, olho, boca, orelha, mão e pé.
Também veste roupas (camisa, calça, calçado e luva) e troca de cabelo.
Tem sobrancelhas e expressões: feliz, bravo, triste, susto e outras.
As peças são montadas no Blender e testadas no Bevy (motor de jogo em Rust).

Situação: **fase de testes**. O que já funciona, o que falta e o que aprendemos está em
[docs/aprendizados](docs/aprendizados/README.md).

![Normal e cel shading](bevy_teste/fotos/5_cel_normal_x_cel.png)

## Pastas

| Pasta | O que tem |
|---|---|
| `assets/` | Modelos e imagens originais. **Não mexer**: os scripts só leem daqui |
| `blender/scripts/` | Scripts que montam as peças, o painel de troca, as fotos e a exportação |
| `blender/corpos/` | Um arquivo por corpo: malha base, divisões e encaixes |
| `blender/partes/` | Um arquivo por parte (olho, mão, cabelo, camisa...): as peças, a receita e o que dá para mudar em cada uma |
| `blender/penteados.json` | Os penteados prontos |
| `blender/desenhos/` | Os PNGs da íris e da pupila. Colocou um arquivo, virou opção (depois de gerar de novo) |
| `blender/expressoes.json` | A receita das bocas, pálpebras, sobrancelhas e expressões prontas |
| `blender/partes_*.blend` | As cenas prontas, uma por corpo. São geradas por script: mudança feita à mão se perde |
| `bevy_teste/` | O teste no Bevy, com painel e cel shading |
| `personagens/` | Fichas salvas: um arquivo por personagem, lido pelo Blender e pelo Bevy |
| `blender/pecas/` | Peças importadas ([como fazer](docs/aprendizados/importar-peca.md)) |
| `blender/atualizar.sh` | Refaz os dois corpos e manda para o Bevy |
| `docs/` | Aprendizados, uma página por assunto |

## Como rodar

**No Bevy** (precisa do Rust; na primeira vez num computador novo, rode sem `--offline`, para baixar as bibliotecas):

```bash
cd bevy_teste
cargo run --offline
```

Fotos de conferência, sem abrir janela (`SO=cel` tira só as que começam com "cel"):

```bash
cd bevy_teste
cargo run --offline -- --teste /tmp/fotos
```

**No Blender** (feito na versão 5.3.0):

```bash
B=/Applications/Blender.app/Contents/MacOS/Blender

# abrir com o painel de peças (tecla N, aba "Pecas")
$B blender/partes_teste.blend --python blender/scripts/painel_pecas.py       # masculino
$B blender/partes_feminino.blend --python blender/scripts/painel_pecas.py    # feminino

# gerar tudo de novo: cenas, fotos e arquivos do Bevy
$B -b --factory-startup -P blender/scripts/montar_partes.py -- blender/corpos/masculino.json
$B -b --factory-startup -P blender/scripts/montar_partes.py -- blender/corpos/feminino.json
$B -b --factory-startup blender/partes_teste.blend -P blender/scripts/fotos.py
$B -b --factory-startup blender/partes_teste.blend -P blender/scripts/exportar_glb.py -- "$PWD/bevy_teste/assets" --colado
$B -b --factory-startup blender/partes_feminino.blend -P blender/scripts/exportar_glb.py -- "$PWD/bevy_teste/assets"
```

## Créditos

- Peças feitas de modelos baixados: [CREDITOS.md](CREDITOS.md).
- `assets/estudo/anime_head_-_pratice_-_free_download.glb`: LessaB3D, licença
  [CC-BY 4.0](https://creativecommons.org/licenses/by/4.0/). Só para estudo: nada dele foi copiado para o personagem.
- `assets/chibi/3d/processo-feito-personagem-chibi-modular.md` é de um projeto antigo. Serve de referência; o que vale agora está em `docs/`.
