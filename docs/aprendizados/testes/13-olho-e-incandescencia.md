# Teste 13: propriedades, olho bonito e incandescência (02/12/2026)

**Resposta: funciona** nos dois corpos e nos quatro olhos com forma.

**Propriedades** (`blender/propriedades.json`): o que cada parte deixa mudar.

```json
"borda": {"nome": "Segunda cor", "tipo": "cor_opcional", "padrao": null, "liga": "#000000", "material": "sobrancelha_borda", "segue": "tecido_sobrancelha"}
```

| Campo | O que é |
|---|---|
| tipo | `cor`, `numero` (com min e max) ou `cor_opcional` (pode ficar desligada) |
| material | o que ela pinta (pode ser mais de um, separados por vírgula) |
| canal | `cor` (normal), `cima` e `baixo` (degradê) ou `brilho` |
| segue | desligada, copia a cor deste material |

- Hoje: 10 no olho, 1 na sobrancelha (a segunda cor) e 3 na boca.
- Painel do Blender, painel do Bevy e ficha leem a lista sozinhos. Propriedade nova num material que já existe não precisa de código.
- A ficha guarda só o que saiu do padrão, em `propriedades`.

**O olho**
- Camadas, de trás para a frente: branco, sombra da pálpebra, aro, íris em degradê, luz de baixo, pupila, dois reflexos, cílio e risquinho da pálpebra.
- **Degradê:** imagem de 4×64 pintada com as duas cores; a UV da íris percorre de baixo para cima. É textura comum de glTF, então serve em qualquer motor.
- **Incandescência:** a cor passa de 1 e o bloom do Bevy faz o clarão. Sem incandescência o bloom nem liga.
- **Olhar:** 4 shape keys (esquerda, direita, cima, baixo), na aba Rosto, em "Ajuste fino".

**Sobrancelha de duas cores**, como na cabeça de estudo (miolo rosa, borda preta): a borda é um material próprio. Com uma cor só, ela copia a primeira.

**Aprendizados**
- Camadas quase encostadas furam umas às outras. A sombra precisa acompanhar o fundo branco, com 0,0005 de folga.
- Ponta de faixa: todas as linhas se juntam num ponto e pousam na pele. Se não, sobra ponta quadrada flutuando.
- Sem cel shading a pele clara passa de 1 e o bloom pega nela: o limite sobe de 1 para 2,2 nesse modo.
- `sin(pi)` pode dar um tiquinho negativo, e potência disso vira número complexo: travar em zero.
- **No teste de fotos, a ordem dos sistemas precisa ser fixa.** Sistema novo mudou a ordem e as fotos do balanço mudaram. Com a ordem fixa, repetir dá foto idêntica.

**Conferido**
- 42 peças sem fresta; peças separadas e coladas iguais (diferença máxima de 5 em 255 num ponto); 7 fichas iguais, byte por byte, no Blender e no Bevy; 23 testes do Rust; ficha estragada só avisa.
- 861 fotos tiradas. As do balanço mudaram pela ordem dos sistemas (os dados das molas são iguais). As outras não foram comparadas ponto a ponto no rosto, porque o olho mudou; o rosto foi olhado em folhas de fotos.
- **Custo:** com 40 bonecos, 7,2 ms por quadro, contra 5,65 da versão de antes das sobrancelhas, medidas na mesma hora. São mais pedaços para desenhar: 2.120 → 2.524.

**Não conferido:** abrir os menus "Cores e detalhes" e "Ajuste fino" com o mouse; a incandescência na janela (só nas fotos de teste); o custo com a incandescência ligada.

Fotos: `bevy_teste/fotos/16_olhos.png`, `17_fichas_olhos.png`.
