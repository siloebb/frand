# Teste 11: cabelo (02/12/2026)

**Resposta: funciona.** O cabelo tem 4 partes que se misturam, nos dois corpos.

| Parte | Opções (a de fábrica em negrito) |
|---|---|
| base | **normal**, rente, repicada |
| frente | **lado**, reta, repicada, curta |
| lados | **curto**, repicado, chanel, longo, fino |
| tras | **curto**, repicado, chanel, longo, rabo |

- Toda parte também aceita `nenhuma`. As quatro sem nada deixam careca.
- **Penteados prontos** escolhem as quatro de uma vez: curto, repicado, chanel, longo e rabo.
- **Cor:** o painel pinta o cabelo todo. Na ficha cada parte tem a sua cor, então dá para ter franja de outra cor (ver a fada).
- Chanel, longo e rabo balançam.

**Como nasce** (`blender/cabelos.json` é a receita, `blender/scripts/cabelos.py` monta)
1. O script mede a cabeça em todas as direções, pulando as orelhas.
2. A base veste a cabeça, até a linha do cabelo que a receita manda.
3. As outras partes são mechas grossas por cima.
4. As mechas compridas caem soltas e ganham ossos de mola, iguais aos da saia.

Tudo é medido em ângulos em volta da cabeça. Por isso a mesma receita serve nos dois corpos.

Por dentro, cada parte é mais uma "roupa" (`cabelo-base`, `cabelo-frente`...): usa a mesma troca, ficha e painel.

**Ossos por malha** (`blender/scripts/enxuga_glb.py`)
O cabelo levou o esqueleto a 219 ossos, e toda malha carregava todos. Agora cada malha leva só os que usa (6 em média, 45 no máximo). Animação sem uso também sai do arquivo.

| 40 bonecos | Tempo por quadro |
|---|---|
| Antes do cabelo | 9,6 ms |
| Com os ossos do cabelo, sem enxugar | 13,4 ms |
| Enxugado, careca | 5,3 ms |
| Enxugado, cabelo longo e saia | 5,9 ms |

**Conferido**
- 521 fotos no Bevy sem erro; nas 388 que já existiam, no máximo 2 pixels diferentes.
- 5 penteados prontos e 4 misturas, olhados em foto nos dois corpos.
- Ossos do cabelo no Bevy x Blender, parados: diferença de 0,000001.
- As 7 fichas: o Bevy escreve igual ao arquivo do Blender.
- 12 trocas de corpo: nada acumula na memória.

**O que aprendemos**
- Só cortar a pele em linha reta deixa o cabelo com cara de touca (o projeto antigo já avisava). As mechas resolvem.
- Se cada face tem um pedaço próprio no mapa de textura, o Blender repete os vértices. Com o mapa contínuo, o arquivo caiu de 4,5 para 3,2 MB.

Fotos: `bevy_teste/fotos/12_cabelos_fichas.png` e `13_cabelos.png` (na segunda, as 4 últimas colunas são misturas).
