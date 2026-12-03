# Teste 4: cel shading no Bevy (02/12/2026)

Funcionou. Liga/desliga no painel. Nada baixado.

**Como é feito**
- **Luz em faixas** (`toon.wesl`): 2 ou 3 tons, sombra tingida (quente), brilho na borda do lado da luz. Olho e dentro da boca sem sombra.
- **Contorno** (`contorno.wesl`): a mesma malha desenhada de novo, engordada pela normal e mostrando só o avesso. Espessura em pixels, com limite no mundo. Só na pele (`parte_*`).
- O contorno é um "gêmeo" filho do mesmo nó da peça, com os mesmos ossos e shape keys: segue troca, animação e fala sozinho.

**Aprendizados**
- Emenda com posição e normal iguais também serve para o contorno: peças separadas x colado, 1 pixel de diferença em 3 poses.
- Sombra dura mostra todo defeito de normal. Ao piscar/falar, a sombra ganhava dentinhos. Conserto: no cel, a shape key move o ponto e **não** a normal.
- Onde a shape key mexe, o contorno some (pálpebra e lábio), senão fura a pele.
- **Pegadinha do Bevy 0.20:** malha com shape key criada por código (o contorno) ficou parada na boca neutra. Causa provável, lida no código do Bevy: o índice da shape key só é gravado quando a malha muda depois do primeiro quadro visível. Conserto testado: `set_changed()` no `Mesh3d` (sistema `acorda_chaves`). As peças do arquivo não sofrem disso, nem ao trocar.
- Shader no Bevy 0.20 é `.wesl` (não `.wgsl`); importa com `bevy_pbr::render::...`.
- `NoFrustumCulling` no gêmeo, para não sumir na borda da tela.

**Conferido:** 125 fotos sem erro; modo normal igual ao de antes (71 fotos, diferença 0); piscar e falar depois de trocar de olho/boca nos dois modos.

**Limites conhecidos**
- A cabeça de poucos polígonos aparece no contorno (borda meio facetada) e na linha da sombra. Melhora com mais polígonos na base.
- Dobra forte do cotovelo e da axila gera risquinhos.
- O brilho de borda pega a face chata inteira em ângulo rasante (orelha de elfo, bico do pé).
- O contorno desenha a pele duas vezes. Desempenho não medido.
