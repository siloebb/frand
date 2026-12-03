# Teste 10: otimização das roupas (02/12/2026)

| O que mudou | Como |
|---|---|
| Pele sob a roupa some, inclusive tronco, quadril e braços | o Blender marca cada face do corpo com as roupas que a tampam (mapa `cobre`); o Bevy tira essas faces (`recorte.rs`) |
| Só um corpo carregado | o outro é carregado ao escolher e o antigo sai (`troca_corpo`) |
| Corpo escondido não anima mais | porque não fica mais carregado |

A pele só some a partir de 3 cm para dentro da barra. A saia não esconde a pele do quadril e das pernas: dá para ver por baixo.

**Medido** (camiseta, calça e sapato, corpo masculino, animando, no Mac M4 Pro)
| | Antes | Depois |
|---|---|---|
| Tempo por quadro, 1 boneco | 1,6 ms | 1,6 ms |
| Tempo por quadro, 40 bonecos | 11,4 ms | 9,6 ms (16% menos) |
| Triângulos, 1 boneco | 28.434 | 25.580 (10% menos) |
| Objetos na memória do jogo, 1 boneco | 947 | 616 |

O ganho de tempo vem de carregar um corpo só. Cortar a pele quase não muda o tempo, mas evita a pele furar a roupa.
Para medir: `cargo run --offline -- --mede 40`.

**Conferido**
- 96 fotos de cima e de baixo, com e sem o corte: nenhum buraco. A única diferença foi um risco escuro que vazava na borda da calça e sumiu.
- Pele furando a roupa: 0 nas 9 roupas e na saia balançando.
- 12 trocas de corpo seguidas (`--trocas`): os números de objetos e materiais não crescem.

**Limite conhecido:** a primeira vez que se usa uma combinação de roupas, o Bevy faz uma cópia do corpo cortado. Ela fica guardada até trocar de corpo.
