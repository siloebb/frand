# Teste 02: app novo, montado pela base

O projeto chibi foi para `old/` (ainda roda de lá: os 117 testes passam). O app novo fica em `app/` e só lê `app/assets/frand/bases/<base>.frand`.

## O caminho
1. `blender/scripts/anatomy.py` corta cada corpo em regiões (teste 1).
2. `blender/scripts/export_body.py` exporta o corpo como `.glb`: esqueleto, malha com um material por região e as animações que vieram no modelo.
3. `blender/scripts/pack_base.py` junta tudo num `.frand`: o `base.json` do app (corpos, regiões com grupo, cor e lado, slots) e `bodies/<corpo>.glb`.
4. `./blender/update.sh` faz os três, para os dois corpos, em uns 10 segundos.

## O painel
Tudo vem do `base.json`:

| Parte | O que faz |
|---|---|
| Corpos | um botão por corpo da base |
| Pele | cor da pele |
| Regiões do corpo | mostrar as cores de cada região; lista por grupo (cabeça, rosto, tronco, braço, perna); passar o mouse acende a região; clicar esconde |
| Slots | cabelo, parte de cima, parte de baixo, calçados, acessórios: ainda sem itens |
| Visual | sombreado de desenho, idioma |
| Barra de baixo | animações do corpo (masculino: dançar, cruzar os braços, esperando; feminino: dançar, esperando, andar) e câmera |

## Conferido
| O quê | Resultado |
|---|---|
| Testes do app novo | 17 passam, sem avisos |
| Os dois corpos carregam | 45 regiões e 65 ossos cada |
| Fotos sem janela | 26: regiões de frente, costas, lado e 3/4, rosto, mão, pele, sem sombreado, regiões escondidas e cada animação |
| Animações | o corpo e as regiões acompanham, sem rasgo |
| Fotos juntas | `app/photos/` |

## O que não testei
- A janela abriu por 25 segundos e carregou o corpo sem erro, mas não vi a tela: o painel, o mouse e a troca de idioma não foram vistos.
