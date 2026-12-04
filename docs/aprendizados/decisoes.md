# Decisões

## Desta fase (base my-pick)
- **Recomeçar do zero:** o projeto chibi foi para `old/`, com as mesmas pastas, e ainda roda de lá. O app novo (`app/`) pega do antigo só o que serve: sombreado de desenho, câmera, idiomas e leitura de `.frand`.
- **O app funciona por base.** Uma base é um estilo de personagem. O `base.json` dela diz os corpos, as regiões e os slots, e o painel se monta a partir disso.
- **Só `.frand`:** um arquivo por base, com `base.json` e um `.glb` por corpo. O app não lê mais nada.
- **Regiões anatômicas:** cada corpo é cortado em 45 regiões (cabeça, rosto, tronco, braços, dedos, pernas). Os cortes são planos presos às juntas, e ovais no rosto. A malha é cortada em cima deles, e as bordas ficam retas ([teste 1](testes/01-anatomia.md)).
- **Região = material `region_<nome>`** da malha do corpo. No Bevy, cada uma vira um pedaço que pode mudar de cor ou sumir.
- **Rosto de anime, medido no desenho:** os pontos do rosto (`landmarks`) saem do desenho da derivação vestida, que cai em cima do desenho do corpo-base. Comparar sempre sobrepondo base e derivações.

## Que continuam do projeto antigo
- **Cel shading com contorno, feito só no Bevy.**
- **Depender pouco do Bevy:** o que der nasce no Blender e vai no `.glb` ou num arquivo de dados.
- **Sem números de vértice guardados:** usar planos, ovais ou grupos de vértices com nome.
- **Tudo em inglês**, menos estas docs. A interface tem pt e en.
- **Modelo de outra pessoa precisa de crédito** em `CREDITS.md`.
- Versões usadas: Blender 5.3.0, Bevy 0.20.1, bevy_egui 0.43.1.
