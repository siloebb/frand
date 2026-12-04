#!/bin/zsh
# Rebuilds both bodies with every piece and saves them as .frand for Bevy. Takes about 25 seconds.
#   ./blender/update.sh
cd "$(dirname "$0")/.." || exit 1
B=${BLENDER:-/Applications/Blender.app/Contents/MacOS/Blender}; LOG=$(mktemp -d); OUT=${FRAND:-$PWD/bevy_app/assets/frand}
for c in male:parts_male female:parts_female; do
  body=${c%%:*}; scene=blender/${c##*:}.blend
  echo "building $body..."
  $B -b --factory-startup --python-exit-code 1 -P blender/scripts/build_parts.py -- blender/bodies/$body.json > $LOG/$body.log 2>&1 || { echo "ERROR building $body:"; grep -B8 "^[A-Za-z]*Error" $LOG/$body.log; exit 1 }
  grep SEAMS $LOG/$body.log
  $B -b --factory-startup --python-exit-code 1 $scene -P blender/scripts/export_body.py -- $OUT > $LOG/$body.exp 2>&1 || { echo "ERROR exporting the body, $body:"; grep -B8 "^[A-Za-z]*Error" $LOG/$body.exp; exit 1 }
  grep EXPORTED $LOG/$body.exp
  $B -b --factory-startup --python-exit-code 1 $scene -P blender/scripts/export_piece.py -- $OUT --all > $LOG/$body.pieces 2>&1 || { echo "ERROR exporting the pieces, $body:"; grep -B8 "^[A-Za-z]*Error" $LOG/$body.pieces; exit 1 }
  grep REMOVED $LOG/$body.pieces; echo "PIECES: $(grep -c '^PIECE' $LOG/$body.pieces)"
done
echo "done: open the Bevy app again"
