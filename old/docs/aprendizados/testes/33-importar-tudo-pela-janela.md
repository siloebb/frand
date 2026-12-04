# Teste 33: importar tudo pela janela

A aba **Importar** agora faz o que antes só o terminal fazia.

| Arquivo | O que vira | Precisa do Blender? |
|---|---|---|
| `.png` | desenho de íris, imagem de íris, pupila ou estampa de roupa | não |
| `.glb`, `.fbx`, `.blend`... | peça, ou um desenho (o modelo é fotografado de frente) | sim |
| `.frand` | peça, personagem ou desenho | não |

Também entraram duas opções: **Só neste corpo** e **Sem mangas** (esta só aparece para roupa).

## Usar
1. Escolha o arquivo ou arraste para a janela.
2. Dê um nome e escolha em **Onde vai**. Os desenhos ficam no fim da lista (ex.: "Íris: imagem pronta").
3. Clique em **Importar**. O desenho já aparece no personagem.

- Desenho branco pega a cor do campo. Colorido fica com as cores dele quando a cor do campo é branca.
- Imagem que não é quadrada é esticada, com aviso. Acima de 512 pontos, é reduzida.
- Estampa: o lado direito deve continuar no esquerdo, e o de cima no de baixo.
- Modelo 3D que vira desenho: dá para deixar materiais de fora (os brilhos, por exemplo) e girar.

## Como funciona
- Cada desenho é um `.frand` em `bevy_app/assets/frand/drawings/<pasta>/`, com `drawing.json` e `drawing.png`. O código está em `drawing.rs`.
- Os lugares ("Íris", "Estampa"...) saem dos campos das partes. Uma parte nova que use desenho aparece sozinha.
- Todas as peças oferecem os mesmos desenhos, na mesma ordem.
- O personagem salvo leva junto os desenhos que usa e que não são de fábrica.
- O arquivo pode vir de qualquer um: nome, pasta, tamanho e imagem são conferidos antes de salvar.
- O terminal continua valendo. O que o botão chama para fotografar é o `blender/import_drawing.sh`.

## Conferido
- No app de verdade, com pastas de teste: dois PNG, um modelo 3D que virou imagem de íris, um desenho em `.frand`, e uma camisa com as duas opções.
- Um personagem com desenho próprio: aberto num app que não tinha o desenho, e salvo de novo com ele.
- Fotos do olho com os desenhos novos, nos dois corpos.
- 108 testes passam.

## Falta
- Clicar na janela: os ensaios usaram os mesmos comandos dos botões, mas as fotos da janela saem pretas aqui.
- Botão de apagar um desenho (hoje: apagar o `.frand` da pasta).
- Miniatura dos desenhos na lista.
- Os desenhos importados não aparecem no painel do Blender.
