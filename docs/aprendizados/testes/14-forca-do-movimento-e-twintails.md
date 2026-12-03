# Teste 14: força do movimento e twintails (02/12/2026)

**Resposta: funciona.** Dá para escolher quanto o cabelo e a saia balançam.

- **Força do movimento:** propriedade do cabelo (`cabelo.movimento`) e da saia (`calca.movimento`), de 0 a 2,5. Vai na ficha.

| Valor | O que acontece |
|---|---|
| 0 | duro, acompanha o corpo |
| 1 | de fábrica, igual a antes |
| 2 | balança o dobro |
| 2,5 | máximo |

- **Como:** a cada passo, o ponto é levado junto com o corpo em `1 - força` do que o corpo andou. Assim muda o tamanho do balanço, e a rapidez continua a mesma. Acima de 1 o limite de abertura (cone) também cresce.
- **Twintails:** variante nova de `cabelo-tras` e penteado pronto. São 3 mechas por lado, com 5 ou 6 juntas, e vão até a canela.
- Novidades na receita do cabelo: `sobe` (a mecha sobe antes de cair), `passos` e `elastico` (anel de cor própria, `cabelo.elastico`).
- A força é só do motor. No Blender ela aparece e vai na ficha, mas nada se mexe.

**Conferido:** 917 fotos; das 753 paradas, nenhuma mudou mais que 4 pontos. Com força 1 a saia balança igual a antes (26 de 27 fotos; a outra é a primeira da rodada, que começa de um estado diferente). Ficha igual na ida e na volta; 25 testes do Rust. 40 bonecos: 7,5 ms por quadro com twintails, 7,3 com rabo.

**Não conferido:** mexer no controle com o mouse; twintails com todas as franjas e roupas.

Fotos: `bevy_teste/fotos/18_twintails.png`, `19_forca_movimento.png`.
