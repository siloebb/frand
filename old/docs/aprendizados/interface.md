# Interface do Bevy (03/12/2026)

| Lugar | O que tem |
|---|---|
| Esquerda | corpo base e 9 abas: Ficha, Corpo, Rosto, Cabelo, Roupa, Acessórios, Visual, Importar, Peça ([teste 24](testes/24-ver-uma-peca.md)) |
| Embaixo | movimentos (andar, piscar, falar, virar, balanço) e câmera |
| Centro | só o boneco, sem nada por cima |

- Código em `bevy_app/src/panel.rs`.
- O boneco tem a própria câmera, que ocupa só o meio. A interface usa outra câmera, por cima.
- Aba, parte, peça e campo novos aparecem no painel sozinhos. O nome vai em inglês no JSON da parte (`name`), e a tradução em `bevy_app/assets/lang/pt.json`.
- Idioma: aba Visual ([teste 26](testes/26-ingles-e-idiomas.md)).
- As abas do boneco ficam em cima. Visual, Importar e Peça ficam numa linha separada.
- Cada assunto fica num cartão (`card`). Escolha entre poucas coisas usa botões juntos (`segments`).
- Ao lado de cada peça há um **olho**: clicar no nome veste, clicar no olho mostra a peça sozinha, sem vestir. A aba Corpo tem o mesmo para o corpo.
- A aba Peça tem, fixos no topo, **Voltar** (para a aba de onde veio) e **Vestir no boneco**.
- A barra dos controles mede o nome mais comprido. Antes, um nome comprido alargava o painel aos poucos.
- Aba Ficha: os personagens salvos aparecem com foto ([teste 28](testes/28-personagem-frand.md)).
- Peça que não serve no corpo escolhido não aparece na lista.
- Para conferir o layout: `PHOTO_UI=/tmp cargo run --offline` fotografa cada aba e fecha.

Foto: `bevy_app/photos/14_interface.png`.
