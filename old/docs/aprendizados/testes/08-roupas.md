# Teste 8: roupas (02/12/2026)

**Resposta: funciona.** Um arquivo só (`blender/clothes.json`) gera as 9 roupas nos dois corpos.

| Tipo | Opções (a de fábrica em negrito) |
|---|---|
| camisa | **camiseta**, manga longa, regata |
| calca | **calca**, bermuda, saia |
| calcado | **sapato**, bota |
| luva | luva (de fábrica: **nenhuma**) |

**Como cada roupa nasce** (`blender/scripts/clothes.py`)
1. Copia um pedaço da pele do corpo.
2. Corta reto. O lugar do corte é medido pelos ossos (ex.: 72% do caminho entre ombro e cotovelo), por isso serve em qualquer corpo.
3. Afasta da pele, alisa e faz a barra.
4. Usa os mesmos pesos da pele: acompanha a animação e os controles de corpo sozinha.

**Pele escondida:** cada roupa diz em `covers` o que some por baixo dela (a calça esconde a coxa, o sapato esconde o pé). Só entra ali o que fica 100% tampado.

**Na ficha:** campo `clothes`, com a peça e a cor de cada tipo. Ficha antiga, sem o campo, carrega com a roupa de fábrica.

**Conferido**
- Pele furando a roupa: 0% nas 9 roupas, nos 2 corpos, em 4 tipos de corpo × 5 quadros da animação.
- Fichas: o Bevy reescreve as 7 igualzinho ao arquivo do Blender. Nome ou cor errada só gera aviso.
- 245 fotos no Bevy sem erro. Nas 190 que já existiam (sem roupa), a pior tem 2 pixels diferentes.

**O que aprendemos**
- Roupa contra pele não basta: é preciso olhar **roupa contra roupa**. A barra da calça furava a bota e a manga furava a luva. A ordem, de dentro para fora, é: calça e luva, camisa e sapato, bota.
- A saia precisa começar com os pesos da pele e seguir a perna logo no alto (`follows`, `curve`). Sem isso a coxa fura quando a perna sobe.
- Para o medidor valer, a roupa tem que estar visível: roupa escondida não acompanha a pose, e o resultado sai errado.
- No painel do Blender, a função de mudar cor só aceita 2 argumentos e não pode devolver nada.

**Limites conhecidos**
- A luva esconde a mão escolhida: com gancho, aparece mão comum com luva.
- A roupa segue o corpo bem justa. A saia balança desde o teste 9.
- A regata cobre um pouco do ombro, tem uma frestinha na axila, atrás, e a barra da camisa feminina ondula de leve.
- O medidor não testa todas as combinações de roupas: 4 conjuntos foram olhados em foto.

Fotos: `blender/photos/14_clothes.png`, `bevy_app/photos/10_clothes.png`.
