#!/usr/bin/env bash
# Dice si la nube está lista. En la caja:
#   sudo bash /opt/rutbusiness/actual/comprobar.sh
# instalar.sh usa dos partes: `antes <pharma>`, para decidir si empieza, y `api`, para saber si quedó lista.
# Nunca muestra un valor de api.env, solo el nombre del campo.
set -uo pipefail

ENV=/etc/rutbusiness/api.env
DATOS=/var/lib/rutbusiness
ACTUAL=/opt/rutbusiness/actual
API=rutbusiness-api.service
CAMPOS=(bind db.path db.namespace db.database jwt.secret jwt.issuer jwt.ttl_seconds otlp.service_name)
# La misma lista que cierra el Caddyfile.
CERRADAS=(/docs /docs/openapi.json /metrics /agent/did /agent/inbox /api/v1/setup /api/v1/admin/backup /app)

fallas=0
bien() { echo "OK   $*"; }
mal() { echo "FAIL $*" && fallas=$((fallas + 1)); }

[ "$(id -u)" = 0 ] || { echo "córrelo con sudo" >&2 && exit 1; }
for c in systemctl ss curl; do
	command -v "$c" >/dev/null || { echo "falta el programa $c" >&2 && exit 1; }
done

# api.env se lee como lo lee systemd: sin expandir ni ejecutar nada.
declare -A VALOR=()
PUERTO=
lee_env() {
	local linea n=0
	[ -f $ENV ] || { mal "falta $ENV" && return; }
	while IFS= read -r linea || [ -n "$linea" ]; do
		n=$((n + 1))
		[[ $linea =~ ^[[:space:]]*([#\;]|$) ]] && continue
		if [[ $linea =~ ^[[:space:]]*([A-Za-z_][A-Za-z0-9_]*)=[[:space:]]*([^\"\'\\]*)$ ]]; then
			VALOR[${BASH_REMATCH[1]}]=${BASH_REMATCH[2]%"${BASH_REMATCH[2]##*[![:space:]]}"}
		else
			mal "$ENV, línea $n: va CAMPO=valor, sin comillas ni barras invertidas"
		fi
	done <$ENV
	[[ ${VALOR[PHARMA__BIND]:-} =~ ^127\.0\.0\.1:([0-9]+)$ ]] && PUERTO=${BASH_REMATCH[1]}
}

config_de() ( # la configuración que vería la API: mismo entorno y misma carpeta
	unset "${!PHARMA@}"
	for v in "${!VALOR[@]}"; do export "$v=${VALOR[$v]}"; done
	cd $DATOS 2>/dev/null || cd /
	exec "$1" config
)

revisa_env() {
	local campo v antes=$fallas
	[ -f $ENV ] || return
	[[ $(stat -c %a $ENV) == *0 ]] || mal "$ENV lo puede leer cualquiera: chmod 640"
	for campo in "${CAMPOS[@]}"; do
		v=PHARMA__${campo^^} && v=${v/./__}
		[ -n "${VALOR[$v]:-}" ] || mal "$ENV: falta $campo ($v)"
	done
	for v in "${!VALOR[@]}"; do
		[[ ${VALOR[$v]} != *CAMBIAME* ]] || mal "$ENV: $v sigue en CAMBIAME"
	done
	[ -n "$PUERTO" ] || mal "$ENV: bind (PHARMA__BIND) tiene que ser 127.0.0.1:puerto"
	config_de "$1" &>/dev/null ||
		mal "pharma config no acepta la configuración. No muestro el detalle porque cita valores: revisa que jwt.ttl_seconds sea un número y, si existe, $DATOS/config/"
	[ $fallas != "$antes" ] || bien "$ENV completo"
}

revisa_que_no_haya_otra() {
	local nuestro otros
	! systemctl cat pharma-api.service &>/dev/null ||
		mal "existe pharma-api.service, de la instalación anterior: primero se mudan los datos"
	[ -n "$PUERTO" ] || return
	nuestro=$(systemctl show -p MainPID --value $API 2>/dev/null)
	otros=$(ss -H -ltnp "sport = :$PUERTO") || mal "ss no pudo decir quién usa el puerto $PUERTO"
	otros=$(grep -v "pid=${nuestro:-0}," <<<"$otros" | grep .)
	[ -z "$otros" ] || mal "el puerto $PUERTO ya es de otro programa: si es otra API, primero se mudan los datos"
}

revisa_instalado() {
	local u version
	version=$(realpath -e $ACTUAL) || { mal "falta $ACTUAL: corre instalar.sh" && return; }
	bien "versión ${version##*/}"
	cmp -s $ACTUAL/$API /etc/systemd/system/$API || mal "la unidad $API no es la de esta versión: repite instalar.sh"
	[ -f $ACTUAL/backup.timer ] || return
	for u in backup-rutbusiness.service backup-rutbusiness.timer; do
		[ -f /etc/systemd/system/$u ] || mal "falta $u: repite instalar.sh"
	done
	systemctl is-enabled --quiet backup-rutbusiness.timer || mal "la copia diaria no está encendida: repite instalar.sh"
}

revisa_api() {
	local pid escucha escuchas codigo
	if ! systemctl is-active --quiet $API; then
		mal "$API no está corriendo: journalctl -u rutbusiness-api -n 50"
		return
	fi
	pid=$(systemctl show -p MainPID --value $API)
	escuchas=$(ss -H -ltnp | grep "pid=$pid," | awk '{ print $4 }')
	for escucha in $escuchas; do
		[[ $escucha == 127.0.0.1:* || $escucha == "[::1]:"* ]] || mal "la API escucha en $escucha: se ve desde afuera, sin Caddy"
	done
	[ -n "$PUERTO" ] || return
	grep -qxF "127.0.0.1:$PUERTO" <<<"$escuchas" || mal "la API no escucha en 127.0.0.1:$PUERTO"
	codigo=$(curl -s -o /dev/null -m 10 --noproxy '*' -w '%{http_code}' "http://127.0.0.1:$PUERTO/health/ready")
	if [ "$codigo" = 200 ]; then bien "la API está lista"; else mal "la API no está lista: /health/ready contesta $codigo"; fi
}

por_caddy() { # el código que ve internet, preguntado a esta misma caja
	curl -s -o /dev/null -m 10 --noproxy '*' --connect-to ::127.0.0.1: -w '%{http_code}' "https://$1$2"
}

revisa_caddy() {
	local nombre ruta codigo antes=$fallas
	if ! systemctl is-active --quiet caddy.service; then
		mal "caddy no está corriendo: nadie puede entrar"
		return
	fi
	nombre=$(systemctl show -p Environment --value caddy.service | tr ' ' '\n' | sed -n 's/^RUTAGENT_HOST=//p' | tail -n 1)
	if [[ -z $nombre || $nombre == *CAMBIAME* ]]; then
		mal "a caddy no le llega RUTAGENT_HOST: falta /etc/systemd/system/caddy.service.d/rutbusiness.conf con el nombre del sitio"
		return
	fi
	codigo=$(por_caddy "$nombre" /health/ready)
	# Sin esto, un Caddy que no conoce el sitio parecería tener todo cerrado.
	[ "$codigo" = 200 ] || mal "https://$nombre/health/ready contesta $codigo (000: sin certificado o sin respuesta)"
	for ruta in "${CERRADAS[@]}"; do
		codigo=$(por_caddy "$nombre" "$ruta")
		[ "$codigo" = 404 ] || mal "$ruta tiene que contestar 404 en internet y contesta $codigo"
	done
	[ $fallas != "$antes" ] || bien "https://$nombre atiende y tiene cerradas las rutas internas"
}

lee_env
case ${1:-todo} in
antes) revisa_env "$2"; revisa_que_no_haya_otra ;;
api) revisa_api ;;
todo) revisa_instalado; revisa_env $ACTUAL/pharma; revisa_api; revisa_caddy ;;
esac
[ $fallas = 0 ]
