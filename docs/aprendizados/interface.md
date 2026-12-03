# Interface do Bevy (02/12/2026)

| Lugar | O que tem |
|---|---|
| Esquerda | corpo base e 9 abas: Ficha, Corpo, Rosto, Cabelo, Roupa, Acessórios, Visual, Importar, Peça ([teste 24](testes/24-ver-uma-peca.md)) |
| Embaixo | movimentos (andar, piscar, falar, virar, balanço) e câmera |
| Centro | só o boneco, sem nada por cima |

- Código em `bevy_app/src/panel.rs`.
- O boneco tem a própria câmera, que ocupa só o meio. A interface usa outra câmera, por cima.
- Aba, parte, peça e campo novos aparecem no painel sozinhos. O nome vai em inglês no JSON da parte (`name`), e a tradução em `bevy_app/assets/lang/pt.json`.
- Idioma: aba Visual ([teste 26](testes/26-ingles-e-idiomas.md)).
- Peça que não serve no corpo escolhido não aparece na lista.
- Para conferir o layout: `PHOTO_UI=/tmp cargo run --offline` fotografa cada aba e fecha.

Foto: `bevy_app/photos/14_interface.png`.
