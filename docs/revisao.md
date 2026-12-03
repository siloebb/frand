# Revisão técnica do projeto (`frand2`)

Revisão do estado do repositório até o commit `8d26c16` (*Pecas importadas balancam: correntes pela malha, pernas empurram o pano, capa e cauda de exemplo*).

- **Build Rust (`cargo check --offline --all-targets`):** OK (0 erros, 0 avisos de compilação).
- **Testes unitários (`cargo test --offline`):** 44/44 passando em 0,01s.
- **Linter (`cargo clippy --offline --all-targets`):** falha com **4 erros** (`approx_constant`) e **17 avisos** (`too_many_arguments`, `type_complexity`, `possible_missing_else`, `if_same_then_else`).

---

## Pontos fortes

- **Arquitetura orientada a dados:** `bevy_teste/src/partes.rs` e `bevy_teste/src/painel.rs` são genéricos — partes, variantes, campos, abas, fundos e desenhos PNG novos aparecem automaticamente no painel e nas fichas.
- **Pipeline de importação e física de peças externas:** `blender/scripts/importar_peca.py`, `importadas.py` e `balanco.py` permitem importar malhas externas (`.glb`, `.fbx`, `.obj`, `.blend`) nos dois corpos, gerar correntes de mola automaticamente pela malha e empurrar panos com braços e pernas (`na_folha` em `mola.rs`).
- **Otimização de GLB e renderização:**
  - `blender/scripts/enxuga_glb.py` podando ossos sem peso por malha e canais de animação sem uso.
  - `bevy_teste/src/recorte.rs` ocultando pele sob roupas via bitmask em `UV_1` com cache por `(Mesh, bits)`.
  - `bevy_teste/assets/shaders/toon.wesl` aplicando morph target apenas na posição (sem mexer na normal) para evitar sombra tremida no rosto, e usando LUT 3D (`33³`, `cel.rs::tabela`) para sombra por cor em peças com textura.
  - `bevy_teste/assets/shaders/contorno.wesl` atenuando contorno em vértices com morph para não furar pálpebras e lábios.
  - `bevy_teste/src/partes.rs` gerando mipmaps manuais limitados a 4px por célula da paleta.
- **Documentação e verificação:** `docs/aprendizados/` bem organizado por tema e por teste, com métricas medidas (tempo de quadro com 40 bonecos, penetração de colisão, testes visuais headless `--teste` e `FOTO_UI`).

---

## Problemas e pontos de atenção

### 1. Erros e avisos do `cargo clippy`
- [x] **4 erros de `clippy::approx_constant`** (substituir `3.14` / `3.1415` / `3.1416` por `std::f32::consts::PI`):
  - `bevy_teste/src/main.rs:319` e `:344`
  - `bevy_teste/src/painel.rs:278`
  - `bevy_teste/src/camera.rs:77`
- [x] **Aviso `clippy::if_same_then_else`** em `bevy_teste/src/mola.rs:53` (`else if x.lado == Vec3::ZERO { n } else if n.dot(x.lado) > 0.0 { n }` unificado com `||`).
- [ ] **Aviso `clippy::possible_missing_else`** em `bevy_teste/src/main.rs:493` (dois `if` colados na mesma linha).
- [ ] **15 avisos de `too_many_arguments` / `type_complexity`** em systems do Bevy (`main.rs`, `camera.rs`), que podem ser resolvidos com `type` aliases ou `SystemParam` (ou `#[allow(...)]` pontual se preferir manter simples).

### 2. Física de molas (`bevy_teste/src/mola.rs`)
- [ ] **Injeção de velocidade pelo `SOBE` (`mola.rs:65-81`):** `sobe[j]` é somado diretamente em `q` antes do cálculo `c[j].vel = (q - p.pos) / h`. Isso converte o deslocamento propagado do filho em velocidade extra no pai no substep seguinte, o que explica o tremor quando `SOBE` sobe e pode contribuir para "pulinhos" de 1 quadro.
- [ ] **Alocações por quadro por corrente (`mola.rs:58-66`, `:123-135`):** a cada quadro e para cada corrente de cabelo/roupa/peça importada, são alocados vários `Vec` no heap (`vaos`, `casas`, `alvos`, `giros`, `bs` como `Vec<Vec<Braco>>`, `antes`, e `sobe` *dentro* do loop de substeps `for k in 1..=n`). Reaproveitar buffers de rascunho reduz pressão no alocador com muitos personagens.
- [x] **Escala do raio da mecha (`mola.rs:141`):** `(c.raio * e + x.raio * em).min(l.0 * alt) * forca.min(1.0)` — o colisor usa a escala do braço/perna (`e`), a mecha usa a própria escala (`em`, herdando altura e cabeça) e o limite de repouso acompanha `altura`.

### 3. Riscos de panic e higiene
- [x] **CLI `--teste` sem argumento (`bevy_teste/src/main.rs:71`):** usa `args.get(i + 1)` e encerra com mensagem de uso em vez de panic.
- [x] ~~**Variantes vazias (`bevy_teste/src/partes.rs:38`):**~~ já usava `.first()` (apontado na réplica).
- [x] **Limpeza de desenhos removidos (`blender/scripts/exportar_glb.py:36`):** limpa `bevy_teste/assets/desenhos/` antes de copiar de `blender/desenhos/`.
- [x] **Arquivo aberto sem `with` (`blender/scripts/exportar_glb.py:39`):** `json.dump` agora usa `with open(...) as f:`.
- [ ] **Sanitização de caminho em `visual.rs:20` e `ficha.rs:64`:** `visual.rs` checa `/` e `..`, mas não `\` (Windows); `ficha::carrega` não aplica `nome_limpo` antes de montar o caminho.
- [ ] **Caminhos dependentes de `CARGO_MANIFEST_DIR`:** `main.rs`, `partes.rs`, `ficha.rs`, `fundo.rs` e `visual.rs` usam `concat!(env!("CARGO_MANIFEST_DIR"), ...)`. Funciona com `cargo run`, mas quebra se o binário compilado for distribuído fora da árvore de código.

### 4. Manutenibilidade e organização
- [ ] **Estilo muito compactado ("code golf"):** vários arquivos em Rust e Python juntam 4–6 instruções por linha com `;` (linhas de 200–350 caracteres) e usam variáveis de 1 letra (`a`, `b`, `c`, `k`, `m`, `n`, `p`, `q`, `x`). Rodar `cargo fmt` no Rust e quebrar as funções principais do Python melhora muito a legibilidade e os diffs.
- [ ] **`main.rs` mistura app e suíte de testes headless:** cerca de metade de `bevy_teste/src/main.rs` (`Roteiro`, `--teste`, `--mede`, `--trocas`) pode ser extraída para um módulo dedicado (ex.: `teste.rs`).
- [ ] **Lógica duplicada entre Blender (Python) e Bevy (Rust):** pintura em camadas (`camada` / `Camada::ponto`), leitura/escrita de ficha e fórmula de mistura de expressões existem nos dois lados. Hoje estão sincronizadas e bem testadas, mas exigem cuidado dobrado em mudanças futuras.
- [ ] **Duplicação de metadados nos JSONs de corpo:** `bevy_teste/assets/masculino.json` e `feminino.json` repetem integralmente `partes`, `paletas`, `penteados`, `expressoes`, `mascara` e `controles` (e ambos entram no binário via `include_str!`). Separar um `catalogo.json` comum dos dados específicos de cada corpo evitaria duplicação.

---

## Nota sobre pontos já resolvidos nas modificações recentes
- O bug que havia em `toon.wesl` (uso de `m.cor` em vez de `cor` no retorno final) foi corrigido nos commits recentes (`10a1a61` / `77cb1a6`): o shader agora usa `cor.rgb` e `cor.a` corretamente com textura e LUT 3D de sombra.
- `docs/aprendizados.md` foi reorganizado na pasta `docs/aprendizados/`, deixando a documentação bem mais navegável.

---

## Réplica (2026-12-03, sobre o commit `8d26c16`)

A maioria dos achados é justa. Nenhum é urgente, um está errado e alguns estão exagerados. Conferido lendo o código e rodando o `clippy`; nada foi corrigido ainda, por isso as caixas acima seguem desmarcadas.

### Vale corrigir

| Achado | Veredito | O que foi visto |
|---|---|---|
| Escala do raio da mecha (`mola.rs`) | Justo, pequeno | Só aparece com braço ou perna fora da grossura normal. A correção sugerida é incompleta: `e` também carrega o tamanho do boneco inteiro, e a mecha ainda precisa crescer com ele |
| `SOBE` vira velocidade (`mola.rs`) | Fato certo, causa não provada | O deslocamento entra mesmo em `vel`. Que cause os "pulinhos" é hipótese: falta testar e medir |
| `--teste` sem argumento | Justo | Dá panic, mas só afeta quem roda os testes |
| PNGs apagados continuam no Bevy | Justo | Hoje as duas pastas estão iguais |
| `CARGO_MANIFEST_DIR` | Justo | Só importa quando o app for distribuído |
| `main.rs` mistura app e testes | Justo | Quase metade do arquivo é teste |
| Metadados repetidos nos JSONs | Justo | Mais da metade é igual nos dois corpos. `Medidas::ler` já confere isso ao abrir |

### Justo, mas pesa pouco

- **`clippy`:** os 4 erros e os 17 avisos existem. Os erros são só aproximações de π em ângulos, sem efeito visível, e o programa compila. A contagem por tipo está errada: são 12 de `too_many_arguments` (7) e `type_complexity` (5), não 15. Faltaram 3 de `chunks_exact`. `FRAC_PI_2` não precisa: o `1.57` não foi acusado.
- **`possible_missing_else` (`main.rs:493`):** só aparência. São dois `if` independentes de propósito.
- **`if_same_then_else` (`mola.rs:53`):** certo, mas é só estilo.
- **Alocações por quadro:** acontecem, mas o custo não foi medido. O quadro inteiro leva 7,1 ms com 40 bonecos.
- **`open` sem `with`:** certo, mas quase sem efeito, porque o script termina logo depois.
- **Lógica duplicada entre Blender e Bevy:** é o preço de ter painel nos dois. Os testes mantêm os dois iguais.

### Errado ou exagerado

- **`self.variantes[0]` (`partes.rs:38`): errado.** O código já usa `.first()`, que é a saída sugerida. Além disso, parte sem variante não chega ao Bevy.
- **`ficha::carrega` sem `nome_limpo`: exagerado.** No painel, o nome vem da lista de arquivos da pasta, e o nome digitado passa por `nome_limpo`. Ainda assim, a proteção seria barata.
- **`\` em `visual.rs`: exagerado.** Só importaria no Windows, com alguém editando o arquivo à mão.

### Questão de gosto

- **Código compactado:** justo. 77 linhas do `main.rs` passam de 200 letras. O `cargo fmt` mexe em quase tudo de uma vez, então deve ir num commit só dele.

### Ordem sugerida

1. **Agora, pequenos:** raio da mecha, `--teste`, PNGs apagados e os 4 erros do `clippy`.
2. **Junto com a separação das peças em arquivos:** JSONs repetidos e `CARGO_MANIFEST_DIR`.
3. **Depois, com medição:** `SOBE` e alocações por quadro.
4. **Se quiser:** tirar os testes do `main.rs` e rodar o `cargo fmt`.

O bug antigo do `toon.wesl` existia (`eea771c`) e foi corrigido em `10a1a61`. Os pontos fortes batem com o projeto, mas não foram conferidos linha a linha.
