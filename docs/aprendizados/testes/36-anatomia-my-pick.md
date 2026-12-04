# Teste 36: partes do corpo, do jeito anatômico (base my-pick)

Primeiro passo da base nova **my-pick** (`assets/anime-my-pick/`, corpos de 6 cabeças feitos no Tripo a partir das imagens do Qwen). Cada corpo foi separado em 45 regiões, com corte reto na malha.

## Regiões
| Grupo | Regiões |
|---|---|
| Cabeça | `scalp` (crânio), `ear_L`, `ear_R` |
| Rosto | `forehead` (testa), `temple` (têmpora, L e R), `brow` (sobrancelha, L e R), `eye` (olho, L e R), `nose` (nariz), `cheek` (bochecha, L e R), `mouth` (boca, do nariz até embaixo do lábio), `jaw` (mandíbula e queixo) |
| Tronco | `neck`, `chest` (peito, até embaixo das costelas), `belly` (barriga, até a cintura), `pelvis` (quadril e glúteos) |
| Braço (L e R) | `shoulder` (deltoide), `upper_arm`, `forearm`, `hand` (até os nós dos dedos) |
| Dedos (L e R) | `thumb`, `index`, `middle`, `ring`, `pinky` |
| Perna (L e R) | `thigh` (coxa, começa na virilha e embaixo do glúteo), `shin` (canela, do joelho ao tornozelo), `foot`, `toes` |

`_L` é o lado esquerdo do personagem.

## Como funciona
- As regras ficam em `bases/my_pick/base.json`, em `anatomy`. O script é `blender/scripts/anatomy.py`.
- Cada corte é um plano preso a um osso (cotovelo, punho, joelho...). Não há número de vértice guardado: se o corpo mudar, roda de novo.
- De qual membro é cada ponto sai do peso dos ossos (o esqueleto Mixamo que veio com o modelo). A borda sai do plano, não do peso.
- O braço só pega o que está a até 5 cm dos ossos dele: assim a lateral do peito não vira ombro.
- Os dedos saem do peso dos ossos de cada dedo, depois do nó do dedo.
- Rosto e orelhas são recortados da cabeça: o rosto por um plano na frente da orelha, a orelha por um plano e uma bola.
- As partes do rosto são recortadas do rosto, uma depois da outra: olho, sobrancelha, nariz e boca são ovais vistos de frente; mandíbula, bochecha e têmpora são planos.
- O rosto usa pontos medidos em cada corpo (`landmarks` no `base.json`: olho, nariz, boca, queixo), achados com fotos de perto com grade de 1 cm.
- Os ovais também cortam a malha (16 lados), então as bordas do rosto ficam limpas.
- A malha é cortada em cima de cada plano, e as bordas ficam retas. Os pontos novos herdam o peso dos ossos.
- Cada região vira um grupo de vértices `region_<nome>`, em `bases/my_pick/anatomy_<corpo>.blend` (gerado).

Rodar de novo:

```bash
/Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup -P blender/scripts/anatomy.py -- bases/my_pick/base.json female --save bases/my_pick/anatomy_female.blend --photos /tmp/anatomia
```

## Conferido
| O quê | Resultado |
|---|---|
| Regiões | 45 nos dois corpos |
| Pontos sem região, ou em duas | nenhum |
| Pontos sem peso de osso (depois dos cortes) | nenhum |
| Corpo feminino dançando | as regiões acompanham, sem rasgo |
| Fotos (frente, costas, lado, 3/4, rosto, mão) | `bases/my_pick/photos/` |

## O que ficou de fora
- A borda da orelha com o crânio ainda é em degraus (a bola não corta a malha, só o plano).
- Os dedos do modelo vêm grudados: a divisão entre eles segue o peso, não um corte.
- Atrás, embaixo do glúteo, a linha faz um "V" (como uma cueca), porque é um plano só para a frente e para trás.
- Os pontos do rosto foram medidos à mão: se o rosto do corpo mudar, medir de novo.
- Entre o olho e o nariz sobra um pedacinho de testa.
- Não está no app ainda: é só a separação no Blender.
