# Teste 25: modelos baixados da internet

O que cada modelo precisou para virar peça. Medidas do Blender: o boneco tem 1 de altura. Créditos: [CREDITOS.md](../../../CREDITOS.md).

## Chapéu de caubói (`chapeu/cauboi`)
| Problema | O que foi feito |
|---|---|
| Tamanho: 43 unidades de comprimento | `--escala 0.0181`, pela largura da copa (9,1) e da cabeça com cabelo (0,16) |
| A aba da frente cobria os olhos | `--gira -9 0 0` (inclina para trás) e altura `--move 0 0.01 0.853` |
| Imagem grande: 1,7 MB por corpo | o importador passou a reduzir imagens para 512. Ficou 0,4 MB |

Malha: nada. A peça só entrou no lugar.

## Chapéu de bruxa (`chapeu/bruxa`)
| Problema | O que foi feito |
|---|---|
| A aba é 2,8 vezes a copa: na cabeça grande, tapava o rosto | escala menor (`0.212`), apoiado no alto (`--move 0 0.012 0.905`) |
| A ponta caía para o lado | `--gira -8 0 -90`: cai para trás |

Malha: nada.

## Nariz realista (`nariz/realista`)
| Problema | O que foi feito |
|---|---|
| Tamanho e lugar | `--escala 0.058 --move -0.001 -0.155 0.7403` |
| A borda abraçava um rosto curvo: os lados entrariam na cabeça | **opção nova `--assenta`**: a borda vai para a pele em volta do encaixe, e o resto vai junto. O ponto que mais andou: 0,012 |
| A borda (36 pontos) é menor que o furo (30 pontos) | malha auxiliar em volta: o importador já costurava sozinho |
| Material "None", cinza | nome genérico, sem imagem, em peça costurada: segue a pele (com aviso) |

Emenda: 30 de 30 pontos batem, nos dois corpos. Não precisou abrir o Blender.

## Olho anime (íris `anime_azul`)
| Problema | O que foi feito |
|---|---|
| É só a íris: sem pálpebra, cílio nem branco. Não pisca | vira a **íris** dos nossos olhos. A forma e a esclera continuam as nossas |
| São 3 malhas: íris, contorno e brilhos | os brilhos ficam de fora (`--sem Material.002`): o olho já tem os dele |
| Malha não acompanha pálpebra e olhar | `importar_iris.py` fotografa o modelo de frente, sem luz, numa imagem de 256 × 256 |

Campo novo no olho: **Íris > Imagem pronta**, e **Tinta da imagem**. Vale para as quatro formas (anime, redondo, amendoado, bravo) e todas as expressões. Nada mudou no Bevy: a pintura em camadas já aceitava imagem colorida.

Para pôr outra íris: `importar_iris.py` e depois `atualizar.sh`.

## Conferido
- Chapéus e nariz: 43 fotos de cada, nos dois corpos.
- Íris: 16 fotos, mais as de expressão. Sem a imagem pronta, 168 fotos de expressão idênticas às de antes. 70 testes passam.

Não testado: a caixa "Assentar a borda na pele" na janela do app, e `assenta` num `.frand`. Só o nariz usou `--assenta`.

Cuidado: `--assenta` foi pensado para borda quase plana. Em mão e pé, confira o resultado.

## Falta
- **Mão:** não veio modelo.
- **Tops:** três roupas num arquivo só. Esperando decisão.
