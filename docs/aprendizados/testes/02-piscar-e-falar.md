# Teste 2: piscar e boca falando (02/12/2026)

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
