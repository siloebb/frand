# Teste 16: desenho na íris e formas de pupila (02/12/2026)

> Mudou no [teste 27](27-so-frand.md): os desenhos vão dentro do `human_body.frand`. Apagar o PNG e rodar o `update.sh` já tira a opção; não há mais cópia para apagar à mão.

**Resposta: funciona** nos dois corpos e nos quatro olhos, no Blender e no Bevy.

- **Pôr um desenho seu:** salve um PNG (8 bits) em `blender/drawings/iris/` ou `blender/drawings/pupil/` e gere de novo. O nome do arquivo vira opção no painel. Colorido, cinza, com ou sem transparência, de qualquer tamanho.
- **Cor do desenho:** multiplica as cores do PNG. Branco = cores originais. Os de fábrica são brancos, para aceitar qualquer cor.
- **De fábrica** (feitos por `blender/scripts/drawings.py`): íris com raios, anéis, brilhos, espiral, estrela, coração e pétalas; pupila redonda, gato, fenda, estrela, coração, losango e cruz.
- **Pupila:** forma, cor e tamanho (0,4 a 1,8). "Nenhum" tira a pupila.

**Como:** a íris, que eram 4 discos empilhados, virou um disco só com uma imagem pintada em camadas. A ordem está em `blender/parts/eye.json`, em `paints`. O formato das camadas está explicado em `blender/scripts/parts.py`. A mesma conta está no Blender (`layer`) e no Bevy (`Layer::point`).

**Aprendizados**
- No Bevy, trocar os pontos de uma imagem que já existe só atualiza o tamanho maior. As versões reduzidas (para ver de longe) ficam velhas. Solução: criar uma imagem nova a cada mudança.
- Sem versões reduzidas, a íris pintada pode cintilar de longe. A redução para quando um quadradinho da paleta teria menos de 4 pontos, para uma cor não vazar na outra.
- Apagar um PNG de `blender/drawings` tira a opção, mas a cópia em `bevy_app/assets/drawings` precisa ser apagada à mão (sobrar não atrapalha).

**Conferido:** 42 peças sem fresta; 7 fichas iguais byte por byte; ida e volta com desenho; 32 testes do Rust; PNG colorido e cinza de teste nos dois programas; olho padrão olhado lado a lado com o de antes (normal, brilho, olhar, expressões). Com 40 bonecos: 5,7 ms por quadro; a versão de antes do olho leve deu 6,8 na mesma hora.

**Não conferido:** escolher os desenhos com o mouse; desenho muito grande (acima de 256 pontos perde detalhe, porque a íris tem 192×256).

Foto: `bevy_app/photos/22_iris_drawings.png`.
