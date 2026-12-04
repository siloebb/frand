# Teste 9: saia com spring bones (02/12/2026)

**Resposta: funciona.** A saia balança no Bevy, ao andar e ao virar, nos dois corpos.

| Onde | O que fica lá |
|---|---|
| `blender/clothes.json` (`spring`) | quantas correntes, alturas das juntas e os ajustes |
| `blender/scripts/springs.py` | cria os ossos e o lugar de repouso de cada um |
| `<body>.json` (`springs`, `colliders`) | o que o motor precisa ler |
| `bevy_app/src/spring.rs` | só a conta do balanço |

**Como funciona**
1. A saia tem 12 correntes de 3 ossos, do quadril até a barra.
2. Cada osso tem um lugar de repouso: uma mistura dos ossos do corpo (quadril e coxas). Por isso serve com qualquer animação e qualquer medida de corpo.
3. No Bevy, o osso tenta voltar ao repouso com uma mola amortecida (1,7 balanço por segundo).
4. O comprimento é travado e há um limite em cone de 28°.
5. Uma cápsula em cada coxa empurra o pano para fora.

O `.glb` leva os ossos, mas **não** leva o balanço. No Blender a saia fica sempre no repouso.

**Dicas aproveitadas** (resumo do [vídeo](https://www.youtube.com/watch?v=L6kLCk-THBI) enviado pelo usuário; o vídeo em si não foi visto): mola amortecida com frequência de pêndulo, comprimento travado, cone, cápsulas nas pernas. **Para depois:** uma peça de baixo servir de casca para a de cima, e altura do chão para panos longos.

**Conferido**
- Saia parada no Blender: igual à de antes em repouso. Em pose, até 1 cm num corpo de 1 m, por causa dos ossos no lugar da mistura direta.
- Ossos da saia no Bevy x Blender, em repouso: diferença menor que 0,00001 em 5 poses de cada corpo.
- Pele furando a saia com o balanço ligado: 0 em 54 poses (normal, forte e gordo; andando e virando). Com a saia apertada de propósito, o medidor acusa 65%.
- A conta: parada não mexe, atrasa e volta, não explode com solavancos, parecida a 30 e a 120 quadros por segundo.
- O resto do personagem: nas 245 fotos de antes só mudaram as com saia (o resto, no máximo 2 pixels).

**O que aprendemos**
- Osso com a `root` de pai recebia a escala dela duas vezes: com a perna comprida a saia não descia. Sem pai, fica certo.
- Cada vértice aceita no máximo 4 ossos: a mistura entre a parte presa e a parte solta precisa caber nisso.

**Limites conhecidos**
- As correntes não sabem umas das outras: sem rugas e sem colisão do pano com ele mesmo.
- Braços e mãos também empurram a saia desde o teste 17.
- Não há gravidade separada: o repouso já é a saia caída. De cabeça para baixo ela não viraria.

Foto: `bevy_app/photos/11_skirt.png`.
