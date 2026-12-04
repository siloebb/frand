# Teste 3: no Bevy 0.20.1 (02/12/2026)

> O exportador mudou no [teste 27](27-so-frand.md): hoje é o `export_body.py`, e tudo vira `.frand`.

**Resposta: funciona.** Corpo, 42 peças, 65 ossos, shape keys e a animação do corpo vão num arquivo só (`character.glb`, 1,5 MB).

| Pergunta | Resultado |
|---|---|
| Emenda aparece com peças separadas? | **Não.** Iguais ao boneco colado: 0 pixels com diferença visível (mais de 10 níveis; o máximo foi 1) em 20 fotos (5 momentos da animação × 4 câmeras). No controle, trocar de pose muda de 55 mil a 121 mil pixels |
| Então precisa colar as peças? | **Não no Bevy.** Só no Blender, que recalcula a luz por objeto |
| Shape keys | As 8 funcionam; diferença para o colado: 0 pixels em 10 caras |
| Trocar peça | Só mostrar uma e esconder as outras (`Visibility`) |
| Cor de pele | Muda a cor dos materiais `part_*` |

**Como funciona**
1. `export_glb.py` exporta tudo sem drivers: no jogo quem manda nas shape keys é o código.
2. O nome do nó diz o que ele é: `eye_L__anime` = encaixe `eye_L`, variante `anime`.
3. O código põe cada controle (`blink_L`, `mouth_A`...) em toda malha que tem a shape key com esse nome.
4. Ao parar a animação, o Bevy deixa os ossos onde estavam: é preciso guardar e devolver a posição parada.

**Limites**
- São 21 materiais e 91 pedaços de malha no arquivo. Para o jogo, juntar os materiais de pele num só e usar textura.
- De muito perto, o olho fechado ainda mostra uma marca fraca no canto de fora.
- Sombras desligadas no teste. Desempenho não medido.
- O painel foi aberto e carregou sem erro; os cliques, só o usuário pode conferir.

**Arquivos:** `bevy_app/` (programa, fotos), `blender/scripts/export_glb.py`. A pasta `bevy_app/target` (1,8 GB) pode ser apagada; é só compilar de novo.

```bash
cd bevy_app
cargo run --offline                        # window with panel
cargo run --offline -- --test /tmp/photos  # photos from conferencia, without window
```
