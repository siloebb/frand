# frand

Character creator. Bodies and items are born in **Blender** and shown in **Bevy** (a game engine in Rust).
The app works by **base**: a style of character (today, `my_pick`). The base file says which bodies, regions and slots exist, and the interface is built from it.

## Folders
| Folder | What it has |
|---|---|
| `assets/` | Originals (models and reference images). The scripts only read them |
| `bases/<base>/` | `base.json` (bodies, anatomy rules, slots), the split bodies (`anatomy_<body>.blend`, generated) and photos |
| `blender/` | Scripts that split, export and pack a base (`update.sh`) |
| `app/` | The Bevy app. Shows only what is in `app/assets/frand/` |
| `docs/aprendizados/` | What we learned and decided (Portuguese) |
| `old/` | The first project (chibi bodies, pieces, old app). Still runs from there, for reference |

## Run
```bash
cd app && cargo run --offline
```

Rebuild a base after changing something in `bases/` or `blender/`:

```bash
./blender/update.sh
```
