# Teste 26: tudo em inglês, UI em dois idiomas

Código, dados, nomes de arquivos e guias da raiz passaram para o inglês. Estas docs continuam em português, por enquanto.

## Trocar o idioma
Aba **Visual** → **Idioma**. A escolha fica guardada. O padrão é português.

## Novo idioma
Crie `bevy_app/assets/lang/<código>.json`, no mesmo formato do `pt.json`. Ele aparece no menu sozinho.

- A chave é o texto em inglês. O que faltar aparece em inglês.
- `{}` guarda um pedaço que muda: `"Hair: {}": "Cabelo: {}"`.
- `_name` é o nome que aparece no menu.

## Como funciona
- `lang.rs`: todo texto da tela passa por `tr("...")`.
- Nomes que vêm dos dados (peças, campos, abas) também passam.
- Testes avisam se um texto ficou sem tradução.

## Nomes que mudaram
| Antes | Agora |
|---|---|
| `bevy_teste/` | `bevy_app/` |
| `personagens/` | `characters/` |
| `blender/pecas/` | `blender/pieces/` |
| `atualizar.sh`, `importar.sh` | `update.sh`, `import.sh` |
| `_E` e `_D` (lados) | `_L` e `_R` |
| `--peca`, `--teste` | `--piece`, `--test` |
| `SO=`, `FOTO_UI` | `ONLY=`, `PHOTO_UI` |
| material `pele`, grupo `balanca` | `skin`, `sways` |

## Conferido
- 1151 fotos antes e depois: 1149 idênticas. As outras 2 diferem em 1 ponto de 490 mil.
- 76 testes passam. Emendas com folga zero nos dois corpos.
- Importar chapéu, nariz, cauda e corpete; criar `.frand`; abrir fichas no painel do Blender.
- UI fotografada nos dois idiomas.

## Cuidados
- **Arquivo `.frand` antigo não abre**: ele usa os nomes em português. Precisa ser criado de novo.
- Ficha antiga (com nomes em português) também não abre.
- Foto preta no `PHOTO_UI`: a janela estava escondida. O programa antigo fazia igual.
- Cortar nome por quantidade de letras (`nome[6:]`) quebra quando o nome muda de tamanho. Aconteceu em 4 lugares.
