# Teste 22: arquivo .frand

> Hoje o app todo usa `.frand`: veja o [teste 27](27-so-frand.md).

Um `.frand` é um zip com a peça pronta para todos os corpos. **Quem importa não precisa do Blender.** Como usar: [importar peça](../importar-peca.md).

## O que tem dentro
| Arquivo | Para quê |
|---|---|
| `piece.json` | o que é, onde vai, em que corpos serve, campos |
| `<body>.glb` | a malha ajustada àquele corpo |
| `<body>.json` | balanço e pele escondida naquele corpo (se precisar) |
| `original.glb` | o modelo de origem, para ajustar a um corpo novo no futuro |
| `photo.png` | 256 × 256, aparece ao escolher o arquivo |

- **Quem faz:** `blender/scripts/frand.py`, pelo painel ou pelo terminal. Uns 7 segundos.
- **Quem abre:** `bevy_app/src/package.rs`, com a biblioteca `zip` 9.9.0 (MIT). Na hora.
- A peça instalada ganha `"origin": "frand"`, e o `update.sh` não mexe nela.

## Segurança: o arquivo pode vir de qualquer pessoa
Tudo é conferido antes de gravar. Para por: nome com pasta, arquivo de outro tipo, grande demais (24 MB cada, 64 MB no total, 32 arquivos), repetido, modelo que aponta para outro arquivo, osso que o corpo não tem, campo ou balanço com valor errado, peça que já existe. O que sobra no zip não é gravado.

## Conferido
- 43 fotos de cada, importado por `.frand` contra importado direto: capa, cauda, camisa e orelha idênticas.
- Pela janela, com o Blender num caminho inválido: 6 pacotes importados.
- Capa com segunda cor (`Barra dourada`), nos dois corpos.
- Botão do painel do Blender, chamado por código. Fichas com erro: o motivo aparece.
- `update.sh` não apaga a peça que veio de `.frand`.
- Nenhum caminho ou nome do computador dentro do pacote.

## Problema e solução
| Problema | Solução |
|---|---|
| Virar `.glb` corta faces de 4 lados em triângulos e muda um pouco o balanço | ajusta a partir do arquivo de origem; o `.glb` é só a cópia guardada |
| O grupo `sways` se perde no `.glb` | vai como atributo `_sways`, que o importador lê |

## Falta
- Ajustar de novo a partir do `original.glb` (corpo novo).
- Campos além de cor e balanço. Regras entre peças.
- Apagar ou trocar uma peça pelo app.
- O Blender não conhece a peça que veio só de `.frand`: uma ficha com ela, aberta no painel do Blender, avisa.
- Ajuste sem Blender (passar a conta para Rust): decidido deixar para depois.
