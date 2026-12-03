# Teste 29: exportar o personagem em .glb

O personagem pronto num arquivo 3D comum, para jogos e outros programas.

## Como usar
Aba **Ficha** → **Exportar .glb...**

| Arquivo | Para quê |
|---|---|
| `.frand` | continuar editando aqui |
| `.glb` | usar fora daqui; não volta a ser editável |

## O que vai
| Coisa | Como |
|---|---|
| Corpo e peças vestidas | uma malha por peça, sem a pele escondida pela roupa |
| Esqueleto | um só, com nomes do Mixamo e sem escala nos ossos |
| Medidas | já aplicadas na malha |
| Cores | um material por cor; toda a pele usa o mesmo, `skin` |
| Olho e boca pintados, texturas | imagens dentro do arquivo |
| Expressões | shape keys, com a escolhida já ligada |
| Andar | animação `walk` |
| Ossos de cabelo, saia e capa | encadeados, prontos para balançar em outro programa |
| Créditos | campo `copyright` do arquivo |

## O que não vai
- **O balanço:** o `.glb` não guarda física. Cabelo e capa ficam duros, e a perna pode entrar na capa ao andar. A saia acompanha as pernas na animação `walk`.
- **O cel shading e o contorno:** são do Bevy.
- **O brilho em volta (bloom):** vai só a parte que acende.

## Como funciona
- `bevy_app/src/glb.rs` lê os modelos direto dos `.frand`, junta e grava. Não usa Blender nem a tela.
- **Ossos `_shape`:** só servem para as medidas. Somem, e o peso deles vai para o osso dono.
- **Medidas:** a conta é a mesma do app (`Measures::place`). Cada ponto vai para o lugar final e o esqueleto é refeito sem escala.
- **Ossos de mola:** o primeiro da corrente fica preso ao osso do corpo que mais segue. Na animação, cada um ganha o movimento que teria no app sem balançar.

## Conferido
| O quê | Resultado |
|---|---|
| Parado, comparado com o app, ponto a ponto, com as expressões | igual (diferença menor que 0,001 mm) |
| Andando, medidas de fábrica (corpo) | igual |
| Andando, medidas no máximo e no mínimo | até 8 mm de diferença, onde dois ossos se encontram |
| Todas as peças, nos corpos em que servem | dentro desses limites |
| Regras do formato glTF (biblioteca `gltf`, só no teste) | aceito |
| 10 personagens abertos no Blender, parados e andando | forma, cor e rosto iguais aos do app |
| Tamanho | de 1,3 a 2,5 MB |

Para deixar os arquivos numa pasta e olhar:

```bash
cd bevy_app && GLB_OUT=/tmp cargo test --offline glb::tests::saved
```

## Falta
- Ver o botão na janela e testar com o mouse.
- Abrir numa engine de jogo (Unity, Unreal, Godot).
- Outras animações do Mixamo: a saia seguiria só o quadril.
