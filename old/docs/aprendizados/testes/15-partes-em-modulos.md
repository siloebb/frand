# Teste 15: partes em módulos, pares separados e olho leve (02/12/2026)

**Resposta: funciona** nos dois corpos, no Blender e no Bevy.

**Um arquivo por parte**, em `blender/parts/` (substitui `propriedades.json`, `clothes.json` e `hairs.json`):

```json
{ "name": "Eye", "tab": "Face", "order": 20, "sides": true, "default": "anime",
  "fields": { "iris": { "name": "Íris", "fields": { "top": { "name": "Color at top", "kind": "color", "default": "#0C4A50", "material": "iris", "channel": "top" } } } },
  "variants": { "anime": {}, "angry": { "fields": { "iris": { "fields": { "top": { "default": "#7A0A05" } } } } } } }
```

| Quero | No arquivo |
|---|---|
| campo em todas as peças da parte | `fields` da parte |
| campo só de uma peça, ou padrão diferente | `fields` dentro da peça |
| tirar um campo de uma peça | `null` |
| grupo dentro de grupo | `fields` dentro de um campo |
| usar um padrão pronto | `"motion"` ou `{"uses": "motion", "default": 2}` (de `_defaults.json`) |
| copiar outra cor enquanto desligado | `"follows": "hair-base.color"`, `".color"` ou `"skin"` |
| lados separados | `"sides": true` |
| outra aba | `"tab": "Acessórios"` |

- O painel (Blender e Bevy) não conhece nenhuma parte pelo nome: lê tudo do arquivo.
- Campo que a peça não tem como usar não aparece (força do movimento só em cabelo que balança).
- Depois de mudar um arquivo é preciso gerar de novo (cenas e exportação).
- **Pares:** olho, sobrancelha, orelha, mão e pé têm "Os dois", "Esquerdo" e "Direito" (do personagem).
- **Campos novos:** unhas, cor do gancho, do casco, do bloco, da orelha de robô, do nariz e da mão de bola, cor de cada parte do cabelo, força do movimento de cada parte do cabelo.
- **Ficha, versão 2:** tudo em `parts`. Lados iguais: `eye`. Diferentes: `eye_L` e `eye_R`. A versão 1 não abre mais; as 7 fichas foram convertidas.

**Olho leve:** as cores do olho viraram uma imagem de 64×64 (a paleta). Cada cor é um quadradinho e a íris é uma faixa em degradê. Os 9 pedaços viram um só. A boca e a borda da sobrancelha usam o mesmo jeito.

| 40 bonecos, medidos na mesma hora | Antes | Depois |
|---|---|---|
| tempo por quadro | 7,05 ms | 6,0 a 6,2 ms |
| desenhos por quadro | 2.521 | 2.052 |

**Aprendizados**
- Material por lado (`palette_eye_L`, `palette_eye_R`) é o que deixa cada lado ter a sua cor, sem nada especial no motor.
- O brilho precisa ser multiplicado na cor linear, antes de virar imagem. Se não, fica mais fraco.
- Unha: pegar só a pele do dedo (pelos pesos dos ossos), ajustar uma curva lisa e subir até nenhum ponto da pele furar.
- O elástico das twintails estava sem sombra; agora tem.

**Conferido:** 42 peças sem fresta; 7 fichas iguais byte por byte no Blender e no Bevy; ida e volta com lados diferentes; 29 testes do Rust; numa cópia, mudar só o JSON trocou padrão, tirou campo e criou aba. Das 753 fotos paradas comparadas (sem as twintails), 4 mudaram mais que 5 pontos: 2 do chanel feminino (diferença antiga, já vista) e 2 da conferência por cor (até 24 pontos). As twintails mudaram pela sombra do elástico. Trocar de corpo 12 vezes não deixa sobra.

**Não conferido:** clicar no painel com o mouse; o painel do Blender aberto na tela (só por script); todas as misturas de peças por lado.

Fotos: `bevy_app/photos/20_pairs_e_colors.png`, `21_panel_by_fields.png`.
