#!/bin/zsh
# Refaz os dois corpos com todas as pecas e manda para o Bevy. Leva uns 15 segundos.
#   ./blender/atualizar.sh
cd "$(dirname "$0")/.." || exit 1
B=${BLENDER:-/Applications/Blender.app/Contents/MacOS/Blender}; LOG=$(mktemp -d); falhou=0
for c in masculino:partes_teste feminino:partes_feminino; do
  corpo=${c%%:*}; cena=blender/${c##*:}.blend; colado=(); [[ $corpo == masculino ]] && colado=(--colado)
  echo "montando $corpo..."
  $B -b --factory-startup --python-exit-code 1 -P blender/scripts/montar_partes.py -- blender/corpos/$corpo.json > $LOG/$corpo.log 2>&1 || { echo "ERRO ao montar $corpo:"; grep -B8 "^[A-Za-z]*Error" $LOG/$corpo.log; exit 1 }
  grep EMENDAS $LOG/$corpo.log
  $B -b --factory-startup --python-exit-code 1 $cena -P blender/scripts/exportar_glb.py -- "$PWD/bevy_teste/assets" $colado > $LOG/$corpo.exp 2>&1 || { echo "ERRO ao exportar $corpo:"; grep -B8 "^[A-Za-z]*Error" $LOG/$corpo.exp; exit 1 }
  grep EXPORTOU $LOG/$corpo.exp
  $B -b --factory-startup --python-exit-code 1 $cena -P blender/scripts/exportar_encaixes.py -- "$PWD/bevy_teste/assets" > $LOG/$corpo.enc 2>&1 || { echo "ERRO nos encaixes, $corpo:"; grep -B8 "^[A-Za-z]*Error" $LOG/$corpo.enc; exit 1 }
  $B -b --factory-startup --python-exit-code 1 $cena -P blender/scripts/exportar_peca.py -- "$PWD/bevy_teste/assets" --todas > $LOG/$corpo.pecas 2>&1 || { echo "ERRO nas pecas em arquivo proprio, $corpo:"; grep -B8 "^[A-Za-z]*Error" $LOG/$corpo.pecas; exit 1 }
  grep TIROU $LOG/$corpo.pecas; echo "PECAS em arquivo proprio: $(grep -c '^PECA' $LOG/$corpo.pecas)"
done
touch bevy_teste/src/main.rs
echo "pronto: abra de novo o programa do Bevy"
