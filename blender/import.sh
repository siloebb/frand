#!/bin/zsh
# Imports a 3D model and leaves the piece ready for Bevy, on both bodies (or just one, with --only-this-body). This is what the "Import" button in the app calls.
#   ./blender/import.sh <male|female> <file> <part> <name> [import_piece.py options]
# Does not touch the Blender scenes or the other pieces. If something fails, nothing is left half done.
cd "$(dirname "$0")/.." || exit 1
(( $# >= 4 )) || { echo "ERROR usage: import.sh <male|female> <file> <part> <name> [options]"; exit 1 }
B=${BLENDER:-/Applications/Blender.app/Contents/MacOS/Blender}; DEST=${ASSETS:-$PWD/bevy_app/assets}; STORE=${PIECES:-$PWD/blender/pieces}
[[ -x $B ]] || { echo "ERROR could not find Blender at $B"; exit 1 }
body=$1; file=$2; part=$3; name=$4; shift 4
typeset -A scenes; scenes=(male parts_male female parts_female)
[[ -n ${scenes[$body]} ]] || { echo "ERROR unknown body: $body"; exit 1 }
for a in "$@"; do [[ $a != --replace ]] || { echo "ERROR --replace does not work here yet: use another name"; exit 1 }; done
[[ ! -e $DEST/pieces/$part/$name ]] || { echo "ERROR there is already a piece with that name"; exit 1 }
T=${WORK:-$(mktemp -d)}
echo "STEP 1 reading the model"
$B -b --factory-startup blender/${scenes[$body]}.blend -P blender/scripts/import_piece.py -- "$file" "$part" "$name" "$@" > $T/store.log 2>&1
if ! grep -q '^STORED' $T/store.log; then m=$(grep -E '^NOT IMPORTED' $T/store.log | tail -1); echo "ERROR ${${m#NOT IMPORTED: }:-Blender stopped (see $T/store.log)}"; exit 1; fi
grep '^WARNING' $T/store.log
undo() { rm -f -- "$STORE/$part/$name.blend" "$STORE/$part/$name.json"; echo "ERROR $1 (see $T)"; exit 1 }
echo "STEP 2 fitting to both bodies"
one() {
  $B -b --factory-startup --python-exit-code 1 -P blender/scripts/build_parts.py -- blender/bodies/$1.json $T/$1.blend > $T/$1.log 2>&1 &&
  $B -b --factory-startup --python-exit-code 1 $T/$1.blend -P blender/scripts/export_piece.py -- $T/assets_$1 $part/$name > $T/$1.exp 2>&1
}
one male & p1=$!; one female & p2=$!
wait $p1; r1=$?; wait $p2; r2=$?
(( r1 == 0 && r2 == 0 )) || undo "the piece did not fit the bodies"
echo "STEP 3 saving"
mkdir -p "$DEST/pieces/$part" && mkdir $T/ready && for c in male female; do d=$T/assets_$c/pieces/$part/$name; [[ ! -d $d ]] || cp -R $d/. $T/ready/ || undo "could not save"; done && [[ -e $T/ready/piece.json ]] && mv $T/ready "$DEST/pieces/$part/$name" || undo "could not save"
echo "DONE $part/$name"
