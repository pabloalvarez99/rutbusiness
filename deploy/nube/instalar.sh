#!/usr/bin/env bash
# Instala en esta caja la carpeta que armó compilar.sh. En la caja:
#   sudo bash <carpeta>/instalar.sh <carpeta>
# Se puede repetir: deja lo mismo, también si la vez anterior se cortó. Mientras no detiene la
# API, un error sale sin cambiar la versión en uso.
# Para volver a una versión anterior, la carpeta es /opt/rutbusiness/versiones/<commit>.
set -euo pipefail
umask 022

API=rutbusiness-api.service
RAIZ=/opt/rutbusiness
ACTUAL=$RAIZ/actual
DATOS=/var/lib/rutbusiness
UNIDADES=/etc/systemd/system
ESPERA=${RB_ESPERA:-60} # segundos que espera a una copia en curso, y después a la API

sale() { echo "instalar: $*" >&2 && exit 1; }

# Hasta aquí abajo solo se mira.
[ "$(id -u)" = 0 ] || sale "córrelo con sudo"
[ $# = 1 ] || sale "falta la carpeta: sudo bash <carpeta>/instalar.sh <carpeta>"
cd "$1"
sha256sum --check --strict --quiet SHA256SUMS || sale "la carpeta llegó incompleta: súbela de nuevo"
commit=$(<COMMIT)
[[ $commit =~ ^[0-9a-f]{40}$ ]] || sale "COMMIT no trae un commit"
bash comprobar.sh antes "$PWD/pharma" || sale "no empecé: corrige lo que dice FAIL y repite"

# El mismo candado de backup.sh: la copia necesita la API detenida, y esto la enciende.
exec 9>/run/rutbusiness-backup.lock
flock -w "$ESPERA" 9 || sale "hay una copia en curso: repite cuando termine"

id -u rutbusiness &>/dev/null ||
	useradd --system --user-group --home-dir $DATOS --no-create-home --shell /usr/sbin/nologin rutbusiness
install -d -m 755 $RAIZ $RAIZ/bin $RAIZ/versiones
install -d -m 750 -o rutbusiness -g rutbusiness $DATOS /var/backups/rutbusiness
chown root:rutbusiness /etc/rutbusiness/api.env
chmod 640 /etc/rutbusiness/api.env

detenida=
nueva=$RAIZ/versiones/.$commit.parcial
trap 'rm -rf "$nueva"
	[ -z "$detenida" ] || echo "instalar: se cortó con la API detenida: repite el mismo comando" >&2' EXIT
rm -rf $RAIZ/versiones/.*.parcial # de una corrida cortada
cp -r . "$nueva"
chmod -R u=rwX,go=rX "$nueva"
cd /

if systemctl cat $API &>/dev/null; then
	systemctl stop $API || sale "no pude detener la API: sigue la versión que había"
fi
detenida=sí
rm -rf "$RAIZ/versiones/$commit"
mv "$nueva" "$RAIZ/versiones/$commit"
ln -sfT "versiones/$commit" $ACTUAL
chown -R rutbusiness:rutbusiness $DATOS
install -m 644 $ACTUAL/$API $UNIDADES/
if [ -f $ACTUAL/backup.timer ]; then
	install -m 750 $ACTUAL/backup.sh $RAIZ/bin/
	install -m 644 $ACTUAL/backup.service $UNIDADES/backup-rutbusiness.service
	install -m 644 $ACTUAL/backup.timer $UNIDADES/backup-rutbusiness.timer
fi
systemctl daemon-reload
systemctl enable $API
systemctl restart $API
detenida=
[ ! -f $ACTUAL/backup.timer ] || systemctl enable --now backup-rutbusiness.timer

limite=$((SECONDS + ESPERA))
until dice=$(bash $ACTUAL/comprobar.sh api 2>&1); do
	[ $SECONDS -lt $limite ] || {
		echo "$dice" >&2
		sale "la versión $commit quedó puesta, pero la API no está lista"
	}
	sleep 0.5
done
echo "$dice"
echo "instalada la versión $commit"
