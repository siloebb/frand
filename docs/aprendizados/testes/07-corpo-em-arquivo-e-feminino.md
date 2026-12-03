# Teste 7: o corpo num arquivo e o corpo feminino (02/12/2026)

**Resposta: funciona.** O corpo feminino montou só com um arquivo novo, sem mexer no script: 42 peças, piscar, fala, animação e os 13 controles.

**Arquivo do corpo** (`blender/bodies/<name>.json`)
| Parte | O que diz |
|---|---|
| `base` / `scene` | malha original / arquivo gerado |
| `divisions` | alturas das partes (tornozelo, joelho, cintura, queixo...) |
| `sockets` | centro, tamanho e número de pontos de nariz, boca, olho e orelha |

Mãos e pés não precisam de medida no arquivo além das divisões: a borda sai sozinha, pelas arestas da malha.

**Marcas com nome:** o corpo e as peças têm grupos de vértices `border_eye_L`, `border_hand_R` etc. São os vértices que precisam coincidir. Nenhum número de vértice vai para arquivo.

**Conferido**
- Masculino pelo arquivo novo = igual ao de antes: 44 malhas, diferença 0 em posição, luz, pesos, faces e shape keys.
- Frestas, usando só as marcas com nome: 0 em 22 corpos × 4 quadros × 42 peças, no masculino e no feminino.
- Ossos no Bevy x Blender no feminino: 0,00007 da altura no pior caso.
- 197 fotos no Bevy sem erro; nas 166 que já existiam, 4 pixels de diferença no total.
- Fichas com corpo: o Bevy troca de corpo sozinho; o Blender avisa se a ficha é de outro corpo (cada cena tem um corpo).

**Limites conhecidos**
- As **peças são refeitas** para cada corpo, com o mesmo desenho. A malha de uma não serve na outra.
- O desenho das peças ainda está no script (`build_parts.py`), não em arquivo.
- As medidas do arquivo foram tiradas à mão, uma vez, medindo a malha. Nariz, boca e olho não podem se sobrepor.
- Cabeça feminina com menos polígonos: o contorno fica mais facetado.
- O Bevy carregava os dois corpos de uma vez (resolvido no teste 10).
