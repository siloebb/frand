# Teste 27: só arquivos .frand

O app só lê e mostra `.frand`. O corpo e cada peça são arquivos separados.

## Onde ficam
```
bevy_app/assets/frand/
├── bodies/
│   ├── body.frand            cor da pele
│   ├── human_body.frand      lugares, partes, campos, cores, expressões e desenhos da íris
│   ├── male_body.frand       esqueleto, pele, animação e medidas
│   └── female_body.frand
└── pieces/<lugar>/<peça>.frand
```
`body` → `human_body` → `male_body` e `female_body`. Cada um herda o que vem de cima.

## O que tem dentro
| Arquivo | Para quê |
|---|---|
| `body.json` | o que herda e os lugares |
| `body.glb` | esqueleto, pele e animação |
| `character.json` | partes, campos, controles; o filho soma ao que herda |
| `sockets.json` | onde as peças são costuradas |
| `piece.json` | nome, lugar, campos, onde serve, ordem e origem |
| `<body>.glb`, `<body>.json` | a peça naquele corpo; balanço e pele escondida |

`origin` diz de onde veio: `factory` (feita no projeto), `imported` (modelo importado) ou `frand` (veio pronta). O `update.sh` não mexe nas `frand`.

## Como funciona
- `bevy_app/src/frand.rs` lê direto de dentro do zip, sem descompactar no disco.
- Uma peça nova na pasta aparece quando o app abre de novo.
- `blender/scripts/frand_file.py` grava. O mesmo conteúdo dá sempre o mesmo arquivo.
- `FRAND=<pasta>` troca a pasta, no app e nos scripts.

## Conferido
- 1100 fotos contra o jeito antigo: 1096 idênticas e 4 com um pixel diferente.
- 12 trocas de corpo: nada fica para trás.
- Importar pela janela, acionado por código: um `.frand` e um `.glb`.
- `update.sh` refaz os mesmos arquivos, byte por byte.
- As três peças de teste do usuário, convertidas.
- Tamanho: 7,7 MB (antes, uns 20 MB).

## Problema e solução
| Problema | Solução |
|---|---|
| Sem cel shading, com uma peça diferente em cada lado, um lado perdia a cor | todos os arquivos usam a mesma tinta |
| A luva precisa esconder a mão, agora em outro arquivo | `standalone.rs` olha o `covers` |

## Saiu
- Os `.glb` e `.json` soltos, `merged.glb` (corpo colado, só para comparar a emenda) e a opção `--together`.
- O mapa de roupas no corpo: agora cada peça diz que pele esconde.

## Falta
- Ver a janela: as fotos dela saíram pretas. Foi testado sem janela.
- Personagens salvos: feito no [teste 28](28-personagem-frand.md).
- Fundos, idiomas e shaders não são `.frand`: são do app, não do personagem.
