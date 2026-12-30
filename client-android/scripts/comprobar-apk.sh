#!/usr/bin/env bash
# Comprueba los APK ya construidos: uno por ABI, ninguno universal, cada uno con
# las librerías de su ABI y con firma válida desde Android 6 (minSdk 23).
# Imprime una tabla Markdown con los tamaños.
# Uso: comprobar-apk.sh [tipo de firma, solo para el título]
set -euo pipefail
cd "$(dirname "$0")/../app/build/outputs/apk"

apksigner=$(find "${ANDROID_HOME:?falta ANDROID_HOME}/build-tools" -name apksigner | sort -V | tail -1)

echo "### APK por ABI (firma del release: ${1:-sin indicar})"
echo
echo "| APK | MB |"
echo "|---|---|"
for tipo in debug release; do
  cantidad=$(find "$tipo" -name '*.apk' | wc -l)
  [ "$cantidad" -eq 4 ] || { echo "Se esperaban 4 APK en $tipo y hay $cantidad" >&2; exit 1; }
  for abi in armeabi-v7a arm64-v8a x86 x86_64; do
    apk="$tipo/app-$abi-$tipo.apk"
    adentro=$(unzip -Z1 "$apk" 'lib/*' | cut -d/ -f2 | sort -u)
    [ "$adentro" = "$abi" ] || { echo "$apk trae librerías de: $adentro" >&2; exit 1; }
    "$apksigner" verify --min-sdk-version 23 "$apk" > /dev/null
    echo "| $(basename "$apk") | $(stat -c %s "$apk" | awk '{printf "%.1f", $1/1e6}') |"
  done
done
