#!/usr/bin/env bash
# Crea /etc/rutbusiness/api.env con un secreto de sesión nuevo. En la caja, la primera vez:
#   sudo bash <carpeta>/configurar.sh
# Si api.env ya existe no lo toca: ahí están las claves y la ruta de la base.
# El secreto no se muestra ni pasa como argumento de un programa: sudo y ps los dejan a la vista.
set -euo pipefail
umask 077

ENV=/etc/rutbusiness/api.env
EJEMPLO=$(dirname "$(realpath "$0")")/api.env.ejemplo

[ "$(id -u)" = 0 ] || { echo "configurar: córrelo con sudo" >&2 && exit 1; }
if [ -e $ENV ] || [ -L $ENV ]; then
	echo "configurar: $ENV ya existe y no lo toqué"
	exit
fi
texto=$(<"$EJEMPLO")
marca=$'\nPHARMA__JWT__SECRET=CAMBIAME\n'
[[ $texto == *"$marca"* ]] || { echo "configurar: $EJEMPLO no trae el secreto en CAMBIAME" >&2 && exit 1; }
secreto=$(openssl rand -hex 32)
[[ $secreto =~ ^[0-9a-f]{64}$ ]] || { echo "configurar: no se pudo crear el secreto" >&2 && exit 1; }

install -d -m 755 /etc/rutbusiness
nuevo=$(mktemp /etc/rutbusiness/.api.env.XXXXXX)
trap 'rm -f "$nuevo"' EXIT
printf '%s\n' "${texto/"$marca"/$'\nPHARMA__JWT__SECRET='$secreto$'\n'}" >"$nuevo"
chmod 640 "$nuevo"
ln "$nuevo" $ENV # completo o nada, y falla si alguien lo creó mientras tanto
echo "configurar: creé $ENV con un secreto nuevo"
