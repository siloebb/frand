# Aprendizados do criador de personagem

O que testamos, o que funcionou e como. Um bloco por teste, o mais novo em cima.

## Objetivos e situação

| # | Objetivo | Situação |
|---|---|---|
| 1 | Trocar partes do corpo por malha | ✅ provado no Blender (teste 1) e no Bevy (teste 3) |
| 2 | UV modular (cada peça traz a sua) | 🟡 a íris é pintada em camadas e aceita PNG (teste 16); olho, boca e borda da sobrancelha usam a UV numa paleta própria (teste 15); falta textura nas outras peças |
| 3 | Shape keys (olho e boca) | ✅ piscar e falar (testes 2 e 3); sobrancelhas e 10 expressões (teste 12) |
| 4 | Controles de corpo (sliders) | ✅ 13 controles, no Blender e no Bevy (teste 5) |
| 5 | Ossos/animação reutilizáveis | 🟡 todas as peças seguem o mesmo esqueleto; os dois corpos têm ossos com os mesmos nomes; falta tocar a animação de um no outro |
| 6 | Trocar roupas | ✅ 9 roupas nos dois corpos, no Blender e no Bevy (teste 8) |
| 7 | Spring bones (roupa e cabelo) | ✅ saia (teste 9) e cabelo (teste 11) balançam no Bevy |
| 8 | Cor de pele | ✅ uma cor para todas as peças de pele, no Blender e no Bevy; a sombra acompanha (teste 18) |
| 9 | Animação com textura | ⬜ |

## Decisões
- Dois corpos: **masculino** e **feminino**, cada um com seu arquivo em `blender/corpos/`.
- Os `.blend` originais em `assets/` não são alterados; tudo é gerado por script em `blender/`.
- Runtime previsto: Bevy. Primeiro provamos tudo no Blender.
- No Bevy as peças ficam **separadas** (não precisa colar). No Blender elas são coladas só para a luz bater certo.
- Visual: **cel shading com contorno** aprovado, feito no Bevy; o modo normal continua disponível no painel.
- **Não fazer cel shading no Blender** (o usuário achou gambiarra). Para registro: o comum lá é `Shader to RGB` + `Color Ramp` no Eevee para a sombra (não vai no `.glb`) e `Solidify` com normais viradas para o contorno (vai, porque vira malha). A cabeça de estudo só tem cor chapada sem luz + cópia preta virada do avesso.
- **Depender pouco do Bevy:** o que der nasce no Blender e vai no `.glb` (ou num arquivo de dados ao lado). O Bevy é o visualizador.
- **Configuração por arquivo, em três partes:** *personagem* (o que foi escolhido, ✅ feito), *corpo* (malha base, divisões e encaixes, ✅ feito) e *partes* (peças e campos de cada uma, ✅ feito no teste 15).
- **Bordas dos encaixes: marcar na malha com nome** (grupo de vértices, ex.: `borda_olho_E`). Não guardar números de vértice: mudam quando a malha é editada.
- Versões usadas: Blender 5.3.0, Bevy 0.20.1, bevy_egui 0.43.1.

## Meta para o futuro
O usuário quer chegar a algo **tão bom quanto o VRoid, ou melhor**. Não é para agora.

## Pendências das roupas e do cabelo
**Otimização** (feita no teste 10; o que sobrou)
- [ ] Carregar só as peças em uso. Medido: com 40 bonecos ganha 0,6 ms por quadro. Fica para quando houver muitas peças.

**Acabamento**
- [ ] A luva troca a mão escolhida por uma mão comum (o gancho some).
- [ ] Regata: cobre um pouco do ombro e tem uma frestinha na axila, atrás.
- [ ] A barra da camisa feminina ondula de leve.
- [ ] Olhar mais misturas de roupas (hoje: 4 conjuntos).
- [ ] Cabelo: a orelha comprida (elfo) atravessa as mechas do chanel e do longo.
- [x] Cabelo: os braços empurram o cabelo comprido (teste 17).
- [ ] Braços: a mão ainda entra na saia perto da cintura (até 2,3 cm); o `longo` masculino girando ainda entra até 1,9 cm.
- [ ] Braços: às vezes a mecha dá um pulinho de um quadro quando o braço encosta.
- [ ] Braços: mão grande, gancho e manga grossa empurram como a mão e o braço comuns.
- [ ] Braços: testar com braço levantado (falta animação).
- [ ] Rosto: no corpo feminino, com a boca "sorriso", a expressão de boca fechada deixa uma manchinha de sombra no queixo.
- [ ] Luva e calçado ainda mudam nos dois lados juntos (a pele que eles escondem também é por par).
- [ ] Olho: olhando bem para o lado, a beirada da íris fica um pouco serrilhada.
- [x] A sombra usa a cor da própria peça (teste 18).
- [ ] Contorno: ainda é uma cor só para tudo. Num fundo escuro quase some.
- [ ] Fundo e opções da aba Visual voltam ao padrão ao fechar o programa.

## Interface do Bevy (02/12/2026)

| Lugar | O que tem |
|---|---|
| Esquerda | corpo base e 6 abas: Ficha, Corpo, Rosto, Cabelo, Roupa, Visual |
| Embaixo | movimentos (andar, piscar, falar, virar, balanço) e câmera |
| Centro | só o boneco, sem nada por cima |

- Código em `bevy_teste/src/painel.rs`.
- O boneco tem a própria câmera, que ocupa só o meio. A interface usa outra câmera, por cima.
- Aba, parte, peça e campo novos aparecem no painel sozinhos. O nome com acento vai no JSON da parte (`nome`).
- Para conferir o layout: `FOTO_UI=/tmp cargo run --offline` fotografa cada aba e fecha.

Foto: `bevy_teste/fotos/14_interface.png`.

## Teste 18: sombra da cor da peça e fundo (03/12/2026)

Fotos: [sombra antes/depois](../bevy_teste/fotos/24_sombra_da_peca.png), [fundos](../bevy_teste/fotos/25_fundos.png), [painel](../bevy_teste/fotos/26_painel_fundo.png).

**Sombra** (`cel.rs`, função `sombra`)
- Sai da cor da peça, calculada em OKLCH (espaço de cor que separa claridade, vivacidade e tom): claridade × 0,81, um pouco mais viva.
- O tom gira: pele puxa para o rosado, amarelo para o laranja, verde-azulado e azul para o violeta. Vermelho e verde quase não mudam. Cor escura gira menos.
- Branco e cinza ganham um azulado leve. Pele bem clara cora.
- Se a cor não existe na tela, perde vivacidade até caber.
- O shader agora recebe a **cor** da sombra, e não um multiplicador (multiplicando, vermelho puro nunca ganharia azul).
- Painel: "Força da sombra" (0 a 2). Desligando "Sombra da cor de cada peça", volta a cor única de antes.
- Girar o tom todo para o violeta por uma onda só não serviu: o amarelo ficava oliva.
- Limite: a conta é feita uma vez por material. Quando a roupa tiver textura, ela precisa ir para o shader.

**Fundo** (`fundo.rs`, `fundo.wesl`)
- Uma cor, degradê de duas cores ou imagem. Prontos em `assets/fundos.json`; imagens em `assets/fundos` (PNG ou JPG).
- É um retângulo na tela, no fundo da profundidade; acompanha o espaço que sobra do painel.
- A imagem cobre a tela sem esticar (corta a sobra). Se tiver transparência, o degradê aparece atrás.
- O degradê mistura como o olho vê e tem um grão de meio tom, para não virar listras.
- Imagem estragada: aparece a cor lisa.
- `blender/scripts/fundos.py` (só Python) cria as duas imagens de exemplo.

**Erros que ensinaram**
- Shader com `import` errado **não** é erro no Bevy: é um alerta, e a malha some. Procurar `unresolved import` no log. O caminho é `bevy_pbr::render::`.
- O seletor de cor do egui arredonda a cor mesmo parado. Só aceitar o valor quando `changed()`.

**Conferido:** 39 testes do Rust. Com a sombra antiga, 278 fotos: no máximo 9 pontos diferentes por foto (bordas). 7 fichas iguais byte por byte. 12 trocas de corpo sem sobra. 40 bonecos: 5,7 → 6,0 ms (uma medida antes, duas depois).
**Não testado:** clicar com o mouse nas opções novas, imagem JPG, olho que brilha em fundo branco.

## Teste 17: braços empurram cabelo e saia (02/12/2026)

Funcionou. Braço, antebraço e mão de cada lado viraram cápsulas (`colisores` com `"braco": true`), medidas na pele pelo Blender. Cada junta de cabelo leva a grossura da mecha (`raio`). O empurrão é calculado no motor (`mola.rs`).

**O que foi preciso**

| Problema | Solução |
|---|---|
| O limite das coxas (nunca empurrar mais que o repouso) não serve: o braço entra no repouso | o limite é a distância **com o corpo parado na pose do arquivo** (`longe`); parado, nada sai do lugar |
| A mecha passava entre duas juntas | a conta é entre o pedaço de mecha e o braço, não só na junta |
| A mecha pulava para o outro lado (até 6 cm num quadro) | enquanto encosta, ela lembra de que lado está (`lado`) |
| Tranco perto da raiz | ali empurra pouco; e há velocidade máxima (`TRANCO`) |
| A mecha dobrava como um cotovelo | parte do empurrão sobe para a junta de cima (`SOBE` = 0,55; com 0,7 o `longo` tremia) |
| Movimento em 0% deve ficar duro | o empurrão acompanha a força até 100% |

**Medido** (todo quadro, forças 100% a 250%; "dentro" = mais de 3 mm)

| | Antes | Agora |
|---|---|---|
| Twintails masculino andando | 1,99%, até 4,3 cm | 0% |
| Twintails masculino girando | 2,91%, até 10,6 cm | 0%, até 0,3 cm |
| Twintails feminino girando | 2,59%, até 9,0 cm | 0%, até 0,1 cm |
| Longo masculino andando | 10,25%, até 3,3 cm | 0% |
| Longo masculino girando | 5,47%, até 3,6 cm | 1,13%, até 1,9 cm |
| Longo feminino andando / girando | 5,26% / 3,65% | 0% / 0% |
| Saia (4 casos) | 0,21 a 0,64% | 0,15 a 0,27% |

- 40 personagens: 6,1 → 6,4 ms por quadro (mesma hora; medido com `SOBE` = 0,7, antes do ajuste final). Fotos paradas idênticas.

**Limites**
- A mão ainda entra até 2,3 cm na saia feminina e 0,9 cm na masculina; ali o pano quase não mexe, por estar perto da cintura.
- `longo` masculino girando rápido: ainda entra até 1,9 cm por instantes.
- Às vezes a mecha dá um pulinho de um quadro ao encostar (cabelo longo: até 1,3 cm; saia: 1 caso de 1,9 cm em 20.880 medidas).
- As cápsulas usam a mão padrão: mão grande ou gancho empurram como a padrão. Mangas grossas não contam.
- Só há a animação de andar parado e o giro; braços levantados não foram testados.

Foto: `bevy_teste/fotos/23_bracos_cabelo.png`.

## Teste 16: desenho na íris e formas de pupila (02/12/2026)

**Resposta: funciona** nos dois corpos e nos quatro olhos, no Blender e no Bevy.

- **Pôr um desenho seu:** salve um PNG (8 bits) em `blender/desenhos/iris/` ou `blender/desenhos/pupila/` e gere de novo. O nome do arquivo vira opção no painel. Colorido, cinza, com ou sem transparência, de qualquer tamanho.
- **Cor do desenho:** multiplica as cores do PNG. Branco = cores originais. Os de fábrica são brancos, para aceitar qualquer cor.
- **De fábrica** (feitos por `blender/scripts/desenhos.py`): íris com raios, anéis, brilhos, espiral, estrela, coração e pétalas; pupila redonda, gato, fenda, estrela, coração, losango e cruz.
- **Pupila:** forma, cor e tamanho (0,4 a 1,8). "Nenhum" tira a pupila.

**Como:** a íris, que eram 4 discos empilhados, virou um disco só com uma imagem pintada em camadas. A ordem está em `blender/partes/olho.json`, em `pinturas`. O formato das camadas está explicado em `blender/scripts/partes.py`. A mesma conta está no Blender (`camada`) e no Bevy (`Camada::ponto`).

**Aprendizados**
- No Bevy, trocar os pontos de uma imagem que já existe só atualiza o tamanho maior. As versões reduzidas (para ver de longe) ficam velhas. Solução: criar uma imagem nova a cada mudança.
- Sem versões reduzidas, a íris pintada pode cintilar de longe. A redução para quando um quadradinho da paleta teria menos de 4 pontos, para uma cor não vazar na outra.
- Apagar um PNG de `blender/desenhos` tira a opção, mas a cópia em `bevy_teste/assets/desenhos` precisa ser apagada à mão (sobrar não atrapalha).

**Conferido:** 42 peças sem fresta; 7 fichas iguais byte por byte; ida e volta com desenho; 32 testes do Rust; PNG colorido e cinza de teste nos dois programas; olho padrão olhado lado a lado com o de antes (normal, brilho, olhar, expressões). Com 40 bonecos: 5,7 ms por quadro; a versão de antes do olho leve deu 6,8 na mesma hora.

**Não conferido:** escolher os desenhos com o mouse; desenho muito grande (acima de 256 pontos perde detalhe, porque a íris tem 192×256).

Foto: `bevy_teste/fotos/22_iris_desenhos.png`.

## Teste 15: partes em módulos, pares separados e olho leve (02/12/2026)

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

## Teste 14: força do movimento e twintails (02/12/2026)

**Resposta: funciona.** Dá para escolher quanto o cabelo e a saia balançam.

- **Força do movimento:** propriedade do cabelo (`cabelo.movimento`) e da saia (`calca.movimento`), de 0 a 2,5. Vai na ficha.

| Valor | O que acontece |
|---|---|
| 0 | duro, acompanha o corpo |
| 1 | de fábrica, igual a antes |
| 2 | balança o dobro |
| 2,5 | máximo |

- **Como:** a cada passo, o ponto é levado junto com o corpo em `1 - força` do que o corpo andou. Assim muda o tamanho do balanço, e a rapidez continua a mesma. Acima de 1 o limite de abertura (cone) também cresce.
- **Twintails:** variante nova de `cabelo-tras` e penteado pronto. São 3 mechas por lado, com 5 ou 6 juntas, e vão até a canela.
- Novidades na receita do cabelo: `sobe` (a mecha sobe antes de cair), `passos` e `elastico` (anel de cor própria, `cabelo.elastico`).
- A força é só do motor. No Blender ela aparece e vai na ficha, mas nada se mexe.

**Conferido:** 917 fotos; das 753 paradas, nenhuma mudou mais que 4 pontos. Com força 1 a saia balança igual a antes (26 de 27 fotos; a outra é a primeira da rodada, que começa de um estado diferente). Ficha igual na ida e na volta; 25 testes do Rust. 40 bonecos: 7,5 ms por quadro com twintails, 7,3 com rabo.

**Não conferido:** mexer no controle com o mouse; twintails com todas as franjas e roupas.

Fotos: `bevy_teste/fotos/18_twintails.png`, `19_forca_movimento.png`.

## Teste 13: propriedades, olho bonito e incandescência (02/12/2026)

**Resposta: funciona** nos dois corpos e nos quatro olhos com forma.

**Propriedades** (`blender/propriedades.json`): o que cada parte deixa mudar.

```json
"borda": {"nome": "Segunda cor", "tipo": "cor_opcional", "padrao": null, "liga": "#000000", "material": "sobrancelha_borda", "segue": "tecido_sobrancelha"}
```

| Campo | O que é |
|---|---|
| tipo | `cor`, `numero` (com min e max) ou `cor_opcional` (pode ficar desligada) |
| material | o que ela pinta (pode ser mais de um, separados por vírgula) |
| canal | `cor` (normal), `cima` e `baixo` (degradê) ou `brilho` |
| segue | desligada, copia a cor deste material |

- Hoje: 10 no olho, 1 na sobrancelha (a segunda cor) e 3 na boca.
- Painel do Blender, painel do Bevy e ficha leem a lista sozinhos. Propriedade nova num material que já existe não precisa de código.
- A ficha guarda só o que saiu do padrão, em `propriedades`.

**O olho**
- Camadas, de trás para a frente: branco, sombra da pálpebra, aro, íris em degradê, luz de baixo, pupila, dois reflexos, cílio e risquinho da pálpebra.
- **Degradê:** imagem de 4×64 pintada com as duas cores; a UV da íris percorre de baixo para cima. É textura comum de glTF, então serve em qualquer motor.
- **Incandescência:** a cor passa de 1 e o bloom do Bevy faz o clarão. Sem incandescência o bloom nem liga.
- **Olhar:** 4 shape keys (esquerda, direita, cima, baixo), na aba Rosto, em "Ajuste fino".

**Sobrancelha de duas cores**, como na cabeça de estudo (miolo rosa, borda preta): a borda é um material próprio. Com uma cor só, ela copia a primeira.

**Aprendizados**
- Camadas quase encostadas furam umas às outras. A sombra precisa acompanhar o fundo branco, com 0,0005 de folga.
- Ponta de faixa: todas as linhas se juntam num ponto e pousam na pele. Se não, sobra ponta quadrada flutuando.
- Sem cel shading a pele clara passa de 1 e o bloom pega nela: o limite sobe de 1 para 2,2 nesse modo.
- `sin(pi)` pode dar um tiquinho negativo, e potência disso vira número complexo: travar em zero.
- **No teste de fotos, a ordem dos sistemas precisa ser fixa.** Sistema novo mudou a ordem e as fotos do balanço mudaram. Com a ordem fixa, repetir dá foto idêntica.

**Conferido**
- 42 peças sem fresta; peças separadas e coladas iguais (diferença máxima de 5 em 255 num ponto); 7 fichas iguais, byte por byte, no Blender e no Bevy; 23 testes do Rust; ficha estragada só avisa.
- 861 fotos tiradas. As do balanço mudaram pela ordem dos sistemas (os dados das molas são iguais). As outras não foram comparadas ponto a ponto no rosto, porque o olho mudou; o rosto foi olhado em folhas de fotos.
- **Custo:** com 40 bonecos, 7,2 ms por quadro, contra 5,65 da versão de antes das sobrancelhas, medidas na mesma hora. São mais pedaços para desenhar: 2.120 → 2.524.

**Não conferido:** abrir os menus "Cores e detalhes" e "Ajuste fino" com o mouse; a incandescência na janela (só nas fotos de teste); o custo com a incandescência ligada.

Fotos: `bevy_teste/fotos/16_olhos.png`, `17_fichas_olhos.png`.

## Teste 12: sobrancelhas e expressões (02/12/2026)

**Resposta: funciona** nos dois corpos, nos quatro olhos com forma e nas três bocas com forma. (As peças "liso" e "lisa" não têm o que mexer.)

| O que | Opções |
|---|---|
| Sobrancelha | **normal**, fina, grossa, reta, arqueada, curtinha, nenhuma; cor própria ou igual à do cabelo |
| Expressões prontas | neutro, feliz, rindo, triste, bravo, furioso, susto, sono, piscadela, dúvida |
| Ajuste fino | 22 controles: 10 de olho e 6 de sobrancelha (um por lado) e 6 de boca |

**Onde fica**
- Receita: `blender/expressoes.json` (formas de boca, pálpebras, sobrancelhas e expressões prontas). **Expressão pronta nova se faz só nesse arquivo**; o Bevy lê a lista.
- Blender: `montar_partes.py` (olho e boca), `sobrancelhas.py`, painel (drivers e botões). Bevy: `expressao.rs`.
- A expressão vai na ficha, em `rosto`. Piscar e fala não vão: são passageiros.

**Como as coisas se misturam** (a mesma conta nos drivers do Blender e no Bevy)
- Pálpebras do mesmo lado, somadas, não passam de 1, e somem enquanto o olho pisca.
- O olho feliz já está fechado, então não pisca.
- A boca da expressão perde 60% da força enquanto fala: fala sorrindo, mas a sílaba aparece.
- No Bevy a expressão nova entra aos poucos (uns 0,2 s).

**Aprendizados**
- A sobrancelha é vestida como uma roupa (troca, cor e ficha de graça) e tem shape keys como uma peça.
- Ela é medida a partir do centro do olho e encosta no rosto por raio. Por isso a mesma receita serve nos dois corpos.
- O formato da expressão troca a boca inteira. Meia força numa boca que já é aberta deixa a boca meio aberta: por isso existe `boca_reta`, usada com força 1.
- Olho fechado em arco: o cílio precisa seguir o arco de verdade (pela normal da curva) e encostar na pele dos dois lados. Deslocado só para cima, de lado viram duas linhas.
- Pálpebra que desce deve mover o cílio sem encolher a grossura dele.
- O peso de cada shape key é calculado **uma vez por quadro**, não uma vez por peça. Com a conta por peça, 40 bonecos iam de 5,5 para 6,7 ms.
- Drivers: conta simples (`v0/max(1,v0+v1)*(1-p)`) roda sem liberar Python no Blender.

**Conferido**
- 42 peças sem fresta; 7 fichas iguais, byte por byte, no Blender e no Bevy; 19 testes do Rust.
- 521 fotos antigas: só as fichas mudaram (ganharam expressão e sobrancelha). A exceção são até 11 pontos no topo do chanel feminino; a malha é igual byte por byte, e a causa provável (não confirmada) é a ordem de desenho de mechas sobrepostas.
- 40 bonecos: 5,7 ms por quadro (antes 5,5). Trocar de corpo 12 vezes não acumula nada.

**Não conferido:** as expressões com todas as misturas de franja; a janela com o mouse (só fotos da aba Rosto, com o "Ajuste fino" fechado).

Fotos: `bevy_teste/fotos/15_expressoes.png`, `blender/fotos/15_expressoes.png`.

## Teste 11: cabelo (02/12/2026)

**Resposta: funciona.** O cabelo tem 4 partes que se misturam, nos dois corpos.

| Parte | Opções (a de fábrica em negrito) |
|---|---|
| base | **normal**, rente, repicada |
| frente | **lado**, reta, repicada, curta |
| lados | **curto**, repicado, chanel, longo, fino |
| tras | **curto**, repicado, chanel, longo, rabo |

- Toda parte também aceita `nenhuma`. As quatro sem nada deixam careca.
- **Penteados prontos** escolhem as quatro de uma vez: curto, repicado, chanel, longo e rabo.
- **Cor:** o painel pinta o cabelo todo. Na ficha cada parte tem a sua cor, então dá para ter franja de outra cor (ver a fada).
- Chanel, longo e rabo balançam.

**Como nasce** (`blender/cabelos.json` é a receita, `blender/scripts/cabelos.py` monta)
1. O script mede a cabeça em todas as direções, pulando as orelhas.
2. A base veste a cabeça, até a linha do cabelo que a receita manda.
3. As outras partes são mechas grossas por cima.
4. As mechas compridas caem soltas e ganham ossos de mola, iguais aos da saia.

Tudo é medido em ângulos em volta da cabeça. Por isso a mesma receita serve nos dois corpos.

Por dentro, cada parte é mais uma "roupa" (`cabelo-base`, `cabelo-frente`...): usa a mesma troca, ficha e painel.

**Ossos por malha** (`blender/scripts/enxuga_glb.py`)
O cabelo levou o esqueleto a 219 ossos, e toda malha carregava todos. Agora cada malha leva só os que usa (6 em média, 45 no máximo). Animação sem uso também sai do arquivo.

| 40 bonecos | Tempo por quadro |
|---|---|
| Antes do cabelo | 9,6 ms |
| Com os ossos do cabelo, sem enxugar | 13,4 ms |
| Enxugado, careca | 5,3 ms |
| Enxugado, cabelo longo e saia | 5,9 ms |

**Conferido**
- 521 fotos no Bevy sem erro; nas 388 que já existiam, no máximo 2 pixels diferentes.
- 5 penteados prontos e 4 misturas, olhados em foto nos dois corpos.
- Ossos do cabelo no Bevy x Blender, parados: diferença de 0,000001.
- As 7 fichas: o Bevy escreve igual ao arquivo do Blender.
- 12 trocas de corpo: nada acumula na memória.

**O que aprendemos**
- Só cortar a pele em linha reta deixa o cabelo com cara de touca (o projeto antigo já avisava). As mechas resolvem.
- Se cada face tem um pedaço próprio no mapa de textura, o Blender repete os vértices. Com o mapa contínuo, o arquivo caiu de 4,5 para 3,2 MB.

Fotos: `bevy_teste/fotos/12_cabelos_fichas.png` e `13_cabelos.png` (na segunda, as 4 últimas colunas são misturas).

## Teste 10: otimização das roupas (02/12/2026)

| O que mudou | Como |
|---|---|
| Pele sob a roupa some, inclusive tronco, quadril e braços | o Blender marca cada face do corpo com as roupas que a tampam (mapa `cobre`); o Bevy tira essas faces (`recorte.rs`) |
| Só um corpo carregado | o outro é carregado ao escolher e o antigo sai (`troca_corpo`) |
| Corpo escondido não anima mais | porque não fica mais carregado |

A pele só some a partir de 3 cm para dentro da barra. A saia não esconde a pele do quadril e das pernas: dá para ver por baixo.

**Medido** (camiseta, calça e sapato, corpo masculino, animando, no Mac M4 Pro)
| | Antes | Depois |
|---|---|---|
| Tempo por quadro, 1 boneco | 1,6 ms | 1,6 ms |
| Tempo por quadro, 40 bonecos | 11,4 ms | 9,6 ms (16% menos) |
| Triângulos, 1 boneco | 28.434 | 25.580 (10% menos) |
| Objetos na memória do jogo, 1 boneco | 947 | 616 |

O ganho de tempo vem de carregar um corpo só. Cortar a pele quase não muda o tempo, mas evita a pele furar a roupa.
Para medir: `cargo run --offline -- --mede 40`.

**Conferido**
- 96 fotos de cima e de baixo, com e sem o corte: nenhum buraco. A única diferença foi um risco escuro que vazava na borda da calça e sumiu.
- Pele furando a roupa: 0 nas 9 roupas e na saia balançando.
- 12 trocas de corpo seguidas (`--trocas`): os números de objetos e materiais não crescem.

**Limite conhecido:** a primeira vez que se usa uma combinação de roupas, o Bevy faz uma cópia do corpo cortado. Ela fica guardada até trocar de corpo.

## Teste 9: saia com spring bones (02/12/2026)

**Resposta: funciona.** A saia balança no Bevy, ao andar e ao virar, nos dois corpos.

| Onde | O que fica lá |
|---|---|
| `blender/roupas.json` (`mola`) | quantas correntes, alturas das juntas e os ajustes |
| `blender/scripts/molas.py` | cria os ossos e o lugar de repouso de cada um |
| `<corpo>.json` (`molas`, `colisores`) | o que o motor precisa ler |
| `bevy_teste/src/mola.rs` | só a conta do balanço |

**Como funciona**
1. A saia tem 12 correntes de 3 ossos, do quadril até a barra.
2. Cada osso tem um lugar de repouso: uma mistura dos ossos do corpo (quadril e coxas). Por isso serve com qualquer animação e qualquer medida de corpo.
3. No Bevy, o osso tenta voltar ao repouso com uma mola amortecida (1,7 balanço por segundo).
4. O comprimento é travado e há um limite em cone de 28°.
5. Uma cápsula em cada coxa empurra o pano para fora.

O `.glb` leva os ossos, mas **não** leva o balanço. No Blender a saia fica sempre no repouso.

**Dicas aproveitadas** (resumo do [vídeo](https://www.youtube.com/watch?v=L6kLCk-THBI) enviado pelo usuário; o vídeo em si não foi visto): mola amortecida com frequência de pêndulo, comprimento travado, cone, cápsulas nas pernas. **Para depois:** uma peça de baixo servir de casca para a de cima, e altura do chão para panos longos.

**Conferido**
- Saia parada no Blender: igual à de antes em repouso. Em pose, até 1 cm num corpo de 1 m, por causa dos ossos no lugar da mistura direta.
- Ossos da saia no Bevy x Blender, em repouso: diferença menor que 0,00001 em 5 poses de cada corpo.
- Pele furando a saia com o balanço ligado: 0 em 54 poses (normal, forte e gordo; andando e virando). Com a saia apertada de propósito, o medidor acusa 65%.
- A conta: parada não mexe, atrasa e volta, não explode com solavancos, parecida a 30 e a 120 quadros por segundo.
- O resto do personagem: nas 245 fotos de antes só mudaram as com saia (o resto, no máximo 2 pixels).

**O que aprendemos**
- Osso com a `raiz` de pai recebia a escala dela duas vezes: com a perna comprida a saia não descia. Sem pai, fica certo.
- Cada vértice aceita no máximo 4 ossos: a mistura entre a parte presa e a parte solta precisa caber nisso.

**Limites conhecidos**
- As correntes não sabem umas das outras: sem rugas e sem colisão do pano com ele mesmo.
- Braços e mãos também empurram a saia desde o teste 17.
- Não há gravidade separada: o repouso já é a saia caída. De cabeça para baixo ela não viraria.

Foto: `bevy_teste/fotos/11_saia.png`.

## Teste 8: roupas (02/12/2026)

**Resposta: funciona.** Um arquivo só (`blender/roupas.json`) gera as 9 roupas nos dois corpos.

| Tipo | Opções (a de fábrica em negrito) |
|---|---|
| camisa | **camiseta**, manga longa, regata |
| calca | **calca**, bermuda, saia |
| calcado | **sapato**, bota |
| luva | luva (de fábrica: **nenhuma**) |

**Como cada roupa nasce** (`blender/scripts/roupas.py`)
1. Copia um pedaço da pele do corpo.
2. Corta reto. O lugar do corte é medido pelos ossos (ex.: 72% do caminho entre ombro e cotovelo), por isso serve em qualquer corpo.
3. Afasta da pele, alisa e faz a barra.
4. Usa os mesmos pesos da pele: acompanha a animação e os controles de corpo sozinha.

**Pele escondida:** cada roupa diz em `cobre` o que some por baixo dela (a calça esconde a coxa, o sapato esconde o pé). Só entra ali o que fica 100% tampado.

**Na ficha:** campo `roupas`, com a peça e a cor de cada tipo. Ficha antiga, sem o campo, carrega com a roupa de fábrica.

**Conferido**
- Pele furando a roupa: 0% nas 9 roupas, nos 2 corpos, em 4 tipos de corpo × 5 quadros da animação.
- Fichas: o Bevy reescreve as 7 igualzinho ao arquivo do Blender. Nome ou cor errada só gera aviso.
- 245 fotos no Bevy sem erro. Nas 190 que já existiam (sem roupa), a pior tem 2 pixels diferentes.

**O que aprendemos**
- Roupa contra pele não basta: é preciso olhar **roupa contra roupa**. A barra da calça furava a bota e a manga furava a luva. A ordem, de dentro para fora, é: calça e luva, camisa e sapato, bota.
- A saia precisa começar com os pesos da pele e seguir a perna logo no alto (`segue`, `curva`). Sem isso a coxa fura quando a perna sobe.
- Para o medidor valer, a roupa tem que estar visível: roupa escondida não acompanha a pose, e o resultado sai errado.
- No painel do Blender, a função de mudar cor só aceita 2 argumentos e não pode devolver nada.

**Limites conhecidos**
- A luva esconde a mão escolhida: com gancho, aparece mão comum com luva.
- A roupa segue o corpo bem justa. A saia balança desde o teste 9.
- A regata cobre um pouco do ombro, tem uma frestinha na axila, atrás, e a barra da camisa feminina ondula de leve.
- O medidor não testa todas as combinações de roupas: 4 conjuntos foram olhados em foto.

Fotos: `blender/fotos/14_roupas.png`, `bevy_teste/fotos/10_roupas.png`.

## Teste 7: o corpo num arquivo e o corpo feminino (02/12/2026)

**Resposta: funciona.** O corpo feminino montou só com um arquivo novo, sem mexer no script: 42 peças, piscar, fala, animação e os 13 controles.

**Arquivo do corpo** (`blender/corpos/<nome>.json`)
| Parte | O que diz |
|---|---|
| `base` / `cena` | malha original / arquivo gerado |
| `divisoes` | alturas das partes (tornozelo, joelho, cintura, queixo...) |
| `encaixes` | centro, tamanho e número de pontos de nariz, boca, olho e orelha |

Mãos e pés não precisam de medida no arquivo além das divisões: a borda sai sozinha, pelas arestas da malha.

**Marcas com nome:** o corpo e as peças têm grupos de vértices `borda_olho_E`, `borda_mao_D` etc. São os vértices que precisam coincidir. Nenhum número de vértice vai para arquivo.

**Conferido**
- Masculino pelo arquivo novo = igual ao de antes: 44 malhas, diferença 0 em posição, luz, pesos, faces e shape keys.
- Frestas, usando só as marcas com nome: 0 em 22 corpos × 4 quadros × 42 peças, no masculino e no feminino.
- Ossos no Bevy x Blender no feminino: 0,00007 da altura no pior caso.
- 197 fotos no Bevy sem erro; nas 166 que já existiam, 4 pixels de diferença no total.
- Fichas com corpo: o Bevy troca de corpo sozinho; o Blender avisa se a ficha é de outro corpo (cada cena tem um corpo).

**Limites conhecidos**
- As **peças são refeitas** para cada corpo, com o mesmo desenho. A malha de uma não serve na outra.
- O desenho das peças ainda está no script (`montar_partes.py`), não em arquivo.
- As medidas do arquivo foram tiradas à mão, uma vez, medindo a malha. Nariz, boca e olho não podem se sobrepor.
- Cabeça feminina com menos polígonos: o contorno fica mais facetado.
- O Bevy carregava os dois corpos de uma vez (resolvido no teste 10).

## Teste 6: ficha do personagem e câmera (02/12/2026)

**Ficha:** um arquivo `.json` por personagem, em `personagens/`. O Blender e o Bevy leem e escrevem o mesmo formato.

| Campo | O que é |
|---|---|
| `versao` | 1. Outra versão é recusada |
| `corpo` | `masculino` ou `feminino` |
| `pele` | cor, como `#F4BC99` |
| `pecas` | a peça de cada encaixe |
| `medidas` | só os controles diferentes de 1 |

- O que faltar fica no padrão. Peça ou medida que não existe é ignorada e aparece num aviso.
- A gravação escreve num arquivo ao lado e depois troca: se falhar no meio, a ficha antiga continua inteira.
- O nome só aceita letras, números, espaço, `-` e `_`, porque vira nome de arquivo.

**Câmera do Bevy** (`camera.rs`), parecida com a do Blender: dois dedos ou arrastar gira; com shift, move; com cmd/ctrl ou pinça, aproxima. A rodinha também aproxima.

**Conferido:** 5 fichas feitas no Blender; o Bevy carrega e escreve arquivos idênticos, byte a byte. Arquivos com erro são barrados nos dois. 7 testes automáticos (`cargo test --offline`). Gestos simulados na janela. 161 fotos antigas: 15 pixels de diferença no total.

**Limites conhecidos**
- A cor da sombra era uma só, avermelhada: na pele verde ficava marrom. Resolvido no teste 18.
- A ficha ainda não guarda cor de olho, cabelo nem roupa, porque isso não existe ainda.
- O gesto foi simulado por código; a sensação no trackpad só dá para sentir usando.

## Teste 5: controles de corpo (02/12/2026)

Funcionou. 13 controles: altura, cabeça, pescoço, ombro, tronco, barriga, quadril, comprimento e grossura de braço e de perna, mão e pé. Feito no Blender, só com ossos; o Bevy lê o `<corpo>.json`.

**Como funciona** (`blender/scripts/medidas.py`)
1. **Osso de forma:** cada osso de braço, perna, tronco e pescoço ganha um filho `X_forma`, que fica com o peso da pele. Engrossar o filho não entorta os ossos seguintes.
2. **Comprimento:** afasta o osso seguinte e estica o osso de forma.
3. **Cabeça, mão e pé:** crescem igual para todos os lados, no próprio osso.
4. **Osso `raiz`**, no chão: cuida da altura total e sobe o quadril quando a perna cresce. Os pés ficam no chão.
5. No Blender, os controles moram no objeto `Medidas` e mexem nos ossos por drivers simples. No Bevy, a mesma conta tem umas 30 linhas (`medidas.rs`).

**Regra importante:** a animação só **gira** ossos. Escala e distância são dos controles. A exportação tira da animação os canais de escala e posição (menos a posição do quadril).

**Conferido**
| Teste | Resultado |
|---|---|
| Tudo em 1 = igual a antes | diferença de 0,0000003 (44 malhas, 6 quadros) |
| Fresta entre corpo e peças | 0 em 22 corpos (mínimo, máximo e 20 sorteados) × 3 poses |
| Ossos no Bevy x no Blender | 0,00007 da altura no pior caso (6 corpos × 3 poses × 80 ossos) |
| Peças separadas x coladas no Bevy | no máximo 3 pixels de diferença em 18 fotos |
| Trocar peça e parar a animação | os controles continuam valendo |

**Pegadinha:** criar osso novo com `matrix = ...` antes de ele ter tamanho deixa o osso torto. Copiar `head`, `tail` e `roll`. O script agora confere isso.

**Limites conhecidos**
- Perna no máximo: o calcanhar afunda 0,7% da altura (ele tem um pouco do peso da canela).
- Coxa e braço muito grossos encostam no corpo.
- O esqueleto passou de 65 para 81 ossos.
- O boneco é mais baixo ou mais alto, mas o passo da animação não fica mais curto ou mais comprido sozinho no jogo.
- A animação exportada começa 1 quadro depois do zero (dá uma paradinha ao repetir).

## Teste 4: cel shading no Bevy (02/12/2026)

Funcionou. Liga/desliga no painel. Nada baixado.

**Como é feito**
- **Luz em faixas** (`toon.wesl`): 2 ou 3 tons, sombra tingida (quente), brilho na borda do lado da luz. Olho e dentro da boca sem sombra.
- **Contorno** (`contorno.wesl`): a mesma malha desenhada de novo, engordada pela normal e mostrando só o avesso. Espessura em pixels, com limite no mundo. Só na pele (`parte_*`).
- O contorno é um "gêmeo" filho do mesmo nó da peça, com os mesmos ossos e shape keys: segue troca, animação e fala sozinho.

**Aprendizados**
- Emenda com posição e normal iguais também serve para o contorno: peças separadas x colado, 1 pixel de diferença em 3 poses.
- Sombra dura mostra todo defeito de normal. Ao piscar/falar, a sombra ganhava dentinhos. Conserto: no cel, a shape key move o ponto e **não** a normal.
- Onde a shape key mexe, o contorno some (pálpebra e lábio), senão fura a pele.
- **Pegadinha do Bevy 0.20:** malha com shape key criada por código (o contorno) ficou parada na boca neutra. Causa provável, lida no código do Bevy: o índice da shape key só é gravado quando a malha muda depois do primeiro quadro visível. Conserto testado: `set_changed()` no `Mesh3d` (sistema `acorda_chaves`). As peças do arquivo não sofrem disso, nem ao trocar.
- Shader no Bevy 0.20 é `.wesl` (não `.wgsl`); importa com `bevy_pbr::render::...`.
- `NoFrustumCulling` no gêmeo, para não sumir na borda da tela.

**Conferido:** 125 fotos sem erro; modo normal igual ao de antes (71 fotos, diferença 0); piscar e falar depois de trocar de olho/boca nos dois modos.

**Limites conhecidos**
- A cabeça de poucos polígonos aparece no contorno (borda meio facetada) e na linha da sombra. Melhora com mais polígonos na base.
- Dobra forte do cotovelo e da axila gera risquinhos.
- O brilho de borda pega a face chata inteira em ângulo rasante (orelha de elfo, bico do pé).
- O contorno desenha a pele duas vezes. Desempenho não medido.

## Teste 3: no Bevy 0.20.1 (02/12/2026)

**Resposta: funciona.** Corpo, 42 peças, 65 ossos, shape keys e a animação do corpo vão num arquivo só (`personagem.glb`, 1,5 MB).

| Pergunta | Resultado |
|---|---|
| Emenda aparece com peças separadas? | **Não.** Iguais ao boneco colado: 0 pixels com diferença visível (mais de 10 níveis; o máximo foi 1) em 20 fotos (5 momentos da animação × 4 câmeras). No controle, trocar de pose muda de 55 mil a 121 mil pixels |
| Então precisa colar as peças? | **Não no Bevy.** Só no Blender, que recalcula a luz por objeto |
| Shape keys | As 8 funcionam; diferença para o colado: 0 pixels em 10 caras |
| Trocar peça | Só mostrar uma e esconder as outras (`Visibility`) |
| Cor de pele | Muda a cor dos materiais `parte_*` |

**Como funciona**
1. `exportar_glb.py` exporta tudo sem drivers: no jogo quem manda nas shape keys é o código.
2. O nome do nó diz o que ele é: `olho_E__anime` = encaixe `olho_E`, variante `anime`.
3. O código põe cada controle (`piscar_E`, `boca_A`...) em toda malha que tem a shape key com esse nome.
4. Ao parar a animação, o Bevy deixa os ossos onde estavam: é preciso guardar e devolver a posição parada.

**Limites**
- São 21 materiais e 91 pedaços de malha no arquivo. Para o jogo, juntar os materiais de pele num só e usar textura.
- De muito perto, o olho fechado ainda mostra uma marca fraca no canto de fora.
- Sombras desligadas no teste. Desempenho não medido.
- O painel foi aberto e carregou sem erro; os cliques, só o usuário pode conferir.

**Arquivos:** `bevy_teste/` (programa, fotos), `blender/scripts/exportar_glb.py`. A pasta `bevy_teste/target` (1,8 GB) pode ser apagada; é só compilar de novo.

```bash
cd bevy_teste
cargo run --offline                        # janela com painel
cargo run --offline -- --teste /tmp/fotos  # fotos de conferencia, sem janela
```

## Teste 2: piscar e boca falando (02/12/2026)

**O que tem**
- Piscar: olho esquerdo e direito separados (dá piscadela), nos 4 tipos de olho.
- Boca: A, E, I, O, U e fechada, nas 3 bocas. Com dentes e língua.
- Painel: um botão por animação (só piscar, só falar, piscar e falar, só corpo, tudo, parar). Os sliders do que não está tocando ficam livres.

**Como funciona**
1. Cada peça traz as suas shape keys, sempre com os **mesmos nomes** (`piscar_E`, `boca_A`...).
2. Os controles ficam num objeto vazio, `Rosto`. A shape key de qualquer peça segue o controle de mesmo nome. Trocou o olho, o piscar continua.
3. Ao colar as peças, o painel passa as shape keys para a malha única.
4. A borda do encaixe nunca mexe; por isso a emenda não abre.

**O que aprendemos com o rosto de estudo** (`assets/estudo/anime_head...glb`, de LessaB3D, licença CC-BY 4.0: se usar a malha dele, tem que dar crédito. Só estudamos, nada foi copiado)
| Ele faz | Usamos? |
|---|---|
| Anéis de quadrados em volta do olho | Sim: 32 pontos por anel, iguais aos da borda. A pálpebra fecha sem amassar |
| Olho em camadas: buraco, branco atrás, íris, brilho | Sim, com a íris um pouco mais funda para a pálpebra passar na frente |
| Cílio como peça própria | Sim; no olho fechado ele vira a linha |
| Sobrancelha como peça própria | Ainda não; boa ideia para expressões |
| Contorno preto (cópia inflada da malha) | Ainda não; opção de estilo para depois |
| Boca e nariz são só um risco | Não serve para falar; a boca foi feita do zero |
| Shape keys e ossos | Ele não tem |

**Testes**
- Olho vazando pela pálpebra: 0 em 20 casos (4 olhos, 5 pontos do piscar).
- Luz quebrada: 0 pontos, com 12 combinações de olho e boca, 6 sons e 3 poses do corpo.
- Furo na emenda: 0 nas 25 opções (rosto parado).
- glTF: exportado e lido de volta no Blender, com as 8 shape keys e a animação do rosto.

**O que deu errado e o conserto**
| Problema | Conserto |
|---|---|
| Dobrinha no canto do olho fechado | Curva mais suave, sem subir em pé nos cantos |
| Dentes cortados reto no sorriso | A faixa de dentes segue o lábio de cima |
| Luz invertida nos dentes escondidos | A faixa dobrava sobre si mesma; as linhas agora nunca se cruzam |
| Tocar mexia o corpo e o rosto juntos (o usuário notou) | O botão de tocar do Blender toca tudo. O painel agora desliga as animações que você não escolheu |
| Teste acusou vazamento que não existia | O teste confundia a borda de baixo com a pálpebra. Conferir o teste antes de mexer na malha |

**Limites**
- A boca abre só dentro do encaixe; o queixo não desce.
- Colado com todas as cores, o glTF sai com 21 materiais. No jogo, juntar em poucos.

Fotos: `blender/fotos/8_piscar.png`, `9_boca.png`, `10_rosto_falando.mp4`, `11_estudo_anime_head.png`.

## Teste 1: partes coloridas e troca de peças (02/12/2026)

**O que tem:** 14 tipos de parte coloridos; 6 encaixes trocáveis (nariz, olho, boca, orelha, mão, pé), com 3 ou 4 opções cada; animação de 60 quadros.

**Resultado (5ª rodada, 02/12/2026: malha da orelha sem rodopio):** 25 opções, 240 combinações conjunto × quadro.
- Fresta 0 e nenhum furo na emenda.
- Mãos e pés, com o corpo dobrado: **idênticos** ao original (0 pixels diferentes acima de 10 níveis, nas 3 poses).
- Cabeça, parada e em 4 poses fortes, 4 vistas cada: no pior caso, 748 de 202.500 pixels diferem do original (0,4%). Vem dos cortes e do ajuste de luz em volta da orelha padrão; a olho não vi marca.
- A luz só muda de verdade (mais de 5°) em 50 dos 4.187 pontos originais, todos na base da orelha padrão. Foi de propósito: tira a mancha clara em cima da orelha.
- O teste mede mesmo: trocando os pesos da borda de propósito, aparece fresta de 0,009.

**Como funciona**
1. As peças ficam guardadas numa biblioteca; o corpo tem um buraco em cada encaixe.
2. Mão e pé: a borda segue **arestas que a malha já tem**. Nada é cortado, porque ali a malha dobra muito.
   Rosto e orelhas: a borda é um **corte em elipse**. Pode cortar porque a cabeça quase não dobra.
3. Na borda, a peça copia do corpo **posição, pesos e normal**. Dali para dentro é livre.
4. Ao trocar, o painel **cola tudo numa malha só** (`Personagem`), soldando as bordas.
5. Os pesos do interior vêm do ponto mais próximo do corpo, ou de um osso só (mão e pé novos).

**Dois tipos de troca**
- *Malha diferente* (nariz bola, gancho, casco): peça nova.
- *Mesma malha deformada* (mão grande, pé grande): no futuro pode ser um slider/shape key.

**O que deu errado e o conserto**
| Problema | Conserto |
|---|---|
| Furinhos de fábrica nos polegares confundiam o encaixe | Só conta borda que encosta em outra parte |
| Quadrado visível em volta dos olhos na cor de pele | Primeiro anel da peça rente ao rosto, com a normal do rosto original |
| Cor do braço vazava para o tronco | Limitar pela distância ao eixo do braço |
| Corte reto da orelha pegava pedaço da cabeça | Elipse rente à cabeça, do tamanho da base da orelha |
| Borda do rosto em escadinha | Corte em elipse, com a normal copiada do rosto original |
| **Malha rodopiando em volta da orelha** (o usuário viu no modo de linhas) | Cada plano de corte passava do ponto e deixava um risco; juntos, giravam como cata-vento. Os riscos são apagados depois do corte (em todos os encaixes da cabeça) |
| Borda da orelha com pontos amontoados | Os cruzamentos deslizam para os 24 pontos da elipse; as peças novas começam com os mesmos 24 pontos (só quadrados) |
| Miolo da orelha com tudo num ponto só | Grade de 6 × 6 quadrados; no elfo e no robô, ponta arredondada |
| "Sem orelha" com sombra/calombo | Chapa que passa pela borda e segue a curva da cabeça em volta |
| Orelha nova saía da base da orelha velha | A peça leva a base inteira; o lado da cabeça é reconstruído liso |
| Linhas nas emendas (modo Solid) | Contorno que o Blender desenha em volta de cada objeto. Desligado na cena |
| **Cor diferente na emenda quando o corpo dobra** (até 66° no pulso) | O Blender recalcula a luz de cada objeto sem ver o vizinho. Colar numa malha só resolve |
| Linha fraca no tornozelo mesmo colado | Vinha dos pontos extras do corte por plano. Agora não há corte |
| Furinhos nas orelhas elfo/robô | A borda era ordenada por ângulo; agora segue a ordem real do contorno |
| Malha colada solta dos ossos depois de uma troca | Os nomes dos grupos de peso moram na malha: malha nova exige recriá-los |
| Degrau claro atrás do nariz bola | A esfera começa onde toca o rosto, com quina viva |
| Joelho e cotovelo ao contrário | Sinal do giro; o script imprime `DOBRA` para conferir |
| Aviso de segurança ao abrir | O painel só vem pelo `--python`, não fica dentro do `.blend` |

**Lições de teste**
- Testar sempre **com o corpo dobrado**: parado, a emenda parecia perfeita.
- Conferir que o objeto testado **se mexeu**: um "0 de diferença" veio de uma malha parada.
- Olhar também a **malha em linhas**: a foto com cor ou pele escondia o rodopio da orelha.
- Comparar pontos não basta para achar furo; é preciso comparar as **arestas**.

**Para o Bevy:** não precisa colar; as peças separadas saem iguais (teste 3).

**Botão Separar:** serve para olhar com o corpo parado; com a animação andando, as peças afastadas deformam errado.

**Limites conhecidos**
- Tamanho dos encaixes (altura do corpo = 1): olho 0,084 × 0,106; nariz 0,066; boca 0,124 × 0,047; orelha 0,080 × 0,110. Peça maior que isso pede outro encaixe.
- O nariz e os discos da íris ainda fecham num ponto só no centro.
- Orelha: o usuário achou "mais ou menos, melhor"; fica assim por enquanto.
- Mudar um encaixe depois obriga a refazer as peças dele. Fechar os encaixes antes de produzir muitas.

**Arquivos**
- `blender/partes_teste.blend`: a cena (gerada)
- `blender/scripts/montar_partes.py`: gera a cena e confere as emendas
- `blender/scripts/painel_pecas.py`: painel de troca (tecla N, aba "Pecas")
- `blender/scripts/fotos.py`: gera `blender/fotos/`

```bash
B=/Applications/Blender.app/Contents/MacOS/Blender
$B -b --factory-startup -P blender/scripts/montar_partes.py -- blender/corpos/masculino.json
$B -b --factory-startup blender/partes_teste.blend -P blender/scripts/fotos.py
$B blender/partes_teste.blend --python blender/scripts/painel_pecas.py   # abrir com o painel
```

## Facilitadores (pesquisa de 02/12/2026, nada instalado ainda)

| Ferramenta | Serve para | Observação |
|---|---|---|
| [Wiggle Bones](https://extensions.blender.org/add-ons/wiggle-bones/) | Ver cabelo/roupa balançando no Blender | Refeito a partir do Wiggle 2, voltado ao Blender 5; compatibilidade com o 5.3 daqui não testada |
| [Wiggle 2 original](https://github.com/shteeve3d/blender-wiggle-2) | O mesmo | Evitar: notas só citam teste até o Blender 3.2 |
| [bevy_vrm1](https://docs.rs/crate/bevy_vrm1/0.7.0/source/README.md) | Spring bones no Bevy | Feito para modelos VRM; a tabela liga a 0.5+ ao Bevy 0.18 |

A física do Wiggle roda **dentro do Blender**: não vai no arquivo exportado. Dá para gravar (bake) o balanço numa animação, mas aí ele não reage ao movimento no Bevy. O que se aproveita são os **ossos**; a mola é refeita no Bevy.
