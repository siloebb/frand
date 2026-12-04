# Teste 5: controles de corpo (02/12/2026)

Funcionou. 13 controles: altura, cabeça, pescoço, ombro, tronco, barriga, quadril, comprimento e grossura de braço e de perna, mão e pé. Feito no Blender, só com ossos; o Bevy lê o `<body>.json`.

**Como funciona** (`blender/scripts/measures.py`)
1. **Osso de forma:** cada osso de braço, perna, tronco e pescoço ganha um filho `X_shape`, que fica com o peso da pele. Engrossar o filho não entorta os ossos seguintes.
2. **Comprimento:** afasta o osso seguinte e estica o osso de forma.
3. **Cabeça, mão e pé:** crescem igual para todos os lados, no próprio osso.
4. **Osso `root`**, no chão: cuida da altura total e sobe o quadril quando a perna cresce. Os pés ficam no chão.
5. No Blender, os controles moram no objeto `Measures` e mexem nos ossos por drivers simples. No Bevy, a mesma conta tem umas 30 linhas (`measures.rs`).

**Regra importante:** a animação só **gira** ossos. Escala e distância são dos controles. A exportação tira da animação os canais de escala e posição (menos a posição do quadril).

**Conferido**
| Teste | Resultado |
|---|---|
| Tudo em 1 = igual a antes | diferença de 0,0000003 (44 malhas, 6 quadros) |
| Fresta entre corpo e peças | 0 em 22 corpos (mínimo, máximo e 20 sorteados) × 3 poses |
| Ossos no Bevy x no Blender | 0,00007 da altura no pior caso (6 corpos × 3 poses × 80 ossos) |
| Peças separadas x coladas no Bevy | no máximo 3 pixels de diferença em 18 fotos |
| Trocar peça e parar a animação | os controles continuam valendo |

**Pegadinha:** criar osso novo com `matrix = ...` antes de ele ter tamanho deixa o osso torto. Copiar `head`, `tail` e `roll`. O script agora confere isso.

**Limites conhecidos**
- Perna no máximo: o calcanhar afunda 0,7% da altura (ele tem um pouco do peso da canela).
- Coxa e braço muito grossos encostam no corpo.
- O esqueleto passou de 65 para 81 ossos.
- O boneco é mais baixo ou mais alto, mas o passo da animação não fica mais curto ou mais comprido sozinho no jogo.
- A animação exportada começa 1 quadro depois do zero (dá uma paradinha ao repetir).
