# Importar peça

Serve para `.glb`, `.gltf`, `.fbx`, `.obj` e `.blend`. A peça é feita em cima de **um** corpo; no outro ela se ajusta sozinha (ou fica de fora, se for [de um corpo só](#peça-de-um-corpo-só)).

## Arquivo .frand (não precisa do Blender)
**Para importar:** aba **Importar** → escolha o `.frand` → **Importar**. Ele já vem com nome, lugar, cores e foto.

**Para criar, pelo Blender:** preencha **Importar peca** no painel, selecione as malhas e clique em **Exportar .frand**.

**Para criar, pelo terminal:** escreva uma ficha e rode o comando. Os campos da ficha estão no começo de [frand.py](../../blender/scripts/frand.py).

```json
{ "name": "Capa real", "slot": "back", "made_for": "male_body", "sways": { "lower_part": 0.85 },
  "fields": [ { "material": "Hem", "name": "Barra dourada", "default": "#E0B020" } ] }
```

```bash
/Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup -P blender/scripts/frand.py -- cape.glb cape.json cape.frand
```

## Modelo 3D direto no app (precisa do Blender)
1. Abra o app e vá na aba **Importar**.
2. Escolha o arquivo, o nome e onde a peça vai. Escolha antes o corpo para o qual ela foi feita.
3. Clique em **Importar**. Em uns 5 segundos ela já aparece vestida.

O Blender ajusta a peça por trás. O mesmo pelo terminal:

```bash
./blender/import.sh male file.glb hat meu_chapeu --title "Meu chapéu"
```

## Pelo Blender
1. Abra a cena do corpo:

```bash
/Applications/Blender.app/Contents/MacOS/Blender blender/parts_male.blend --python blender/scripts/pieces_panel.py
```

2. Aperte `N`, abra a aba **Pecas** e vá até **Importar peca**.
3. **Trazer arquivo** (ou modele ali mesmo). Ponha a peça no lugar, em cima do corpo parado.
4. Escolha a parte, escreva o nome, selecione as malhas e clique em **Guardar como peca**.
5. Feche o Blender e refaça os corpos (uns 15 segundos):

```bash
./blender/update.sh
```

6. Abra o Bevy de novo. A peça já aparece no painel.

**Cuidado:** o passo 5 refaz a cena do corpo. Guarde o seu modelo original em outro arquivo.

## Pelo terminal
Quando o modelo já está no lugar:

```bash
/Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup blender/parts_male.blend -P blender/scripts/import_piece.py -- file.glb hat meu_chapeu --title "Meu chapéu"
```

As opções (escala, giro, lugar, osso...) estão no começo de [import_piece.py](../../blender/scripts/import_piece.py).

## O que cada tipo pede

| Parte | Como gruda | O que a malha precisa |
|---|---|---|
| Camisa, calça, calçado, luva | dobra junto com a pele | ficar por fora do corpo |
| Cabelo, chapéu, óculos | presa na cabeça | nada |
| Costas | presa no osso `Spine2` | nada |
| Nariz, orelha, mão, pé | costurada no corpo | um buraco virado para o corpo; orelha, mão e pé: só o lado esquerdo dele (x > 0) |
| Sobrancelha | presa na cabeça; anda junto com o olho | só o lado esquerdo dele (x > 0), encostada na testa ([teste 23](testes/23-sobrancelha-importada.md)) |
| Olho | a forma pisca com a nossa conta | só o lado esquerdo dele; materiais `white`, `iris` e `pupil`; o resto é cílio ([teste 31](testes/31-olho-e-boca-importados.md)) |
| Boca | abre e fala com a nossa conta | material `inside` na abertura; o resto é lábio |

- O campo **Osso** troca o jeito de grudar: `body` (dobra com a pele) ou um osso, como `LeftHand`.
- Os dois pares: luva e calçado vêm com os dois lados na mesma malha.

## Crédito
Modelo de outra pessoa: escreva `"credit": "nome do modelo, autor, licença, endereço"` no `.json` da peça (ou na ficha do `.frand`). Ele viaja com a peça e com o personagem.

## Balanço
No painel, campo **Balanco**:

| Escolha | O que acontece |
|---|---|
| Decide sozinho | cabelo que cai e saia balançam; o resto fica duro |
| Nao balanca | peça dura |
| Parte de baixo | você diz quanto da altura fica solto (bom para capa) |

- **Para escolher ponto a ponto:** no Blender, crie na malha um grupo de vértices chamado `sways` com o que deve soltar. Ele manda mais que as três escolhas, menos "Nao balanca".
- O grupo se perde em `.glb` e `.fbx`. Guarde direto pelo painel ou use `.blend`.
- **Pelo terminal:** `--sways no` ou `--sways 0.85`.
- **Força:** aparece no painel da peça, no Bevy.
- **Ajuste fino:** no `.json` da peça, por exemplo `"sways": {"freq": 1.3, "damping": 0.38, "cone": 36}`. `freq` maior = mais rápido; `cone` = até quantos graus abre. Depois rode `./blender/update.sh`.

## Cores e imagens
- Cada **material** vira um campo de cor no painel. O de maior área é a cor principal.
- Material com **imagem** leva a imagem junto, até 512 × 512 (imagem maior é reduzida). A cor passa a **tingir** a imagem; branco deixa como é.
- Em nariz, orelha, mão e pé, material com nome `skin` acompanha a cor da pele.
- Cabelo sem imagem segue a cor do cabelo.

## Peça de um corpo só
Use `--only-this-body`. A peça não é ajustada para o outro corpo, e o app não a mostra nele.

```bash
./blender/import.sh female corset.glb shirt corset --title Corset --no-arms --only-this-body
```

- Por enquanto só pelo terminal. Na janela do app ainda não tem essa opção.
- Numa ficha de `.frand`, o campo é `"fits": ["female_body"]` (não testado com um corpo só).
- Quem veste a peça e troca de corpo fica sem ela.

## Modelo que não encaixa direto

| O modelo... | Use |
|---|---|
| é roupa sem manga | `--no-arms` |
| é nariz (ou outra peça costurada) feito para outro rosto | `--settle` |
| é roupa de tronco feita para outro corpo | [adapt_clothing.py](../../blender/scripts/adapt_clothing.py), antes de importar |
| é só uma íris | [import_iris.py](../../blender/scripts/import_iris.py) |

Exemplos prontos, com os comandos: [teste 25](testes/25-modelos-baixados.md). Modelo de outra pessoa: anote em [CREDITOS.md](../../CREDITS.md).

## Tirar uma peça
**Veio pronta em `.frand`:** apague o arquivo dela em `bevy_app/assets/frand/pieces/<part>/`.

**Importada ou guardada pelo Blender:** apague os dois arquivos dela (`.blend` e `.json`) em `blender/pieces/<part>/` e rode `./blender/update.sh`. A ficha que usava a peça abre com a de fábrica e mostra um aviso.
