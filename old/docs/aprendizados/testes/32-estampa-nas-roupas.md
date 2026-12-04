# Teste 32: estampa nas roupas

As roupas de fábrica ganharam **estampa**: camisa, calça, calçado e luva. Na aba Roupa aparece o grupo **Estampa**:

| Campo | O que faz |
|---|---|
| Desenho | 16 desenhos: listras, xadrez, bolinhas, corações, flores, jeans, tricô, camuflado... |
| Cor da estampa | a cor do desenho; a cor do tecido continua a da roupa |
| Repetições | de 1 (grande) a 8 (miúda) |

## Pôr um desenho novo
1. Salve um PNG quadrado com fundo transparente em `blender/drawings/pattern/`. O lado direito deve continuar no esquerdo, e o de cima no de baixo.
2. Rode o `./blender/update.sh`. O desenho vira uma opção.

Desenho branco pega a cor escolhida. Um PNG colorido fica com as cores dele quando a cor da estampa é branca.

## Como funciona
- **Onde o desenho cai** (a UV) nasce no Blender, em `clothes.py`. Um desenho ocupa 10 cm.
  - Tronco: um pano na frente e outro atrás, com costura dos lados, como numa camisa de verdade. As listras ficam retas.
  - Manga, perna e saia: o desenho dá a volta, sempre um número inteiro de vezes. Assim não aparece emenda.
- **A imagem** (cor do tecido + desenho) é pintada na hora, no Bevy e no painel do Blender, com a mesma conta da íris.
- **Sombra e contorno** usam o caminho que as peças com textura já usavam.
- Sem desenho, a roupa volta a ser de cor lisa, sem imagem nenhuma.

## Conferido
- 48 fotos, nos dois corpos: frente, costas, lado e sem cel shading.
- Roupa lisa: 1100 fotos comparadas com as antigas. 1096 iguais; 4 mudaram um único ponto.
- No `.glb` exportado (aberto no Blender) e no painel do Blender.
- 103 testes passam.

## Falta
- Ver a estampa no `.vrm` (usa a mesma imagem do `.glb`, mas não abri num leitor).
- Mexer nos campos pela janela (só testei por arquivo e por fotos).
- Peça importada não tem estampa, porque não tem UV preparada. Chapéu e acessório também não.
- Na linha entre o quadril e a perna da calça o desenho emenda seco (parece costura).
