# Teste 15: partes em módulos, pares separados e olho leve (02/12/2026)

**Resposta: funciona** nos dois corpos, no Blender e no Bevy.

**Um arquivo por parte**, em `blender/partes/` (substitui `propriedades.json`, `roupas.json` e `cabelos.json`):

```json
{ "nome": "Olho", "aba": "Rosto", "ordem": 20, "lados": true, "padrao": "anime",
  "campos": { "iris": { "nome": "Íris", "campos": { "cima": { "nome": "Cor em cima", "tipo": "cor", "padrao": "#0C4A50", "material": "iris", "canal": "cima" } } } },
  "variantes": { "anime": {}, "bravo": { "campos": { "iris": { "campos": { "cima": { "padrao": "#7A0A05" } } } } } } }
```

| Quero | No arquivo |
|---|---|
| campo em todas as peças da parte | `campos` da parte |
| campo só de uma peça, ou padrão diferente | `campos` dentro da peça |
| tirar um campo de uma peça | `null` |
| grupo dentro de grupo | `campos` dentro de um campo |
| usar um padrão pronto | `"movimento"` ou `{"usa": "movimento", "padrao": 2}` (de `_padroes.json`) |
| copiar outra cor enquanto desligado | `"segue": "cabelo-base.cor"`, `".cor"` ou `"pele"` |
| lados separados | `"lados": true` |
| outra aba | `"aba": "Acessórios"` |

- O painel (Blender e Bevy) não conhece nenhuma parte pelo nome: lê tudo do arquivo.
- Campo que a peça não tem como usar não aparece (força do movimento só em cabelo que balança).
- Depois de mudar um arquivo é preciso gerar de novo (cenas e exportação).
- **Pares:** olho, sobrancelha, orelha, mão e pé têm "Os dois", "Esquerdo" e "Direito" (do personagem).
- **Campos novos:** unhas, cor do gancho, do casco, do bloco, da orelha de robô, do nariz e da mão de bola, cor de cada parte do cabelo, força do movimento de cada parte do cabelo.
- **Ficha, versão 2:** tudo em `partes`. Lados iguais: `olho`. Diferentes: `olho_E` e `olho_D`. A versão 1 não abre mais; as 7 fichas foram convertidas.

**Olho leve:** as cores do olho viraram uma imagem de 64×64 (a paleta). Cada cor é um quadradinho e a íris é uma faixa em degradê. Os 9 pedaços viram um só. A boca e a borda da sobrancelha usam o mesmo jeito.

| 40 bonecos, medidos na mesma hora | Antes | Depois |
|---|---|---|
| tempo por quadro | 7,05 ms | 6,0 a 6,2 ms |
| desenhos por quadro | 2.521 | 2.052 |

**Aprendizados**
- Material por lado (`paleta_olho_E`, `paleta_olho_D`) é o que deixa cada lado ter a sua cor, sem nada especial no motor.
- O brilho precisa ser multiplicado na cor linear, antes de virar imagem. Se não, fica mais fraco.
- Unha: pegar só a pele do dedo (pelos pesos dos ossos), ajustar uma curva lisa e subir até nenhum ponto da pele furar.
- O elástico das twintails estava sem sombra; agora tem.

**Conferido:** 42 peças sem fresta; 7 fichas iguais byte por byte no Blender e no Bevy; ida e volta com lados diferentes; 29 testes do Rust; numa cópia, mudar só o JSON trocou padrão, tirou campo e criou aba. Das 753 fotos paradas comparadas (sem as twintails), 4 mudaram mais que 5 pontos: 2 do chanel feminino (diferença antiga, já vista) e 2 da conferência por cor (até 24 pontos). As twintails mudaram pela sombra do elástico. Trocar de corpo 12 vezes não deixa sobra.

**Não conferido:** clicar no painel com o mouse; o painel do Blender aberto na tela (só por script); todas as misturas de peças por lado.

Fotos: `bevy_teste/fotos/20_pares_e_cores.png`, `21_painel_por_campos.png`.
