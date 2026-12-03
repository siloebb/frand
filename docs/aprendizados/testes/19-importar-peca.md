# Teste 19: importar peça, contorno e aba Visual salva (03/12/2026)

Como usar: [importar peça](../importar-peca.md). Fotos: [peças nos dois corpos](../../../bevy_teste/fotos/27_pecas_importadas.png), [painel](../../../bevy_teste/fotos/28_acessorios.png).

## Importar peça
Funcionou nos dois corpos: chapéu, óculos, mochila com imagem, camisa com imagem, focinho e orelha de gato (estas ficaram de exemplo). Testados e depois retirados: mão (`.glb`), pé (`.obj`), camisa em centímetros (`.fbx`), bota (`.glb`), cabelo (`.blend`) e bola presa na mão.

| Etapa | Como é |
|---|---|
| Guardar (`importar_peca.py`) | Junta as malhas numa só e anota, para cada ponto, os ossos e a distância da pele. Vai para `blender/pecas/<parte>/` |
| Entrar no catálogo (`partes.py`) | Peça guardada vira variante; material vira campo. Painel e ficha não precisaram saber de nada |
| Ajustar ao outro corpo (`importadas.py`) | Segue os ossos (a cabeça, pelo tamanho dela) e volta à mesma distância da pele |
| Costurar | Liga o buraco da peça à borda do corpo, mesmo com outro número de pontos. Se forem iguais, solda |
| Esconder a pele | Some a pele com pano a até 2 cm por cima e a mais de 3 cm da beirada |
| Imagem no cel shading | Uma tabela 3D dá a sombra de qualquer cor, com a mesma conta das cores lisas. O shader procura nela, ponto a ponto |

| Problema | Solução |
|---|---|
| Camisa do masculino furada pelo busto do feminino | empurrar o pano onde a pele passa dele (36 furos → 0) |
| Perto da axila, o pano grudava na pele errada | só vale a pele virada para o mesmo lado do pano |
| Mão levada ao outro corpo com vinco no pulso | girar como o osso, casar a beirada com a borda e usar a mesma direção de luz nela |
| Modelo com furinhos e folhas soltas | usar o buraco perto do encaixe e de tamanho parecido; ignorar os outros |
| O `.glb` separa os pontos nas emendas de cor | juntar de novo ao guardar |
| A aba nova alargou o painel | com mais de 6 abas, 4 por linha |

## Contorno e aba Visual
- O contorno é a cor da peça, bem escura. "Contorno claro" clareia; dá para voltar à cor única.
- As opções da aba Visual e o fundo ficam em `bevy_teste/visual.json` (fora do git: é gosto de cada um).
- Antes havia um material de contorno só; agora há um por cor.

## Conferido
- 45 peças sem fresta nos dois corpos (49 com as de teste). 43 testes do Rust.
- 7 fichas iguais no Bevy; as 5 do masculino, iguais no Blender. Ficha com peça importada vai e volta igual nos dois.
- 14 entradas erradas (nome, arquivo, parte, lado, tamanho, osso...) recusadas com o motivo.
- Botões do painel do Blender chamados por script. 12 trocas de corpo sem sobra.
- Com sombra e contorno antigos: até 179 pontos de borda diferentes por foto (a ordem de desenho mudou). Depois da importação, 90 fotos idênticas.
- 40 bonecos: 6,0 → 6,7 ms com o contorno por cor → 7,1 ms com as 6 peças de exemplo carregadas.

## Limites
- ~~Cabelo e roupa importados não balançam~~ → resolvido no [teste 20](20-importadas-balancam.md).
- Olho, boca e sobrancelha não dá para importar.
- Canto vivo fica arredondado na luz. Transparência: só recorte (aparece ou some), e só com o cel shading ligado.
- Cor pintada nos pontos da malha é ignorada.
- Cabe até 24 roupas que escondem pele (hoje: 9).
- Não testado: clicar com o mouse nos painéis; modelo baixado da internet.
