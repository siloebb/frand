# Teste 21: peças em arquivo próprio e importar pelo app

> Mudou no [teste 27](27-so-frand.md): cada peça virou um `.frand`.

**Situação:** 9 peças têm arquivo próprio: as 8 importadas e a camiseta. O resto ainda vem do `.glb` do corpo. Para comparar com o jeito antigo: `cargo run --offline -- --together`.

## Como ficou
- `blender/body_kinds/*.json`: `body` → `human_body` → `male_body` e `female_body`. O exportador copia para `assets/bodies/`.
- `assets/pieces/<slot>/<footça>/`: `piece.json` (nome, cores, onde serve), um `.glb` por corpo e, se precisar, um `.json` por corpo (balanço e pele escondida).
- `body.rs` lê os tipos de corpo. `standalone.rs` carrega as peças. `importer.rs` é a aba Importar.
- **Ossos:** a peça traz só os que usa. No Bevy, a malha passa a usar os ossos do corpo, achados pelo nome. Os de mola são dela mesma.
- **Pele escondida:** cada ponto do corpo tem um número, guardado na segunda UV. A peça lista os pontos que esconde. Um triângulo some quando os três pontos estão na lista.
- **Sem piscar:** as peças antigas só saem quando todas as novas estão prontas.
- **Orelha, mão e pé:** um arquivo para os dois lados. Cada lado fica só com a sua metade.
- **Importar:** o app chama `blender/import.sh`, que usa uma cópia das cenas. Se falhar, nada fica pela metade.
- `update.sh` também refaz as peças em arquivo próprio e tira as que não existem mais no Blender.

## Conferido
- Fotos do jeito novo contra o antigo, idênticas ponto por ponto: 43 com chapéu, camiseta e capa; 43 com as outras importadas; 43 com cauda; 50 de roupa, buraco na pele e cabelo.
- 12 trocas de corpo, pondo e tirando peças: nada fica para trás.
- Pela janela de verdade, com o botão acionado por código: capa, camisa, orelha e nariz importados. Uma orelha errada foi recusada, com o motivo.
- Capa importada com "Parte de baixo" em 0,85: balança igual à de exemplo, nos dois corpos.

## Problemas e solução
| Problema | Solução |
|---|---|
| Textura sem versões menores, quando a peça era carregada de novo | reaproveita a textura que já está pronta |
| Capa importada saiu dura | "Decide sozinho" só solta cabelo e saia; a tela agora explica |

## Falta
- Peças com shape key (olho, boca, sobrancelha): o exportador avisa e para.
- Passar as outras 57 peças e tirar do `.glb` do corpo as que já têm arquivo. Até lá, não há ganho de memória para medir.
- Vários personagens diferentes na tela.
- Regras entre peças (esconde, precisa de).
- Apagar ou trocar uma peça importada pelo app.
- A composição (`compose`) só foi testada com um exemplo; não há blush de verdade.
