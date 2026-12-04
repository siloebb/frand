# Teste 18: sombra da cor da peça e fundo (03/12/2026)

Fotos: [sombra antes/depois](../../../bevy_app/photos/24_shadow_of_piece.png), [fundos](../../../bevy_app/photos/25_backdrops.png), [painel](../../../bevy_app/photos/26_panel_backdrop.png).

**Sombra** (`cel.rs`, função `shadow`)
- Sai da cor da peça, calculada em OKLCH (espaço de cor que separa claridade, vivacidade e tom): claridade × 0,81, um pouco mais viva.
- O tom gira: pele puxa para o rosado, amarelo para o laranja, verde-azulado e azul para o violeta. Vermelho e verde quase não mudam. Cor escura gira menos.
- Branco e cinza ganham um azulado leve. Pele bem clara cora.
- Se a cor não existe na tela, perde vivacidade até caber.
- O shader agora recebe a **cor** da sombra, e não um multiplicador (multiplicando, vermelho puro nunca ganharia azul).
- Painel: "Força da sombra" (0 a 2). Desligando "Sombra da cor de cada peça", volta a cor única de antes.
- Girar o tom todo para o violeta por uma onda só não serviu: o amarelo ficava oliva.
- Limite: a conta é feita uma vez por material. Quando a roupa tiver textura, ela precisa ir para o shader.

**Fundo** (`backdrop.rs`, `backdrop.wesl`)
- Uma cor, degradê de duas cores ou imagem. Prontos em `assets/backdrops.json`; imagens em `assets/backdrops` (PNG ou JPG).
- É um retângulo na tela, no fundo da profundidade; acompanha o espaço que sobra do painel.
- A imagem cobre a tela sem esticar (corta a sobra). Se tiver transparência, o degradê aparece atrás.
- O degradê mistura como o olho vê e tem um grão de meio tom, para não virar listras.
- Imagem estragada: aparece a cor lisa.
- `blender/scripts/backdrops.py` (só Python) cria as duas imagens de exemplo.

**Erros que ensinaram**
- Shader com `import` errado **não** é erro no Bevy: é um alerta, e a malha some. Procurar `unresolved import` no log. O caminho é `bevy_pbr::render::`.
- O seletor de cor do egui arredonda a cor mesmo parado. Só aceitar o valor quando `changed()`.

**Conferido:** 39 testes do Rust. Com a sombra antiga, 278 fotos: no máximo 9 pontos diferentes por foto (bordas). 7 fichas iguais byte por byte. 12 trocas de corpo sem sobra. 40 bonecos: 5,7 → 6,0 ms (uma medida antes, duas depois).
**Não testado:** clicar com o mouse nas opções novas, imagem JPG, olho que brilha em fundo branco.
