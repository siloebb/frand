# Importar peça

Serve para `.glb`, `.gltf`, `.fbx`, `.obj` e `.blend`. A peça é feita em cima de **um** corpo; no outro ela se ajusta sozinha (ou fica de fora, se for [de um corpo só](#peça-de-um-corpo-só)).

## Arquivo .frand (não precisa do Blender)
**Para importar:** aba **Importar** → escolha o `.frand` → **Importar**. Ele já vem com nome, lugar, cores e foto.

**Para criar, pelo Blender:** preencha **Importar peca** no painel, selecione as malhas e clique em **Exportar .frand**.

**Para criar, pelo terminal:** escreva uma ficha e rode o comando. Os campos da ficha estão no começo de [frand.py](../../blender/scripts/frand.py).

```json
{ "nome": "Capa real", "slot": "costas", "feita_para": "male_body", "balanca": { "parte_de_baixo": 0.85 },
  "campos": [ { "material": "Barra", "nome": "Barra dourada", "padrao": "#E0B020" } ] }
```

```bash
/Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup -P blender/scripts/frand.py -- capa.glb capa.json capa.frand
```

## Modelo 3D direto no app (precisa do Blender)
1. Abra o app e vá na aba **Importar**.
2. Escolha o arquivo, o nome e onde a peça vai. Escolha antes o corpo para o qual ela foi feita.
3. Clique em **Importar**. Em uns 5 segundos ela já aparece vestida.

O Blender ajusta a peça por trás. O mesmo pelo terminal:

```bash
./blender/importar.sh masculino arquivo.glb chapeu meu_chapeu --titulo "Meu chapéu"
```

## Pelo Blender
1. Abra a cena do corpo:

```bash
/Applications/Blender.app/Contents/MacOS/Blender blender/partes_teste.blend --python blender/scripts/painel_pecas.py
```

2. Aperte `N`, abra a aba **Pecas** e vá até **Importar peca**.
3. **Trazer arquivo** (ou modele ali mesmo). Ponha a peça no lugar, em cima do corpo parado.
4. Escolha a parte, escreva o nome, selecione as malhas e clique em **Guardar como peca**.
5. Feche o Blender e refaça os corpos (uns 15 segundos):

```bash
./blender/atualizar.sh
```

6. Abra o Bevy de novo. A peça já aparece no painel.

**Cuidado:** o passo 5 refaz a cena do corpo. Guarde o seu modelo original em outro arquivo.

## Pelo terminal
Quando o modelo já está no lugar:

```bash
/Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup blender/partes_teste.blend -P blender/scripts/importar_peca.py -- arquivo.glb chapeu meu_chapeu --titulo "Meu chapéu"
```

As opções (escala, giro, lugar, osso...) estão no começo de [importar_peca.py](../../blender/scripts/importar_peca.py).

## O que cada tipo pede

| Parte | Como gruda | O que a malha precisa |
|---|---|---|
| Camisa, calça, calçado, luva | dobra junto com a pele | ficar por fora do corpo |
| Cabelo, chapéu, óculos | presa na cabeça | nada |
| Costas | presa no osso `Spine2` | nada |
| Nariz, orelha, mão, pé | costurada no corpo | um buraco virado para o corpo; orelha, mão e pé: só o lado esquerdo dele (x > 0) |
| Sobrancelha | presa na cabeça; anda junto com o olho | só o lado esquerdo dele (x > 0), encostada na testa ([teste 23](testes/23-sobrancelha-importada.md)) |
| Olho, boca | ainda não dá | precisam das formas de piscar e falar |

- O campo **Osso** troca o jeito de grudar: `corpo` (dobra com a pele) ou um osso, como `LeftHand`.
- Os dois pares: luva e calçado vêm com os dois lados na mesma malha.

## Balanço
No painel, campo **Balanco**:

| Escolha | O que acontece |
|---|---|
| Decide sozinho | cabelo que cai e saia balançam; o resto fica duro |
| Nao balanca | peça dura |
| Parte de baixo | você diz quanto da altura fica solto (bom para capa) |

- **Para escolher ponto a ponto:** no Blender, crie na malha um grupo de vértices chamado `balanca` com o que deve soltar. Ele manda mais que as três escolhas, menos "Nao balanca".
- O grupo se perde em `.glb` e `.fbx`. Guarde direto pelo painel ou use `.blend`.
- **Pelo terminal:** `--balanca nao` ou `--balanca 0.85`.
- **Força:** aparece no painel da peça, no Bevy.
- **Ajuste fino:** no `.json` da peça, por exemplo `"balanca": {"freq": 1.3, "amortece": 0.38, "cone": 36}`. `freq` maior = mais rápido; `cone` = até quantos graus abre. Depois rode `./blender/atualizar.sh`.

## Cores e imagens
- Cada **material** vira um campo de cor no painel. O de maior área é a cor principal.
- Material com **imagem** leva a imagem junto, até 512 × 512 (imagem maior é reduzida). A cor passa a **tingir** a imagem; branco deixa como é.
- Em nariz, orelha, mão e pé, material com nome `pele` acompanha a cor da pele.
- Cabelo sem imagem segue a cor do cabelo.

## Peça de um corpo só
Use `--so-neste-corpo`. A peça não é ajustada para o outro corpo, e o app não a mostra nele.

```bash
./blender/importar.sh feminino corpete.glb camisa corpete --titulo Corpete --sem-bracos --so-neste-corpo
```

- Por enquanto só pelo terminal. Na janela do app ainda não tem essa opção.
- Numa ficha de `.frand`, o campo é `"serve_em": ["female_body"]` (não testado com um corpo só).
- Quem veste a peça e troca de corpo fica sem ela.

## Modelo que não encaixa direto

| O modelo... | Use |
|---|---|
| é roupa sem manga | `--sem-bracos` |
| é nariz (ou outra peça costurada) feito para outro rosto | `--assenta` |
| é roupa de tronco feita para outro corpo | [adapta_roupa.py](../../blender/scripts/adapta_roupa.py), antes de importar |
| é só uma íris | [importar_iris.py](../../blender/scripts/importar_iris.py) |

Exemplos prontos, com os comandos: [teste 25](testes/25-modelos-baixados.md). Modelo de outra pessoa: anote em [CREDITOS.md](../../CREDITOS.md).

## Tirar uma peça
Apague os dois arquivos dela (`.blend` e `.json`) em `blender/pecas/<parte>/` e rode `./blender/atualizar.sh`. A ficha que usava a peça abre com a de fábrica e mostra um aviso.
