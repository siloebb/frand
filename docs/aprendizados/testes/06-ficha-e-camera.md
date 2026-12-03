# Teste 6: ficha do personagem e câmera (02/12/2026)

**Ficha:** um arquivo `.json` por personagem, em `personagens/`. O Blender e o Bevy leem e escrevem o mesmo formato.

| Campo | O que é |
|---|---|
| `versao` | 1. Outra versão é recusada |
| `corpo` | `masculino` ou `feminino` |
| `pele` | cor, como `#F4BC99` |
| `pecas` | a peça de cada encaixe |
| `medidas` | só os controles diferentes de 1 |

- O que faltar fica no padrão. Peça ou medida que não existe é ignorada e aparece num aviso.
- A gravação escreve num arquivo ao lado e depois troca: se falhar no meio, a ficha antiga continua inteira.
- O nome só aceita letras, números, espaço, `-` e `_`, porque vira nome de arquivo.

**Câmera do Bevy** (`camera.rs`), parecida com a do Blender: dois dedos ou arrastar gira; com shift, move; com cmd/ctrl ou pinça, aproxima. A rodinha também aproxima.

**Conferido:** 5 fichas feitas no Blender; o Bevy carrega e escreve arquivos idênticos, byte a byte. Arquivos com erro são barrados nos dois. 7 testes automáticos (`cargo test --offline`). Gestos simulados na janela. 161 fotos antigas: 15 pixels de diferença no total.

**Limites conhecidos**
- A cor da sombra era uma só, avermelhada: na pele verde ficava marrom. Resolvido no teste 18.
- A ficha ainda não guarda cor de olho, cabelo nem roupa, porque isso não existe ainda.
- O gesto foi simulado por código; a sensação no trackpad só dá para sentir usando.
