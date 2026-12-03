#!/bin/zsh
# Importa um modelo 3D e ja deixa a peca pronta para o Bevy, nos dois corpos (ou num so, com --so-neste-corpo). E o que o botao "Importar" do app chama.
#   ./blender/importar.sh <masculino|feminino> <arquivo> <parte> <nome> [opcoes de importar_peca.py]
# Nao mexe nas cenas do Blender nem nas outras pecas. Se algo falhar, nada fica pela metade.
cd "$(dirname "$0")/.." || exit 1
(( $# >= 4 )) || { echo "ERRO uso: importar.sh <masculino|feminino> <arquivo> <parte> <nome> [opcoes]"; exit 1 }
B=${BLENDER:-/Applications/Blender.app/Contents/MacOS/Blender}; DEST=${ASSETS:-$PWD/bevy_teste/assets}; GUARDA=${PECAS:-$PWD/blender/pecas}
[[ -x $B ]] || { echo "ERRO nao achei o Blender em $B"; exit 1 }
corpo=$1; arquivo=$2; parte=$3; nome=$4; shift 4
typeset -A cenas; cenas=(masculino partes_teste feminino partes_feminino)
[[ -n ${cenas[$corpo]} ]] || { echo "ERRO corpo desconhecido: $corpo"; exit 1 }
for a in "$@"; do [[ $a != --troca ]] || { echo "ERRO --troca ainda nao vale aqui: use outro nome"; exit 1 }; done
[[ ! -e $DEST/pecas/$parte/$nome ]] || { echo "ERRO ja existe uma peca com esse nome"; exit 1 }
T=${TRABALHO:-$(mktemp -d)}
echo "PASSO 1 lendo o modelo"
$B -b --factory-startup blender/${cenas[$corpo]}.blend -P blender/scripts/importar_peca.py -- "$arquivo" "$parte" "$nome" "$@" > $T/guarda.log 2>&1
if ! grep -q '^GUARDOU' $T/guarda.log; then m=$(grep -E '^NAO IMPORTOU' $T/guarda.log | tail -1); echo "ERRO ${${m#NAO IMPORTOU: }:-o Blender parou (veja $T/guarda.log)}"; exit 1; fi
grep '^AVISO' $T/guarda.log
desfaz() { rm -f -- "$GUARDA/$parte/$nome.blend" "$GUARDA/$parte/$nome.json"; echo "ERRO $1 (veja $T)"; exit 1 }
echo "PASSO 2 ajustando aos dois corpos"
um() {
  $B -b --factory-startup --python-exit-code 1 -P blender/scripts/montar_partes.py -- blender/corpos/$1.json $T/$1.blend > $T/$1.log 2>&1 &&
  $B -b --factory-startup --python-exit-code 1 $T/$1.blend -P blender/scripts/exportar_peca.py -- $T/assets_$1 $parte/$nome > $T/$1.exp 2>&1
}
um masculino & p1=$!; um feminino & p2=$!
wait $p1; r1=$?; wait $p2; r2=$?
(( r1 == 0 && r2 == 0 )) || desfaz "a peca nao coube nos corpos"
echo "PASSO 3 guardando"
mkdir -p "$DEST/pecas/$parte" && mkdir $T/pronta && for c in masculino feminino; do d=$T/assets_$c/pecas/$parte/$nome; [[ ! -d $d ]] || cp -R $d/. $T/pronta/ || desfaz "nao consegui guardar"; done && [[ -e $T/pronta/peca.json ]] && mv $T/pronta "$DEST/pecas/$parte/$nome" || desfaz "nao consegui guardar"
echo "PRONTO $parte/$nome"
