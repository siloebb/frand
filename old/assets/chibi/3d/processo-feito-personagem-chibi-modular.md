# Personagem 3D chibi modular: decisões e pipeline

Contexto para continuar o projeto (ex.: no Claude Code CLI). Resume as decisões tomadas, o estado atual e os próximos passos.

## Objetivo

Personagem 3D em estilo **chibi/deformed**, leve e muito personalizável:
roupas, acessórios, cabelo, olhos, boca, nariz, orelhas, pele, rosto e corpo.

**Stack:** Tripo (geração, retopologia, UV, rig) → **Blender** (ajustes, scripts headless) → **criador próprio em Rust + wgpu** (`content-creation/criador`), usando **glTF/GLB** como formato de troca.

> **Atualização (28/11/2026):** o runtime deixou de ser o Bevy e passou a ser o motor próprio em `wgpu` (ver `AGENTS.md`). As seções sobre Bevy abaixo ficam como referência de arquitetura (roupas, `CharacterData`), mas os esboços de código não se aplicam mais diretamente.

---

## Estado atual

| Etapa | Status | Detalhes |
|---|---|---|
| Geração do corpo base | ✅ | Tripo, sem textura, ~60k faces (molde) |
| Retopologia | ✅ | Tripo, quads, **4.512 faces / 4.356 vértices** |
| UV | ✅ | Smart UV do Tripo (2ª tentativa): 75,1% de ocupação, cabeça numa ilha grande sem costura no rosto |
| Rig | ✅ | Auto Rig do Tripo, **Humanoide, preset Mixamo** |
| Teste de deformação | ✅ | Dança e agachamento ok |
| Exportar GLB e ir para o Blender | ✅ | `scripts/export_base.py` (qualquer base): animações via NLA, regiões por face em `COLOR_0.r`, AO em `COLOR_0.g`, UV `FaceProj` |
| Criador (visualizador) | ✅ | `criador/`: toon + contorno, rosto por sprites, sliders, máscara de regiões, salvar/carregar personagem |
| Base masculina | ✅ | Gerada e rigada no Tripo; exportada com regiões e `FaceProj` derivados dos ossos/cabeça; animações da feminina por retarget no criador |
| Base única (masc. ↔ fem.) | ✅ teste | `chibi_base`: malha masculina + shape key `Feminino` (`criar_base_unica.py`); no criador, feminino ou masculino (sem meio-termo) troca malha, articulações e peças; base padrão (30/11/2026) |

### Pontos de atenção já identificados
- Pequeno vinco na parte interna da coxa/virilha em agachamento (retoque de pesos coxa↔quadril; provavelmente fica escondido por roupa).
- Verificar o ombro com o braço totalmente levantado (possível esticado na axila/costas).
- Mão atravessando a cabeça em animações de proporção humana: limitação da proporção chibi, não do rig. Corrigir pose a pose no Blender.
- Costura de UV descendo pela frente das pernas: irrelevante com pele em cor sólida, só corrigir se for pintar detalhe ali.
- 4.512 quads ≈ 9k triângulos. Para mobile fraco, dá para testar 2.500–3.000 quads.

---

## Base masculina (inspeção de 28/11/2026)

Inspecionada no Blender headless e comparada com a feminina (`male_base_no_animations.blend` × `female_base_no_animations.blend`):

| Item | Feminina | Masculina | Situação |
|---|---|---|---|
| Malha | 4.356 v / 4.512 faces (316 tris) | 4.187 v / 4.269 faces (172 tris) | ✅ orçamento igual |
| Simetria em X | 69% dos vértices | 97% | ✅ masculina é mais limpa |
| Furos (arestas de borda) | 8, no pescoço/ombro e dedos | 12, sola sob os dedos dos pés e polegares | 🟡 retoque opcional |
| Arestas não-manifold internas | 6 (dedos) | 0 | ✅ |
| Esqueleto | 65 ossos Mixamo | mesmos 65 nomes e hierarquia | ✅ |
| Pesos | normalizados, ≤ 4 influências, nenhum vértice sem peso | idem | ✅ |
| Pose / altura / frente | A-pose 62,6°, altura 0,998, frente `-Y` | A-pose 62,4°, altura 0,998, frente `-Y` | ✅ |
| Cabeça (X / Z) | ±0,153 / 0,678–0,998 | ±0,167 / 0,654–0,998 | ✅ `FaceProj` agora sai da cabeça |
| Quadril (`LeftUpLeg`) | z 0,388 | z 0,357 | ✅ cortes de região agora saem das articulações |
| Orientação de repouso dos ossos | — | mediana 6,5°, até 24° (polegares) e 16,5° (antebraço dir.) | ✅ retarget no criador |

**Feito (28/11/2026):** `export_base.py` genérico; cortes da masculina: cabeça 0,632, torso 0,505/0,409, quadril 0,337, coxa 0,208, canela 0,078; `FaceProj` X ±0,161, Z 0,663–0,985. Na feminina o resultado é idêntico ao export antigo (diferença < 0,001 px no UV do rosto). O rosto cai no lugar; o queixo masculino é mais longo, então os olhos ficam um pouco mais altos no rosto (ajustável nos sliders).

### O que dá para reaproveitar
- **Tudo no criador** (shader, renderer, rosto, `Personagem`, máscara, sliders): o código não depende da base, só do `.glb`.
- **Sprites de rosto**, desde que o `FaceProj` seja enquadrado pela cabeça de cada base (e não por números fixos).
- **Script de export**, depois de parametrizar: nome da base, regiões derivadas dos ossos (alturas das articulações) e `FaceProj` derivado da caixa da cabeça.
- **Animações:** só com retarget. Os clipes guardam T/R/S absolutos nos 65 ossos; aplicar os clipes da feminina na masculina impõe comprimentos e orientações dela. Duas saídas: (a) retarget no Blender por constraints de rotação em espaço de mundo + bake; (b) retarget no carregamento do criador: delta de rotação em mundo (`pose_origem · repouso_origem⁻¹ · repouso_destino`), só a translação do quadril, escalada pela altura do quadril. A (b) dá **uma biblioteca de animações para todas as bases**.

### Mesma topologia ou não? (decidido: não, por enquanto)

**Decisão:** bases separadas, mas parecidas por contrato (mesmo esqueleto, articulações em posições proporcionais, mesma área de rosto). Motivos: roupas masculinas e femininas serão peças diferentes de qualquer forma; virão ossos extras (seios, cabelo) que não precisam existir em todas as bases; e o slider feminino↔masculino não precisa ser contínuo. Roupa de uma base passa para outra no Blender (Shrinkwrap + Data Transfer de pesos). Rever se surgir a necessidade de um slider contínuo de corpo.

Análise original:

Topologias diferentes funcionam com o pipeline atual (cada base exportada e tratada à parte). O custo aparece depois: **roupas, blendshapes e qualquer dado por vértice precisam ser feitos ou ajustados por base**.

Se a masculina tiver **a mesma topologia da feminina**, como um *shape key* dela, ganha-se: uma malha só, regiões/UV/`FaceProj`/pesos compartilhados, um slider contínuo feminino↔masculino e roupas que acompanham via *shape key* correspondente. É o que VRoid/MakeHuman fazem.

**No Blender:** duplicar a malha feminina, ajustá-la sobre a masculina (Shrinkwrap *Nearest Surface Point* + Corrective Smooth, depois retoque manual em mãos, rosto e pés), aplicar o resultado como *shape key* `masculino` na feminina, e mover as articulações do rig para a forma masculina (com *snap* aos ossos da masculina do Tripo). A malha do Tripo vira só a **referência de forma**.

### Tripo × Blender
- **Geração a partir de imagem/texto:** só o Tripo (ou similar). O Blender não gera.
- **Retopologia:** o Blender tem QuadriFlow (automático, menos controle) e retopo manual com *snap*. A do Tripo está boa; com o caminho "mesma topologia", nem é preciso retopologizar a masculina.
- **UV, pesos, shape keys, regiões, export:** Blender (já automatizado nos scripts).
- **Rig:** o Blender tem Rigify (nomes não-Mixamo). Para o esqueleto Mixamo, usar o rig do Tripo ou o auto-rig do site do Mixamo. No caminho "mesma topologia", o rig da feminina é reaproveitado.

---

## Peças: cabelo e roupas (teste de 28/11/2026)

`scripts/export_pecas.py` gera 6 peças por base, de dois jeitos:

| Jeito | Peças | Como | Resultado |
|---|---|---|---|
| **Extraída do corpo** | camiseta, regata, bermuda, cabelo curto | copia as faces das regiões, infla 6–17 mm e dá espessura | pesos idênticos ao corpo: nunca atravessa; cobre exatamente as regiões que esconde. Borda reta desde os cortes por plano (antes saía em "escadinha", seguindo as faces do Tripo) |
| **Peça do Tripo encaixada** | rabo de cavalo e calça odalisca da Yasmin (`frand/bonecos/yasmin-djinn-frand.blend`) | escala/posição por referências (caixa da cabeça; articulações do quadril e pés), empurrada para fora do corpo, pesos transferidos do corpo mais próximo | encaixou bem nas duas bases. Só pode esconder o que cobre de verdade (a calça esconde só as coxas) |

Feito: borda reta (cortes por plano no export, ~+450 vértices por base). O cabelo curto com um plano
só fica com cara de touca: para penteado de verdade, linha do cabelo com franja/entradas ou peça do Tripo.

Próximos passos das peças: física de mola no
rabo de cavalo (hoje: rígido na cabeça, a parte de baixo segue o tronco), textura/máscara de cor por
peça e miniaturas na aba Estilo.

### Como criar peças com o Tripo
1. **Gerar a peça sozinha** (cabelo, blusa, calça...) a partir de uma imagem da peça **de frente, em A-pose/"manequim invisível"**, ou gerar o personagem vestido e usar a separação em partes só para extrair as roupas. Não usar o rig do Tripo na peça: os pesos vêm do nosso corpo.
2. Malha leve (2–5 mil triângulos por peça), **sem textura** ou textura única 1K (a cor vem do criador; textura vira máscara depois).
3. No Blender, o mesmo caminho do `export_pecas.py`: encaixar por pontos de referência da base, empurrar para fora do corpo, transferir pesos do corpo, declarar `cobre` e exportar com o esqueleto da base. Para um caimento melhor que o encaixe por escala: Shrinkwrap (*Nearest Surface Point*, offset de alguns mm) só nas partes que encostam no corpo.
4. Peça justa (camiseta, legging, meia): melhor **extrair do corpo** e só modelar detalhes (gola, barra, bolso). Peça solta ou com volume (cabelo, saia, calça larga, casaco): Tripo.

---

## Princípios da arquitetura modular

1. **Esqueleto único (Mixamo).** Toda peça (roupa, cabelo, acessório) usa o mesmo rig. **Não refazer o rig do corpo depois de criar roupas**, senão todas as peças precisam ser refeitas.
2. **Corpo é uma malha única, contínua.** Não dividir fisicamente. Regiões são **marcadas**, não cortadas. **Não usar o "Dividir" do Tripo no corpo** (gera peças tampadas e costuras). Ele só serve para extrair roupas, cabelo e acessórios de modelos vestidos.
3. **Rosto por textura + poucos blendshapes.** Olhos, boca, sobrancelhas e blush são texturas/decals trocáveis (kits). Forma do rosto por poucos blendshapes. Expressões por blendshapes (piscar, fala) e troca de textura ou offset de UV.
4. **Corpo/proporções por escala de bones** (cabeça, pescoço, membros, torso) + blendshapes de forma.
5. **Pele = parâmetro do shader.** Sem textura de pele "assada". Técnica: textura em tons de cinza + **máscara de cor** (canais tingidos pelo shader com a cor escolhida). A textura do corpo, se existir, é só máscara (blush, sombra pintada).
6. **Roupas skinned no mesmo esqueleto**, com pesos transferidos do corpo. Cada roupa declara as **regiões do corpo que cobre**, e essas regiões são escondidas.
7. **Cabelo em peças** (franja, laterais, traseira, acessório), presas ao osso da cabeça, com spring bones nas pontas. Cor via máscara.
8. **Acessórios rígidos em sockets** (óculos, chapéu, mochila, brincos), sem skinning.
9. **Merge no final:** juntar as malhas ativas + atlas de textura numa draw call (essencial no mobile).

### Orçamento de polígonos

| Item | Alvo |
|---|---|
| Molde gerado no Tripo | 50–100k (só para retopologia) |
| Corpo final | 3–6k triângulos |
| Personagem completo | 8–15k triângulos |

---

## Regiões do corpo (esconder o que a roupa cobre)

- **ID de região por vértice**, gravado na **vertex color (`COLOR_0`)** no Blender (vertex groups → atributo de cor). O glTF exporta.
- **Regiões cortadas em edge loops que coincidem com bordas de roupa:** pescoço, ombro, meio do braço, punho, cintura, quadril, meio da coxa, joelho, tornozelo.
- **10–16 regiões** bastam para chibi. Regiões mais finas que as roupas (camiseta = torso + braço superior; regata = só torso).
- **Esconder um pouco menos do que a roupa cobre** (a borda da roupa passa por cima), para não abrir buraco em movimento.
- **Como esconder:** colapsar os vértices no **vertex shader** com uma bitmask (uniform). Evitar `discard` no fragment (ruim em GPU mobile tile-based). Uma draw call, troca instantânea, sem reconstruir malha.
- Alternativa no bake final: reconstruir o index buffer sem os triângulos escondidos (quando já for fazer merge).

---

## Pipeline no Blender (próximos passos)

1. **Importar o GLB** e conferir escala, origem nos pés e frente.
2. **Conferir os loops** (Alt+clique) em pescoço, ombros, cotovelos, punhos, cintura, quadril, joelhos e tornozelos. Cotovelo e joelho precisam de 2–3 loops. Se acrescentar loops, retocar os pesos.
3. **Retoques de peso:** virilha/coxa e ombro (braço levantado).
4. **Rosto:** se for pintar, garantir a ilha da cabeça limpa (já está boa).
5. **Regiões:** vertex groups → ID na vertex color.
6. **Blendshapes** do rosto e do corpo (poucos).
7. **Expressões:** piscar, vogais de fala, mais o kit de texturas por emoção.
8. **Primeira roupa:** modelar sobre o corpo → Data Transfer de pesos (e Surface Deform/Data Transfer para os blendshapes do corpo) → definir slot e regiões cobertas → exportar GLB.

### Slots sugeridos
`cabeca`, `torso`, `pernas`, `pes`, `maos`, `acessorio_1`, `acessorio_2`. Um vestido pode ocupar `torso` e `pernas`.

**Ordem para começar:** corpo base com rig ✅, depois 3 roupas, 2 cabelos e o shader de máscara de cor. Com o sistema funcionando, o resto é produção de conteúdo.

---

## Animações

- **Por que Mixamo:** o Bevy **não tem retargeting humanoide**. As animações apontam para os ossos por nome e hierarquia, então toda animação precisa usar exatamente o mesmo esqueleto. O padrão Mixamo maximiza animações compatíveis sem retrabalho.
- **Tripo:** a biblioteca de animações não é para baixar à parte. Você aplica no modelo e exporta junto (GLB/FBX com várias animações). Exportar só as que interessam; como o esqueleto é fixo, cada animação precisa ser exportada uma vez só.
- **[Mixamo](https://www.mixamo.com/):** subir o FBX já rigado e baixar animações "Without Skin". Aplicam direto pelos nomes dos ossos.
- **[Quaternius Universal Animation Library](https://quaternius.com/):** CC0, mas exige retarget no Blender (ex.: add-on da Rokoko).
- **Proporção chibi:** ajustar a translação do quadril (sai exagerada) e as poses em que a mão encosta na cabeça.
- **No Bevy:** cada ação do Blender vira um clip glTF, tocado via `AnimationGraph`. Animações podem ficar num GLB separado do modelo (mesmo esqueleto).

---

## Bevy: implementação

### Arquitetura orientada a dados
- **Definição de peça** (asset/config): GLB, slot, regiões cobertas, canais da máscara de cor.
- **`CharacterData`** (serializável): peças equipadas, valores dos sliders (escala de bones, blendshapes), cores.
- **`CharacterBuilder`** (sistema): lê o `CharacterData`, spawna o corpo, equipa as peças (religa os joints), aplica escalas e morph weights, calcula a bitmask de regiões escondidas, aplica cores e, opcionalmente, faz o merge.

### Troca de roupa: religar os joints do `SkinnedMesh` ao esqueleto do corpo

Cada GLB de roupa vem com uma cópia do esqueleto. Ao spawnar, mapear os joints pelo nome para os ossos do corpo e depois descartar o esqueleto da roupa. Esboço (ajustar à versão do Bevy e filtrar só entidades de roupa com um componente marcador):

```rust
#[derive(Resource)]
struct BodyJoints(HashMap<String, Entity>); // Name do osso -> Entity no corpo

fn rebind_clothing(
    mut skins: Query<&mut SkinnedMesh, (Added<SkinnedMesh>, With<ClothingPart>)>,
    names: Query<&Name>,
    body: Res<BodyJoints>,
) {
    for mut skin in &mut skins {
        for joint in skin.joints.iter_mut() {
            if let Ok(name) = names.get(*joint) {
                if let Some(&e) = body.0.get(name.as_str()) {
                    *joint = e;
                }
            }
        }
    }
}
```

### Esconder regiões: `ExtendedMaterial` com vertex shader
- Ler o ID da região de `COLOR_0` (`r * 255`).
- Uniform `hidden_mask: u32` (ou `vec2<u32>` se passar de 32 regiões).
- Se o bit da região estiver ligado, colapsar o vértice (posição zero, triângulo degenerado).

Esboço WGSL (adaptar ao layout de vertex do Bevy em uso):

```wgsl
let region = u32(vertex.color.r * 255.0 + 0.5);
if (((material.hidden_mask >> region) & 1u) == 1u) {
    // colapsa: o triângulo vira degenerado e é descartado
    out.position = vec4<f32>(0.0, 0.0, 0.0, 0.0);
}
```

### Cor por máscara
O shader recebe as cores escolhidas (pele, cabelo, olhos, roupa) e tinge cada canal da textura de máscara. Uma textura serve para infinitas variações.

### Física de cabelo e saia
Spring bones em cadeias de ossos. Avaliar uma crate da comunidade ou implementar uma simples. Se for usar VRM, existe o `bevy_vrm` (verificar a maturidade).

---

## Referência: como o VRoid faz (inspiração)
- Corpo base fixo + sliders (escala de bones + blendshapes).
- Rosto com malha quase fixa; personalidade vem de texturas pintadas (íris, brilho, cílios, sobrancelha, boca).
- Cabelo: guias → faixas de malha (hair cards procedurais).
- Roupas: templates sobre o corpo base. Roupa justa = textura no corpo; peça solta = malha separada.
- Export: reduz polígonos, faz atlas de materiais e remove o corpo escondido.
- Shader toon (MToon) e spring bones.

---

## Licenças a verificar
- **Tripo:** no plano gratuito, as gerações ficam públicas sob **CC BY 4.0** (uso comercial com atribuição). Os planos pagos têm modelos privados e uso comercial. Não há informação clara sobre a licença das animações da biblioteca: conferir os termos se o jogo for comercial.
- **Mixamo:** gratuito com conta Adobe. Conferir os termos de uso em jogo.
- **Quaternius:** CC0.
