# Teste 30: exportar o personagem em .vrm

O formato de avatar do VRoid e dos programas de live. Versão **VRM 1.0**.

## Como usar
Aba **Ficha** → escreva o **Autor** → botão **.vrm**

O autor fica guardado junto com as opções da aba Visual. Sem autor, o arquivo diz `unknown`.

## O que vai a mais que no .glb
| Coisa | Como |
|---|---|
| Ossos com nome do formato | 52, incluindo os dedos |
| Pose | braços abertos em T, palmas para baixo |
| Rosto | os 18 do formato, e mais os nossos que ele não tem |
| Olhar | os olhos seguem um alvo |
| Balanço | cabelo, saia, capa e rabo, com o corpo empurrando |
| Cel shading e contorno | com as opções da aba Visual |
| Autor, créditos e permissões | dentro do arquivo |

Não vai: a animação de andar (o formato não usa) e o brilho na borda.

## Permissões
Saem as **mais fechadas**: só o autor usa, sem uso comercial, sem redistribuir, sem modificar, com crédito. Para mudar: `meta`, em `bevy_app/assets/vrm.json`.

## Como funciona
- `bevy_app/src/vrm.rs` pega o mesmo personagem do `.glb` e acrescenta o que falta.
- `bevy_app/assets/vrm.json` liga os nossos nomes aos do formato. O código não conhece "braço" nem "sorriso".
- **Pose T:** só os ossos mudam de lugar. A malha é a mesma.
- **Balanço:** o formato não tem mola; ele puxa cada osso para o lugar numa velocidade. A velocidade sai da nossa frequência: `(2π × frequência)² × tamanho ÷ 60`.
- **Sem empurrar à toa:** o que já encosta parado não empurra, e a grossura cabe no espaço que existe.
- **Sombra:** `cut` e `softness` viram os números do MToon (o cel shading do formato).
- **Contorno:** 1 mm por pixel. Malhas com expressão ficam sem, senão a linha fura o rosto.
- **Rosto escolhido no app:** vai no `neutral`. O avatar começa com o rosto parado.

## Conferido
| O quê | Resultado |
|---|---|
| Todas as peças nos corpos em que servem, e os 7 personagens | o arquivo segue as regras que a especificação cita |
| Pose T, palma, polegar e pés | conferidos por conta |
| 4 personagens vistos no Blender | pose, cor e roupa certas |
| Balanço, com a conta da especificação | volta ao lugar sem tremer, no ritmo do app |
| Esquerda é esquerda; o olhar vai para o lado certo | sim |

O Blender não entende a parte VRM: só vê o modelo e a pose.

Para deixar os arquivos numa pasta e olhar:

```bash
cd bevy_app && VRM_OUT=/tmp cargo test --offline vrm::tests::saved
```

## Falta
- **Abrir num programa que leia VRM.** Não há nenhum neste Mac. O balanço, o cel shading, o rosto e o olhar ainda não foram vistos.
- Ver os botões na janela e testar com o mouse.
- VRM 0.x, que programas mais antigos (como o VSeeFace) pedem.
- Foto do personagem dentro do `.vrm`.
