#!/bin/zsh
# Photographs a 3D model from the front and leaves a PNG, for the app to use as a drawing (iris, pupil, fabric pattern). This is what the "Import" button in the app calls.
#   ./blender/import_drawing.sh <file> <out.png> [--without Material.002] [--spin 0 0 0]
cd "$(dirname "$0")/.." || exit 1
(( $# >= 2 )) || { echo "ERROR usage: import_drawing.sh <file> <out.png> [options]"; exit 1 }
B=${BLENDER:-/Applications/Blender.app/Contents/MacOS/Blender}
[[ -x $B ]] || { echo "ERROR could not find Blender at $B"; exit 1 }
file=$1; out=$2; shift 2; T=${WORK:-$(mktemp -d)}
echo "STEP 1 photographing the model"
$B -b --factory-startup -P blender/scripts/import_iris.py -- "$file" photo --out "$out" "$@" > $T/drawing.log 2>&1
if [[ ! -s $out ]] || ! grep -q '^IRIS' $T/drawing.log; then m=$(grep -E '^NOT IMPORTED' $T/drawing.log | tail -1); echo "ERROR ${${m#NOT IMPORTED: }:-Blender stopped (see $T/drawing.log)}"; exit 1; fi
echo "DONE"
