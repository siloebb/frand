# frand2: 3D chibi character creator

A character made of swappable pieces: nose, eye, mouth, ear, hand and foot.
It also wears clothes (shirt, pants, footwear and glove) and changes hair.
It has eyebrows and expressions: happy, angry, sad, scared and others.
The pieces are built in Blender and tested in Bevy (a game engine in Rust).

Status: **testing phase**. What works, what is missing and what we learned is in
[docs/aprendizados](docs/aprendizados/README.md) (in Portuguese).

![Normal and cel shading](bevy_app/photos/5_cel_normal_x_cel.png)

## Folders

| Folder | What it has |
|---|---|
| `assets/` | Original models and images. **Do not touch**: the scripts only read from here |
| `blender/scripts/` | Scripts that build the pieces, the swap panel, the photos and the export |
| `blender/bodies/` | One file per body: base mesh, divisions and sockets |
| `blender/parts/` | One file per part (eye, hand, hair, shirt...): the pieces, the recipe and what can be changed in each |
| `blender/hairstyles.json` | The ready hairstyles |
| `blender/drawings/` | The PNGs of the iris and pupil. Add a file and it becomes an option (after rebuilding) |
| `blender/expressions.json` | The recipe for mouths, eyelids, eyebrows and ready expressions |
| `blender/parts_*.blend` | The finished scenes, one per body. Made by script: manual changes are lost |
| `blender/pieces/` | Imported pieces ([how to, in Portuguese](docs/aprendizados/importar-peca.md)) |
| `blender/update.sh` | Rebuilds both bodies and sends them to Bevy |
| `bevy_app/` | The Bevy app, with panel and cel shading |
| `bevy_app/assets/lang/` | Interface languages. English is in the code; each file here is another language |
| `characters/` | Saved sheets: one file per character, read by Blender and Bevy |
| `docs/` | Learnings, one page per subject (in Portuguese) |

## How to run

**In Bevy** (needs Rust; the first time on a new computer, run without `--offline` to download the libraries):

```bash
cd bevy_app
cargo run --offline
```

The interface is in Portuguese or English: choose it in the Visual tab.

Check photos, without opening a window (`ONLY=cel` takes only those starting with "cel"):

```bash
cd bevy_app
cargo run --offline -- --test /tmp/photos
```

**In Blender** (made on version 5.3.0):

```bash
B=/Applications/Blender.app/Contents/MacOS/Blender

# open with the piece panel (N key, "Pieces" tab)
$B blender/parts_male.blend --python blender/scripts/pieces_panel.py       # male
$B blender/parts_female.blend --python blender/scripts/pieces_panel.py     # female

# rebuild both bodies and send them to Bevy
./blender/update.sh

# remake the Blender photos
$B -b --factory-startup blender/parts_male.blend -P blender/scripts/photos.py
```

## Credits

- Pieces made from downloaded models: [CREDITS.md](CREDITS.md).
- `assets/estudo/anime_head_-_pratice_-_free_download.glb`: LessaB3D, license
  [CC-BY 4.0](https://creativecommons.org/licenses/by/4.0/). For study only: nothing from it was copied to the character.
- `assets/chibi/3d/processo-feito-personagem-chibi-modular.md` is from an old project. It is a reference; what counts now is in `docs/`.
