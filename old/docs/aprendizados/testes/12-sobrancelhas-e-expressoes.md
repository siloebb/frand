# Teste 12: sobrancelhas e expressões (02/12/2026)

**Resposta: funciona** nos dois corpos, nos quatro olhos com forma e nas três bocas com forma. (As peças "liso" e "lisa" não têm o que mexer.)

| O que | Opções |
|---|---|
| Sobrancelha | **normal**, fina, grossa, reta, arqueada, curtinha, nenhuma; cor própria ou igual à do cabelo |
| Expressões prontas | neutro, feliz, rindo, triste, bravo, furioso, susto, sono, piscadela, dúvida |
| Ajuste fino | 22 controles: 10 de olho e 6 de sobrancelha (um por lado) e 6 de boca |

**Onde fica**
- Receita: `blender/expressions.json` (formas de boca, pálpebras, sobrancelhas e expressões prontas). **Expressão pronta nova se faz só nesse arquivo**; o Bevy lê a lista.
- Blender: `build_parts.py` (olho e boca), `eyebrows.py`, painel (drivers e botões). Bevy: `expression.rs`.
- A expressão vai na ficha, em `face`. Piscar e fala não vão: são passageiros.

**Como as coisas se misturam** (a mesma conta nos drivers do Blender e no Bevy)
- Pálpebras do mesmo lado, somadas, não passam de 1, e somem enquanto o olho pisca.
- O olho feliz já está fechado, então não pisca.
- A boca da expressão perde 60% da força enquanto fala: fala sorrindo, mas a sílaba aparece.
- No Bevy a expressão nova entra aos poucos (uns 0,2 s).

**Aprendizados**
- A sobrancelha é vestida como uma roupa (troca, cor e ficha de graça) e tem shape keys como uma peça.
- Ela é medida a partir do centro do olho e encosta no rosto por raio. Por isso a mesma receita serve nos dois corpos.
- O formato da expressão troca a boca inteira. Meia força numa boca que já é aberta deixa a boca meio aberta: por isso existe `mouth_straight`, usada com força 1.
- Olho fechado em arco: o cílio precisa seguir o arco de verdade (pela normal da curva) e encostar na pele dos dois lados. Deslocado só para cima, de lado viram duas linhas.
- Pálpebra que desce deve mover o cílio sem encolher a grossura dele.
- O peso de cada shape key é calculado **uma vez por quadro**, não uma vez por peça. Com a conta por peça, 40 bonecos iam de 5,5 para 6,7 ms.
- Drivers: conta simples (`v0/max(1,v0+v1)*(1-p)`) roda sem liberar Python no Blender.

**Conferido**
- 42 peças sem fresta; 7 fichas iguais, byte por byte, no Blender e no Bevy; 19 testes do Rust.
- 521 fotos antigas: só as fichas mudaram (ganharam expressão e sobrancelha). A exceção são até 11 pontos no topo do chanel feminino; a malha é igual byte por byte, e a causa provável (não confirmada) é a ordem de desenho de mechas sobrepostas.
- 40 bonecos: 5,7 ms por quadro (antes 5,5). Trocar de corpo 12 vezes não acumula nada.

**Não conferido:** as expressões com todas as misturas de franja; a janela com o mouse (só fotos da aba Rosto, com o "Ajuste fino" fechado).

Fotos: `bevy_app/photos/15_expressions.png`, `blender/photos/15_expressions.png`.
