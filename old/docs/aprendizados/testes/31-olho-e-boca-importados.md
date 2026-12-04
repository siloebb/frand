# Teste 31: olho e boca importados

Um modelo de olho ou de boca vira peça e já pisca, fala e faz as expressões, nos dois corpos.

## Como o modelo deve ser
| Parte | Nome do material (ou do objeto) | O que vira |
|---|---|---|
| Olho | `white` (branco) | o contorno do olho, que pisca |
| | `iris`, `pupil` | tamanho, lugar e cor da íris |
| | qualquer outro | cílio, na malha que você fez |
| Boca | `inside` | a abertura, que fala |
| | `tooth`, `tongue` | só a cor; a forma é a nossa |
| | qualquer outro | lábio, na malha que você fez |

- Os nomes também valem em português: `branco`, `pupila`, `dentro`, `dente`, `lingua`.
- Reflexo e pele ficam de fora. Usamos os nossos.
- Olho: só o lado esquerdo dele. O outro sai espelhado.
- Fora do lugar ou de outro tamanho: é posto no lugar sozinho, com aviso.

## Como funciona
- **Contorno:** o importador olha o branco de frente e anota a borda de cima e a de baixo, em 49 colunas. Com isso, as contas de piscar que já existiam servem.
- **Cílio:** cada ponto anda com a pálpebra mais perto dele.
- **Lábio:** cada ponto anda com o pedaço mais perto da borda da boca.
- **Cores:** viram o valor de fábrica dos campos que o olho e a boca já têm.
- O código está em `blender/scripts/face_pieces.py`.

## Conferido
- Olho `feline` (dez vezes maior e longe do rosto) e boca `lips`: 10 expressões, fala, piscar e lado, nos dois corpos.
- Um `.frand` de cada, aberto no app.
- Os 101 testes passam, e o olho e a boca viajam dentro de um personagem.

## Falta
- Testar com modelos baixados ou gerados (Tripo). Só testei os dois que eu mesmo fiz.
- A imagem da íris do modelo fica de fora.
- Shape keys que o modelo já tenha são ignoradas.
- Feito num corpo, o modelo no lugar errado por pouco (menos de 2 cm) não é corrigido.
