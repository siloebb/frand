# Teste 23: sobrancelha importada

A primeira peça importada que **mexe com as expressões**.

## Regras do modelo
| Regra | Se não seguir |
|---|---|
| Só o lado esquerdo dele (x > 0). O outro sai espelhado | com as duas: usa a esquerda e avisa. Só a direita, ou emendada no meio: recusa |
| No lugar, encostada na testa, logo acima do olho | entra assim mesmo, com aviso |
| Shape keys `sobr_sobe`, `sobr_brava`, `sobr_triste` (com ou sem `_E` no fim) | as que faltarem são feitas sozinhas, com a conta de `expressoes.json` |
| Um material, sem imagem, para seguir a cor do cabelo | com imagem, vale a imagem; cada material a mais vira um campo de cor |

Não balança e não esconde pele.

## Como funciona
- **Lugar:** contado a partir do meio do olho. No outro corpo, a peça anda junto com o olho.
- **Grossura:** contada a partir da testa, ponto por ponto. Cada lado encosta na sua pele, porque a cabeça não é igual dos dois lados (1 mm de diferença).
- **Expressão:** guardada sem contar a curva do rosto; cada corpo soma a sua.
- **Não afunda:** shape key que só sobe e desce entrava na testa. Agora nenhuma expressão deixa a peça mais perto da pele do que ela está parada.
- `exportar_peca.py` passou a levar shape keys. O `.frand` também.

## Conferido
- Nossa sobrancelha em arquivo próprio contra o jeito antigo: 208 fotos de expressão idênticas.
- Nossa sobrancelha importada de volta: igual no corpo de origem; até 0,53 mm de diferença no outro.
- Felpuda com e sem shape keys: neutro, bravo, triste e susto, nos dois corpos.
- Por `.frand` contra direto: 8 fotos idênticas. Pela janela: um `.blend` e um `.frand`.
- 64 testes passam. Palha, capa, orelha e cabelo exportados de novo: arquivos iguais.
- Aviso "Entity despawned" em peça de dois lados: a malha do outro lado saía, e depois as primitivas dela eram apagadas de novo. Corrigido com `try_despawn`.

Não testado: modelo do Tripo de verdade, modelo com imagem, e o botão do painel do Blender com sobrancelha.

## Depois: olho
Combinado: dividir em **forma** (contorno e cílios), **esclera** e **íris**. Só a forma pisca; a íris anda com o olhar.
