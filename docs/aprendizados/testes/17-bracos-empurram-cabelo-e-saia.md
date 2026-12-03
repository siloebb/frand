# Teste 17: braços empurram cabelo e saia (02/12/2026)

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
