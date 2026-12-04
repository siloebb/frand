# Teste 25: modelos baixados da internet

O que cada modelo precisou para virar peça. Medidas do Blender: o boneco tem 1 de altura. Créditos: [CREDITOS.md](../../../CREDITS.md).

## Chapéu de caubói (`hat/cowboy`)
| Problema | O que foi feito |
|---|---|
| Tamanho: 43 unidades de comprimento | `--scale 0.0181`, pela largura da copa (9,1) e da cabeça com cabelo (0,16) |
| A aba da frente cobria os olhos | `--spin -9 0 0` (inclina para trás) e altura `--move 0 0.01 0.853` |
| Imagem grande: 1,7 MB por corpo | o importador passou a reduzir imagens para 512. Ficou 0,4 MB |

Malha: nada. A peça só entrou no lugar.

## Chapéu de bruxa (`hat/witch`)
| Problema | O que foi feito |
|---|---|
| A aba é 2,8 vezes a copa: na cabeça grande, tapava o rosto | escala menor (`0.212`), apoiado no alto (`--move 0 0.012 0.905`) |
| A ponta caía para o lado | `--spin -8 0 -90`: cai para trás |

Malha: nada.

## Nariz realista (`nose/realistic`)
| Problema | O que foi feito |
|---|---|
| Tamanho e lugar | `--scale 0.058 --move -0.001 -0.155 0.7403` |
| A borda abraçava um rosto curvo: os lados entrariam na cabeça | **opção nova `--settle`**: a borda vai para a pele em volta do encaixe, e o resto vai junto. O ponto que mais andou: 0,012 |
| A borda (36 pontos) é menor que o furo (30 pontos) | malha auxiliar em volta: o importador já costurava sozinho |
| Material "None", cinza | nome genérico, sem imagem, em peça costurada: segue a pele (com aviso) |

Emenda: 30 de 30 pontos batem, nos dois corpos. Não precisou abrir o Blender.

## Olho anime (íris `anime_blue`)
| Problema | O que foi feito |
|---|---|
| É só a íris: sem pálpebra, cílio nem branco. Não pisca | vira a **íris** dos nossos olhos. A forma e a esclera continuam as nossas |
| São 3 malhas: íris, contorno e brilhos | os brilhos ficam de fora (`--without Material.002`): o olho já tem os dele |
| Malha não acompanha pálpebra e olhar | `import_iris.py` fotografa o modelo de frente, sem luz, numa imagem de 256 × 256 |

Campo novo no olho: **Íris > Imagem pronta**, e **Tinta da imagem**. Vale para as quatro formas (anime, redondo, amendoado, bravo) e todas as expressões. Nada mudou no Bevy: a pintura em camadas já aceitava imagem colorida.

Para pôr outra íris: `import_iris.py` e depois `update.sh`.

## Corpete (`shirt/corset`), só no corpo feminino
Veio de um arquivo com três tops. Só o verde foi importado, e é a primeira peça de um corpo só.

| Problema | O que foi feito |
|---|---|
| Três roupas e várias camadas no mesmo arquivo | entra só a malha de fora (`--meshes Object_5`). O forro (`Object_3`) serve só de medida |
| Feito para outro corpo: mudar o tamanho não resolve | **script novo `adapt_clothing.py`**: barra, cintura, busto e topo vão para as nossas alturas (`--heights`). Em cada altura, a distância até o meio vem do nosso corpo |
| Perto do braço e da perna, pontos iam parar do outro lado do tronco | se a medida dá absurda, usa um oval no lugar. A pele da coxa passou a contar, porque a do quadril é quase toda dela |
| Na axila, a roupa ia para cima do braço | `--width .575:.082`: da altura da axila para cima, não passa dessa largura |
| Frestas entre os gomos | `--weld .008`: junta as beiradas próximas |
| Barra torta num canto | `--hem 1.65`: corta reto |
| O importador confundia a pele do braço com a do tronco | **opção nova `--no-arms`**. A pele da axila, que segue o braço só em parte, continua contando: sem isso ela furava o pano ao andar |
| Não é peça para o masculino | **opção nova `--only-this-body`**: grava `serve_em: ["female_body"]`, não exporta para o outro, e o app não mostra a peça nele |

```bash
Blender -b blender/parts_female.blend -P blender/scripts/adapt_clothing.py -- 3_tops.glb corset.glb --heights 1.65:.442,2.3:.50,6.2:.565,7.0:.576,7.5:.582,9.5:.622 --meshes Object_5 --inside Object_3 --width .575:.082 --smoothing 8 --weld .008 --hem 1.65
```
```bash
./blender/import.sh female corset.glb shirt corset --title Corset --no-arms --only-this-body
```

Se o boneco veste o corpete e troca para o masculino, fica sem camisa, e a aba avisa que a peça não serve.

Sobrou: a faixa de enfeite do original ficou de fora, e três frestas finas na malha, que não aparecem nas fotos.

## Conferido
- Chapéus e nariz: 43 fotos de cada, nos dois corpos.
- Corpete: 43 fotos (as do masculino saem sem ele) e a aba Peça nos dois corpos. As outras peças com arquivo próprio saem com a mesma malha de antes.
- Íris: 16 fotos, mais as de expressão. Sem a imagem pronta, 168 fotos de expressão idênticas às de antes. 70 testes passavam; com o corpete, 71.

Não testado: o aviso na aba Roupa ao trocar para o masculino vestindo o corpete; a caixa "Assentar a borda na pele" na janela do app, e `settle` num `.frand`. Só o nariz usou `--settle`.

Cuidado: `--settle` foi pensado para borda quase plana. Em mão e pé, confira o resultado.

## Falta
- **Mão:** não veio modelo.
- **Tops:** os outros dois (azul e vermelho) não foram importados.
- **`--only-this-body` e `--no-arms`** só pelo terminal: não estão na janela do app nem na ficha do `.frand`.
