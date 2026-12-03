# Teste 28: personagem completo em .frand

Um arquivo só, para guardar, mandar para alguém e continuar editando.

## Como usar
| Quero... | Onde |
|---|---|
| Salvar | aba **Ficha** → **Salvar** (vai para `characters/`) |
| Exportar para outro lugar | aba **Ficha** → **Exportar .frand...** |
| Abrir um salvo | aba **Ficha**, clicando na foto |
| Abrir um que recebi | arraste para a janela, ou aba **Importar** |

## O que tem dentro
| Arquivo | Para quê |
|---|---|
| `sheet.json` | corpo, pele, peças, cores, medidas e rosto |
| `photo.png` | foto tirada pelo app, 256 × 256 |
| `credits.txt` | quem fez as peças que pedem crédito |
| `pieces/<lugar>/<peça>.frand` | as peças que não são de fábrica, inteiras |

- As peças de fábrica ficam de fora: todo app já tem.
- O corpo também fica de fora. O arquivo só diz qual usa.

## Por que o mesmo nome
Por fora, tudo é um zip. O arquivo principal diz o que é: `body.json` (corpo), `piece.json` (peça) ou `sheet.json` (personagem). O app abre qualquer um pela aba Importar e reconhece sozinho.

## Como funciona
- `bevy_app/src/character.rs` grava, abre e fotografa. `frand_file.py` grava igual pelo Blender.
- **Foto:** uma segunda câmera desenha numa imagem. Funciona com a janela escondida.
- **Abrir:** instala só as peças que faltam, todas ou nenhuma. Cada uma passa pelas mesmas conferências de uma peça solta.
- **Mesmo código, outro modelo:** usa a peça do app e avisa.
- **Crédito:** campo `credit` na peça, em `blender/pieces/<part>/<name>.json` ou na ficha do `frand.py`.

## Conferido
- Os 7 personagens viraram `.frand`, com as mesmas escolhas.
- Exportado com capa e chapéu, aberto num app que não tinha os dois: as peças foram instaladas e apareceram.
- Todas as peças que não são de fábrica viajam e são aceitas, uma por uma.
- Arquivo estragado, nome perigoso e zip gigante dentro de zip: recusados.
- O Blender salva e abre; o app abre o que o Blender salvou.
- 64 fotos idênticas às de antes.

## Problema e solução
| Problema | Solução |
|---|---|
| O app recusava uma peça se outra parte usava o mesmo código (óculos `round` e olho `round`) | o código só precisa ser único dentro da mesma parte |
| Zip dentro de zip podia burlar o limite de tamanho | o limite é um só, somando tudo |

## Falta
- Ver a aba Ficha nova na janela, e testar os botões com o mouse.
- Personagem salvo pelo Blender fica sem foto até salvar no app.
- O Blender não conhece peça que só existe em `.frand`: avisa e usa a de fábrica.
- Crédito dos desenhos da íris: a `anime_blue` não tem autor conhecido.
