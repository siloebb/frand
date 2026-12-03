# Teste 20: peça importada balança (03/12/2026)

Como usar: [importar peça](../importar-peca.md#balanço). Foto: [capa e cauda nos dois corpos](../../../bevy_teste/fotos/29_pecas_que_balancam.png).

## Como funciona
| Etapa | O que faz |
|---|---|
| Guardar (`balanco.py`, `quem_solta`) | Marca na malha os pontos **soltos** (atributo `solto`) |
| Montar o corpo (`balanco.py`, `correntes`) | Cria os ossos de mola a partir dos pontos soltos, já no corpo certo |
| Bevy (`mola.rs`) | Usa o mesmo balanço das peças de fábrica |

Os ossos nascem na montagem, e não ao guardar. Melhorar a conta não obriga a importar de novo.

## Quem fica solto
| Peça | Regra automática |
|---|---|
| Cabelo | o que fica longe da cabeça e desce; mecha espetada ou curta não balança |
| Roupa | saia: o pano que, entre as pernas, continua na frente ou atrás delas. Na calça ele volta para dentro |
| Acessório | nada; escolha "Parte de baixo" |
| Qualquer uma | grupo de vértices `balanca` na malha manda em tudo |

## Problemas e soluções
| Problema | Solução |
|---|---|
| A calça foi tomada por saia | comparar a posição do pano do meio com a das pernas |
| Um rabo de cavalo ganhou 6 correntes | o corte entre preso e solto saía torto; agora a mecha é cortada na mesma distância da raiz |
| Saia rasgaria entre as pernas | o pano solto não copia a pele mais perto; segue o quadril e um pouco das pernas |
| Botão esticava | pedaço pequeno separado vai grudado no pano mais perto |
| Pele sumida apareceria com o pano voando | pele debaixo de pano solto não some |
| Perna atravessava a capa | coxa e canela empurram, e o vão entre duas correntes conta como pano. Sem isso a perna abria as correntes para os lados |
| Vestido com pontas no ombro do outro corpo | a pele que já atravessava o pano no corpo original não conta como furo (`fura`) |
| Mais de 255 ossos no esqueleto quebrava a exportação | `enxuga_glb.py` aceita números maiores; cada malha segue abaixo de 256 |

## Conferido
- Importados e vistos nos dois corpos, parados, andando e girando: cabelo longo, chanel, rabo, twintails e liso; saia, vestido, capa e cauda. Ficaram de exemplo: **capa** e **cauda**.
- Não balançam, como deve ser: cabelo curto, repicado, franja e calça.
- 1.123 fotos contra a versão anterior: 1.112 iguais; 11 com um ponto diferente cada.
- 44 testes do Rust. 45 peças de encaixe sem fresta. 12 trocas de corpo sem sobra.
- Opções erradas recusadas. Botões do painel do Blender chamados por script.
- 40 bonecos: 6,8 → 7,1 ms, com as duas peças novas carregadas.

## Limites
- Vestido bem justo atrás: a perna ainda aparece um pouco na barra (feminino, andando).
- Beirada da capa às vezes dobra quando a perna passa.
- Até 14 correntes por peça.
- Os ossos que o modelo já traz (cabelo de VRoid, por exemplo) são ignorados: o balanço é refeito pela malha.
- Nariz, orelha, mão e pé não balançam.
- Não testado: clicar com o mouse nos painéis; modelo baixado da internet.
