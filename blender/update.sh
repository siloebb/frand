#!/bin/zsh
# Rebuilds a base: splits each body in regions, exports it and packs everything in app/assets/frand/bases/<base>.frand.
#   ./blender/update.sh            (my_pick)
#   ./blender/update.sh other_base
cd "$(dirname "$0")/.." || exit 1
B=${BLENDER:-/Applications/Blender.app/Contents/MacOS/Blender}; BASE=${1:-my_pick}; DIR=bases/$BASE; TMP=$(mktemp -d)
for body in $(/usr/bin/python3 -c "import json,sys; print(' '.join(json.load(open(sys.argv[1]))['bodies']))" $DIR/base.json); do
  echo "body $body..."
  $B -b --factory-startup --python-exit-code 1 -P blender/scripts/anatomy.py -- $DIR/base.json $body --save $DIR/anatomy_$body.blend > $TMP/$body.anatomy 2>&1 || { echo "ERROR splitting $body:"; grep -B8 "Error" $TMP/$body.anatomy; exit 1 }
  grep REGIONS $TMP/$body.anatomy
  $B -b --factory-startup --python-exit-code 1 $DIR/anatomy_$body.blend -P blender/scripts/export_body.py -- $TMP/$body.glb $TMP/$body.json > $TMP/$body.export 2>&1 || { echo "ERROR exporting $body:"; grep -B8 "Error" $TMP/$body.export; exit 1 }
  grep EXPORTED $TMP/$body.export
done
/usr/bin/python3 -I blender/scripts/pack_base.py $DIR/base.json $TMP || exit 1
echo "done: open the app again"
