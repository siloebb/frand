# Facilitadores (pesquisa de 02/12/2026, nada instalado ainda)

| Ferramenta | Serve para | Observação |
|---|---|---|
| [Wiggle Bones](https://extensions.blender.org/add-ons/wiggle-bones/) | Ver cabelo/roupa balançando no Blender | Refeito a partir do Wiggle 2, voltado ao Blender 5; compatibilidade com o 5.3 daqui não testada |
| [Wiggle 2 original](https://github.com/shteeve3d/blender-wiggle-2) | O mesmo | Evitar: notas só citam teste até o Blender 3.2 |
| [bevy_vrm1](https://docs.rs/crate/bevy_vrm1/0.7.0/source/README.md) | Spring bones no Bevy | Feito para modelos VRM; a tabela liga a 0.5+ ao Bevy 0.18 |

A física do Wiggle roda **dentro do Blender**: não vai no arquivo exportado. Dá para gravar (bake) o balanço numa animação, mas aí ele não reage ao movimento no Bevy. O que se aproveita são os **ossos**; a mola é refeita no Bevy.
