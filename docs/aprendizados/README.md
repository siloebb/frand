# Aprendizados do criador de personagem

O que testamos, o que funcionou e como. Cada teste tem a sua página.

| Página | O que tem |
|---|---|
| [Importar peça](importar-peca.md) | Passo a passo para trazer um modelo 3D seu |
| [Pendências](pendencias.md) | O que falta arrumar |
| [Decisões](decisoes.md) | O que ficou combinado e por quê |
| [Interface](interface.md) | Como o painel do Bevy é dividido |
| [Ferramentas](ferramentas.md) | Extras pesquisados (nada instalado) |

## Objetivos e situação

| # | Objetivo | Situação |
|---|---|---|
| 1 | Trocar partes do corpo por malha | ✅ no Blender ([1](testes/01-pecas-coloridas-e-troca.md)) e no Bevy ([3](testes/03-no-bevy.md)); dá para importar peça ([19](testes/19-importar-peca.md)) |
| 2 | UV modular (cada peça traz a sua) | 🟡 íris em camadas ([16](testes/16-desenho-na-iris.md)), paleta por parte ([15](testes/15-partes-em-modulos.md)) e peça importada com imagem ([19](testes/19-importar-peca.md)); as roupas de fábrica ainda são de uma cor |
| 3 | Shape keys (olho e boca) | ✅ piscar e falar ([2](testes/02-piscar-e-falar.md), [3](testes/03-no-bevy.md)); sobrancelhas e 10 expressões ([12](testes/12-sobrancelhas-e-expressoes.md)) |
| 4 | Controles de corpo (sliders) | ✅ 13 controles, no Blender e no Bevy ([5](testes/05-controles-de-corpo.md)); mais 2 no feminino ([35](testes/35-ossos-dos-seios.md)) |
| 5 | Ossos/animação reutilizáveis | 🟡 todas as peças seguem o mesmo esqueleto; os dois corpos têm ossos com os mesmos nomes; falta tocar a animação de um no outro |
| 6 | Trocar roupas | ✅ nos dois corpos, no Blender e no Bevy ([8](testes/08-roupas.md)); roupa importada ([19](testes/19-importar-peca.md)) |
| 7 | Spring bones (roupa e cabelo) | ✅ saia ([9](testes/09-saia-com-spring-bones.md)) e cabelo ([11](testes/11-cabelo.md)) balançam no Bevy; os braços empurram os dois ([17](testes/17-bracos-empurram-cabelo-e-saia.md)); peça importada também balança ([20](testes/20-importadas-balancam.md)) |
| 8 | Cor de pele | ✅ uma cor para todas as peças de pele, no Blender e no Bevy; a sombra acompanha ([18](testes/18-sombra-e-fundo.md)) |
| 9 | Animação com textura | ⬜ |

**Meta para o futuro:** o usuário quer chegar a algo **tão bom quanto o VRoid, ou melhor**. Não é para agora.

## Testes, por assunto

| Assunto | Testes |
|---|---|
| Corpo e peças | [1 Peças coloridas e troca](testes/01-pecas-coloridas-e-troca.md) · [5 Controles de corpo](testes/05-controles-de-corpo.md) · [7 Corpo num arquivo e feminino](testes/07-corpo-em-arquivo-e-feminino.md) · [15 Partes em módulos](testes/15-partes-em-modulos.md) · [19 Importar peça](testes/19-importar-peca.md) · [21 Peças em arquivo próprio e importar](testes/21-peca-em-arquivo.md) · [22 Arquivo .frand](testes/22-arquivo-frand.md) · [23 Sobrancelha importada](testes/23-sobrancelha-importada.md) · [25 Modelos baixados](testes/25-modelos-baixados.md) · [27 Só .frand](testes/27-so-frand.md) · [28 Personagem .frand](testes/28-personagem-frand.md) · [29 Exportar .glb](testes/29-exportar-glb.md) · [30 Exportar .vrm](testes/30-exportar-vrm.md) · [33 Importar tudo pela janela](testes/33-importar-tudo-pela-janela.md) · [35 Ossos dos seios](testes/35-ossos-dos-seios.md) · [36 Anatomia da base my-pick](testes/36-anatomia-my-pick.md) |
| Rosto | [2 Piscar e falar](testes/02-piscar-e-falar.md) · [12 Sobrancelhas e expressões](testes/12-sobrancelhas-e-expressoes.md) · [13 Olho e incandescência](testes/13-olho-e-incandescencia.md) · [16 Desenho na íris](testes/16-desenho-na-iris.md) · [31 Olho e boca importados](testes/31-olho-e-boca-importados.md) |
| Roupa e cabelo | [8 Roupas](testes/08-roupas.md) · [9 Saia com spring bones](testes/09-saia-com-spring-bones.md) · [10 Otimização](testes/10-otimizacao-das-roupas.md) · [11 Cabelo](testes/11-cabelo.md) · [14 Força do movimento e twintails](testes/14-forca-do-movimento-e-twintails.md) · [20 Importadas balançam](testes/20-importadas-balancam.md) · [17 Braços empurram](testes/17-bracos-empurram-cabelo-e-saia.md) · [32 Estampa nas roupas](testes/32-estampa-nas-roupas.md) |
| Visual e Bevy | [3 No Bevy](testes/03-no-bevy.md) · [4 Cel shading](testes/04-cel-shading.md) · [6 Ficha e câmera](testes/06-ficha-e-camera.md) · [18 Sombra e fundo](testes/18-sombra-e-fundo.md) · [24 Ver uma peça só](testes/24-ver-uma-peca.md) · [26 Inglês e idiomas](testes/26-ingles-e-idiomas.md) · [34 Estatísticas e régua](testes/34-estatisticas-e-regua.md) |

**Teste novo:** crie `testes/NN-name.md`, ponha nas tabelas acima e anote o que sobrou em [pendências](pendencias.md).
