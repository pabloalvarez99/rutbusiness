#!/usr/bin/env bash
# Arma la carpeta que recibe instalar.sh. La usan compilar.sh y probar.sh.
#   empaquetar.sh <carpeta con pharma-api y pharma> <commit> <destino>
set -euo pipefail

aqui=$(dirname "$(realpath "$0")")
binarios=$1 commit=$2 destino=$(realpath -m "$3")

rm -rf "$destino" "$destino.parcial"
mkdir -p "$destino.parcial"
find "$aqui" -maxdepth 1 -type f -exec cp -t "$destino.parcial" {} +
install -m 755 "$binarios/pharma-api" "$binarios/pharma" "$destino.parcial"
cd "$destino.parcial"
echo "$commit" >COMMIT
sumas=$(sha256sum -- *)
echo "$sumas" >SHA256SUMS
mv "$destino.parcial" "$destino"
