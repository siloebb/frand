# Teste 34: estatísticas e régua

Na barra de baixo, em **Mostrar**, há dois botões: **Estatísticas** e **Régua (cm)**. A escolha fica salva em `visual.json`.

## Estatísticas
Um quadro no canto da cena:

| Grupo | O que mostra |
|---|---|
| Velocidade | quadros por segundo (fps), tempo por quadro e o quadro mais lento do último segundo |
| Malha | triângulos, triângulos do contorno, pontos e pedaços de malha |
| Pintura | materiais e imagens (com o peso na memória) |
| Ossos | ossos e ossos que balançam |
| Tamanho | altura, largura e profundidade em cm; altura sem cabelo e chapéu |
| Resto | peças vestidas e itens na cena |

## Régua
- Uma em pé (altura a partir do chão) e uma deitada (largura). Os traços são de 1, 5 e 10 cm.
- Mede o que está na tela, do jeito que está: pose, medidas, cabelo e chapéu.
- Na aba Peça, mede só a peça.
- Gira junto com a câmera. De perto, ela acompanha a tela e mostra mais números.
- Fica clara no fundo escuro e escura no fundo claro.
- 1 unidade do Blender = 1 m. O boneco de fábrica tem 99,8 cm sem cabelo.

## Como funciona
- `ruler.rs` calcula onde está cada ponto, com os ossos como estão, 4 vezes por segundo. `stats.rs` conta, 2 vezes por segundo.
- Desligados, não fazem conta nenhuma.

## Conferido
- 12 fotos da régua: dois corpos, frente, lado, de perto, alto, criança e fundo escuro.
- Os números das estatísticas, com o app aberto (63 a 126 fps; boneco padrão com 18.638 triângulos).
- As 1100 fotos antigas não mudaram (as mesmas 4 com um ponto de ruído).
- 115 testes passam.

## Falta
- Ver o quadro de estatísticas na janela (as fotos da janela saem pretas aqui).
- Boca e olho se mexendo não contam na medida (só ossos contam).
- A régua fica no meio do boneco: o que está mais perto da câmera parece um pouco maior.
