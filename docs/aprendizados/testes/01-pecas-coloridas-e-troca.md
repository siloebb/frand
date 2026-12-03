# Teste 1: partes coloridas e troca de peças (02/12/2026)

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
