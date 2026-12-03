#!/bin/zsh
# Rebuilds both bodies with every piece and sends them to Bevy. Takes about 15 seconds.
#   ./blender/update.sh
cd "$(dirname "$0")/.." || exit 1
B=${BLENDER:-/Applications/Blender.app/Contents/MacOS/Blender}; LOG=$(mktemp -d)
for c in male:parts_male female:parts_female; do
  body=${c%%:*}; scene=blender/${c##*:}.blend; merged=(); [[ $body == male ]] && merged=(--merged)
  echo "building $body..."
  $B -b --factory-startup --python-exit-code 1 -P blender/scripts/build_parts.py -- blender/bodies/$body.json > $LOG/$body.log 2>&1 || { echo "ERROR building $body:"; grep -B8 "^[A-Za-z]*Error" $LOG/$body.log; exit 1 }
  grep SEAMS $LOG/$body.log
  $B -b --factory-startup --python-exit-code 1 $scene -P blender/scripts/export_glb.py -- "$PWD/bevy_app/assets" $merged > $LOG/$body.exp 2>&1 || { echo "ERROR exporting $body:"; grep -B8 "^[A-Za-z]*Error" $LOG/$body.exp; exit 1 }
  grep EXPORTED $LOG/$body.exp
  $B -b --factory-startup --python-exit-code 1 $scene -P blender/scripts/export_sockets.py -- "$PWD/bevy_app/assets" > $LOG/$body.soc 2>&1 || { echo "ERROR in the sockets, $body:"; grep -B8 "^[A-Za-z]*Error" $LOG/$body.soc; exit 1 }
  $B -b --factory-startup --python-exit-code 1 $scene -P blender/scripts/export_piece.py -- "$PWD/bevy_app/assets" --all > $LOG/$body.pieces 2>&1 || { echo "ERROR in the standalone pieces, $body:"; grep -B8 "^[A-Za-z]*Error" $LOG/$body.pieces; exit 1 }
  grep REMOVED $LOG/$body.pieces; echo "PIECES with their own file: $(grep -c '^PIECE' $LOG/$body.pieces)"
done
touch bevy_app/src/main.rs
echo "done: open the Bevy app again"
