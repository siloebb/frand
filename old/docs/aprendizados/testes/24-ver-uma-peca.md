# Teste 24: ver uma peça só

Aba **Peça** do app. Mostra uma peça sozinha, com os campos, as informações e os pontos de encaixe. Ao sair da aba, o boneco volta como estava.

## Abrir pelo olho
Clique no olho ao lado da peça, em qualquer aba. Para sair: **Voltar** ou **Vestir no boneco**.

## Abrir direto

```bash
cargo run -- --piece hand/default
```

Também vale `--piece body`. Para escolher o corpo: `--piece "hand/default|female"`. Sem escolher, abre no primeiro corpo em que a peça serve.

## As cores
| Cor | O que é |
|---|---|
| Verde | **Entrada:** onde a peça prende. Costurada: os pontos da emenda. As outras: os ossos que seguram |
| Laranja | **Saída:** os encaixes que o corpo oferece (só aparece no Corpo) |
| Azul | parte solta, que balança |
| Amarelo | borda aberta da malha |

"Uma cor para cada osso" pinta as linhas pelo osso que mais puxa cada ponto.

## Como funciona
- **Encaixes:** `blender/scripts/export_body.py` lê os grupos `border_<socket>` e grava `sockets.json` no `.frand` do corpo (o `update.sh` chama). São lugares, não números de vértice, então nenhuma peça precisou mudar.
- **Entrada da peça:** os pontos dela que caem no mesmo lugar dos pontos do corpo (até 0,02 mm, com o boneco de altura 1 = 1 m).
- **Esconder o resto:** camada de desenho vazia (`RenderLayers::none`) nas outras malhas. Não briga com quem liga e desliga peças.
- **Linhas e bolinhas:** `bevy_gizmos`, que já estava no Bevy. Acompanham a animação, porque o programa refaz a conta dos ossos.

## Conferido
- Corpo: 246 pontos de encaixe nos 10 encaixes, e 246 arestas abertas. Nada sobra.
- Mão, olho e nariz do masculino, mão do feminino: todos os pontos batem.
- Pontos e triângulos da saia, capa, camiseta, nariz e cabelo: iguais aos contados direto no `.glb`.
- Ao sair da aba, o boneco volta. 176 fotos de expressão idênticas às de antes. 70 testes passam.

Achado: a mão `default` tem uma borda aberta de 3 arestas na ponta do polegar esquerdo. Não aparece de longe.

Limites: shape keys não mexem as linhas (só a peça). Com muitos encaixes, os nomes de trás aparecem por cima.
