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
- **Balanço:** o formato não tem mola; ele puxa cada osso para o lugar numa velocidade. A velocidade sai da nossa frequência: `(2π × frequência × 2)² × tamanho ÷ 60`. O 2 é porque lá cada osso segue o de cima, e a corrente soma os balanços.
- **Limite de ângulo:** o mesmo do app, dividido entre os ossos da corrente. É uma extensão do formato (`VRMC_springBone_limit`); programa que não conhece ignora e balança mais.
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
| Balanço, com a conta da especificação | volta ao lugar em 1 segundo, sem tremer |
| Esquerda é esquerda; o olhar vai para o lado certo | sim |

O Blender não entende a parte VRM: só vê o modelo e a pose.

## Visto num leitor de VRM
`three-vrm` 3.6.1, no navegador, sem nenhum aviso. 7 personagens e figurinos diferentes.

| O quê | Resultado |
|---|---|
| Cel shading e contorno | parecidos com os do app |
| Rosto | 18 expressões vistas, todas certas; piscar não atrapalha o olho feliz |
| Olhar | segue o alvo para os dois lados, para cima e para baixo |
| Parado | nada treme |
| Balançando a cabeça e as pernas | capa até 36°, twintails 37°, saia 28°, rabo 32° |

Na primeira versão o cabelo e a capa dobravam até 180°: faltava o limite de ângulo e a mola estava mole.

Para deixar os arquivos numa pasta e olhar:

```bash
cd bevy_app && VRM_OUT=/tmp cargo test --offline vrm::tests::saved
```

## Falta
- Abrir em outros programas (VRoid Hub, Warudo, Unity). Os que não conhecem o limite de ângulo balançam mais.
- A perna ainda atravessa a capa quando vai para trás.
- Ver os botões na janela e testar com o mouse.
- VRM 0.x, que programas mais antigos (como o VSeeFace) pedem.
- Foto do personagem dentro do `.vrm`.
