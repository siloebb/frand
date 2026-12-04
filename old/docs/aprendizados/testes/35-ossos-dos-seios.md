# Teste 35: ossos dos seios

O corpo feminino ganhou dois ossos que balançam, um em cada seio. O masculino não mudou.

## Controles
Na aba Corpo, grupo **Seios** (só aparece no corpo que tem):

| Controle | Vai de | Fábrica |
|---|---|---|
| Tamanho | 0,75 a 1,4 | 1 |
| Força do movimento | 0 (parado) a 2 | 1 |

## Como funciona
- Tudo fica em `blender/bodies/female.json`, no campo `soft`: lugar, tamanho da área, limites e mola. O Bevy não conhece "seio": ele lê o que vem no corpo.
- `blender/scripts/soft.py` cria os ossos e passa para eles uma parte do peso da coluna.
- As camisas seguem junto, e a peça importada vestida no corpo também.
- O giro tem limite: 12 graus na força 1, 24 na força 2.
- Vai no `.vrm` como mola (na força 0, sem mola) e no `.glb` como osso.

## Conferido
| O quê | Resultado |
|---|---|
| Movimento andando, força 1 | 2,2 mm em média, 4 mm no máximo |
| Movimento girando, força 1 | 9,5 mm em média, 12,8 mm no máximo |
| Tamanho pequeno, normal e grande | bom, sem camisa e com as 5 camisas |
| Pior caso (tamanho 1,4, força 2, girando), 5 camisas | a pele não atravessa |
| Corpo masculino | fotos iguais |
| Corpo feminino parado | até 6 pontos diferentes por foto |
| Importar camisa feita para cada corpo | igual a antes da mudança |
| Testes | 117 passam |

## Aprendido
- A primeira medida parecia quase zero porque contava os quadros depois que a pose congelava. Medir só enquanto o boneco se mexe.
- Mola mais lenta (1,5 em vez de 2,2) dobrou o movimento andando.

## Falta
- Ver na janela, em tempo real (só vi fotos paradas).
- Ver o balanço do `.vrm` num leitor de VRM.
- Andando, quase não sobe e desce: a animação de andar mexe pouco o tronco.
- Corpete: no pior caso, o decote abre um pouco.
- Braços não empurram.
