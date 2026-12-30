#!/usr/bin/env bash
# Prueba el despliegue completo sin tocar esta máquina:
#   bash deploy/nube/probar.sh
# Corre en espacios de nombres propios (usuario, red, procesos y discos en memoria): los guiones
# usan sus rutas y puertos de verdad, y al salir no queda nada. systemctl, pharma-api y pharma son
# de mentira (mentira/). Caddy es el de la imagen caddy:2.9-alpine.
# Necesita docker, python3, curl, ss y un rango en /etc/subuid.
set -euo pipefail

aqui=$(dirname "$(realpath "$0")")
VIEJO=fb93fc49a637c8ac8476829997543b91b75bd18f # su Caddyfile y su unidad tienen que fallar

if [ "${1:-}" != --adentro ]; then
	tmp=$(mktemp -d)
	trap 'rm -rf "$tmp"' EXIT
	cp -r "$aqui" "$tmp/nube"
	for f in Caddyfile rutbusiness-api.service; do
		git -C "$aqui" show "$VIEJO:deploy/nube/$f" >"$tmp/viejo-$f"
	done
	contenedor=$(docker create caddy:2.9-alpine)
	docker cp -q "$contenedor:/usr/bin/caddy" "$tmp/caddy" 2>/dev/null
	docker rm "$contenedor" >/dev/null
	unshare --user --map-root-user --map-auto --mount --net --pid --fork --kill-child --mount-proc \
		bash "$tmp/nube/probar.sh" --adentro
	exit
fi

# --- adentro: root de mentira, sin red y con discos en memoria ---

mount -t tmpfs tmpfs /mnt
P=/mnt/prueba
cp -r "$(dirname "$aqui")" "$P"
N=$P/nube
mkdir /mnt/etc
for f in ld.so.cache nsswitch.conf ssl ca-certificates login.defs pam.d; do
	cp -r "/etc/$f" /mnt/etc/ 2>/dev/null || true
done
echo '127.0.0.1 localhost' >/mnt/etc/hosts
echo 'root:x:0:0::/root:/bin/bash' >/mnt/etc/passwd
echo 'root:x:0:' >/mnt/etc/group
echo 'root:!::::::' >/mnt/etc/shadow
: >/mnt/etc/gshadow
mount --bind /mnt/etc /etc
for d in /opt /var /run /home /root /tmp; do mount -t tmpfs tmpfs "$d"; done
ip link set lo up
cd /mnt

export PATH=$N/mentira:/usr/sbin:/usr/bin:/sbin:/bin
export CURL_CA_BUNDLE=/var/lib/caddy/.local/share/caddy/pki/authorities/local/root.crt
export RB_ESPERA=30
NOMBRE=nube.prueba
SECRETO=$(openssl rand -hex 32)
A=$(printf 'a%.0s' {1..40})
B=$(printf 'b%.0s' {1..40})
ENV=/etc/rutbusiness/api.env
UNIDAD=/etc/systemd/system/rutbusiness-api.service
ACTUAL=/opt/rutbusiness/actual

casos=0
malos=0
bien() { casos=$((casos + 1)) && echo "bien  $*"; }
mal() { casos=$((casos + 1)) && malos=$((malos + 1)) && echo "MAL   $*"; }

# caso <qué se prueba> <pasa|falla> <texto que tiene que decir> <comando...>
caso() {
	local que=$1 espera=$2 texto=$3 salida resultado=pasa
	shift 3
	salida=$("$@" 2>&1) || resultado=falla
	if [[ $salida == *"$SECRETO"* ]]; then
		mal "$que: mostró el secreto"
	elif [ "$resultado" != "$espera" ]; then
		mal "$que: $resultado y tenía que ser $espera" && echo "$salida" | sed 's/^/        /'
	elif [[ $salida != *"$texto"* ]]; then
		mal "$que: no dice «$texto»" && echo "$salida" | sed 's/^/        /'
	else
		bien "$que"
	fi
}
# igual <qué se prueba> <obtenido> <esperado>
igual() { if [ "$2" = "$3" ]; then bien "$1"; else mal "$1: «$2» y tenía que ser «$3»"; fi; }

# paquete <commit> <modo>: deja en /tmp/<commit>-<modo> lo que entrega compilar.sh, con permisos cerrados.
paquete() {
	local d=/tmp/$1-$2
	mkdir -p /tmp/binarios
	sed "s/^MODO = \"sana\"/MODO = \"$2\"/" "$N/mentira/pharma-api" >/tmp/binarios/pharma-api
	cp "$N/mentira/pharma" /tmp/binarios/pharma
	bash "$N/empaquetar.sh" /tmp/binarios "$1" "$d" && chmod -R go= "$d"
}
instalar() { bash "$1/instalar.sh" "$1"; }
comprobar() { bash "$N/comprobar.sh"; }

pone_env() {
	mkdir -p /etc/rutbusiness
	sed "s/^PHARMA__JWT__SECRET=.*/PHARMA__JWT__SECRET=$SECRETO/" "$N/api.env.ejemplo" >$ENV
	chmod 640 $ENV
}
caja_nueva() {
	rm -f /run/mentira/falla-stop
	systemctl stop rutbusiness-api caddy
	find /opt /var /run /etc/systemd /etc/caddy /etc/rutbusiness -mindepth 1 -delete 2>/dev/null || true
	sed -i '/^rutbusiness:/d' /etc/passwd /etc/group /etc/shadow /etc/gshadow
	mkdir -p /etc/systemd/system /etc/caddy /var/lib/caddy /var/log/caddy /run/mentira
	pone_env
}
# pone_caddy <Caddyfile>: los pasos del README, con certificado local porque aquí no hay red.
pone_caddy() {
	local agregado=/etc/systemd/system/caddy.service.d/rutbusiness.conf
	printf '%s\n' '[Service]' 'Environment=HOME=/var/lib/caddy' \
		"ExecStart=$P/caddy run --environ --config /etc/caddy/Caddyfile" >/etc/systemd/system/caddy.service
	[ ! -f "$N/caddy-nombre.conf" ] || install -D -m 644 "$N/caddy-nombre.conf" "$agregado"
	[ ! -f "$agregado" ] || sed -i "s/CAMBIAME/$NOMBRE/" "$agregado"
	{ printf '{\n\tlocal_certs\n\tskip_install_trust\n}\n' && cat "$1"; } >/etc/caddy/Caddyfile
	systemctl daemon-reload
	systemctl restart caddy
	for _ in {1..100}; do [ "$(codigo /health/ready)" = 000 ] || return 0; sleep 0.1; done
}
# codigo <ruta> [opciones de curl]
codigo() {
	local ruta=$1
	shift
	curl -s -o /dev/null -m 20 --path-as-is --resolve "$NOMBRE:443:127.0.0.1" -w '%{http_code}' "$@" \
		"https://$NOMBRE$ruta" || true
}
foto() { # todo lo que instalar.sh puede cambiar, menos las fechas
	find /opt /etc/systemd /etc/rutbusiness /var/lib/rutbusiness /etc/passwd -printf '%p %M %u %g %l\n' 2>/dev/null | sort
	find /opt /etc/systemd /etc/rutbusiness /etc/passwd -type f -exec sha256sum {} + 2>/dev/null | sort
}
version_viva() { curl -s -m 10 http://127.0.0.1:8080/ || true; }

echo "== Caddyfile =="

CERRADAS=(/docs /docs/ /docs/openapi.json /docs%2Fopenapi.json //docs /DOCS /metrics /agent/did /agent/inbox
	/api/v1/admin/backup /api/v1/admin/backup/ /app /app/)
ABIERTAS=(/ /health/live /health/ready /api/v1/auth/login /api/v1/admin/otra /api/v1/agent-orders /documento)
head -c 5900000 /dev/zero >/tmp/5.9MB
head -c 6100000 /dev/zero >/tmp/6.1MB
fallas_caddyfile() { # una línea por cada cosa que el Caddyfile no cumple
	local r c
	pone_caddy "$1"
	for r in "${CERRADAS[@]}"; do c=$(codigo "$r") && [ "$c" = 404 ] || echo "$r contesta $c"; done
	for r in "${ABIERTAS[@]}"; do c=$(codigo "$r") && [ "$c" = 200 ] || echo "$r contesta $c"; done
	c=$(codigo /api/v1/user-backup --data-binary @/tmp/5.9MB) && [ "$c" = 200 ] || echo "5.9MB contesta $c"
	c=$(codigo /api/v1/user-backup --data-binary @/tmp/6.1MB) && [ "$c" = 413 ] || echo "6.1MB contesta $c"
}
caja_nueva
PHARMA__BIND='' "$N/mentira/pharma-api" &
api_suelta=$!
igual "cierra las rutas internas, deja pasar las demás y corta en 6 MB" "$(fallas_caddyfile "$N/Caddyfile")" ""
viejo=$(fallas_caddyfile "$P/viejo-Caddyfile")
for r in /docs /metrics /agent/did /api/v1/admin/backup /app 5.9MB; do
	if [[ $viejo == *"$r contesta"* ]]; then bien "el de fb93fc4 falla en $r"; else mal "el de fb93fc4 pasa en $r"; fi
done
kill $api_suelta

echo "== unidad =="

valor() { awk -F= -v s="[$2]" -v c="$3" '/^\[/ { en = ($0 == s) } en && $1 == c { v = $2 } END { print v }' "$1"; }
fallas_unidad() {
	caja_nueva
	rm $ENV
	useradd --system --user-group rutbusiness
	mkdir -p /var/lib/rutbusiness $ACTUAL /opt/rutbusiness/bin
	cp "$N/mentira/pharma-api" $ACTUAL/
	cp "$N/mentira/pharma-api" /opt/rutbusiness/bin/
	cp "$1" $UNIDAD
	if systemctl start rutbusiness-api 2>/dev/null; then echo "parte sin api.env"; fi
	[ "$(valor "$1" Service Restart)" = always ] || echo "no vuelve siempre"
	[ "$(valor "$1" Unit StartLimitIntervalSec)" = 0 ] || echo "puede dejar de volver"
}
igual "sin api.env no parte, y nunca deja de volver" "$(fallas_unidad "$N/rutbusiness-api.service")" ""
igual "la de fb93fc4 falla" "$(fallas_unidad "$P/viejo-rutbusiness-api.service")" \
	"$(printf '%s\n' 'parte sin api.env' 'puede dejar de volver')"

echo "== instalar.sh: no empieza si algo está mal =="

paquete "$A" sana
paquete "$B" sana
# no_empieza <qué se prueba> <texto> <carpeta>: además de fallar, no cambia nada.
no_empieza() {
	local antes viva
	antes=$(foto) viva=$(version_viva)
	caso "$1" falla "$2" instalar "$3"
	[ "$(foto)$(version_viva)" = "$antes$viva" ] || mal "$1: cambió algo"
}
caja_nueva
for campo in bind db.path db.namespace db.database jwt.secret jwt.issuer jwt.ttl_seconds otlp.service_name; do
	v=PHARMA__${campo^^} && v=${v/./__}
	sed -i "/^$v=/d" $ENV
	no_empieza "api.env sin $campo" "$campo" "/tmp/$A-sana"
	pone_env
	sed -i "s/^$v=.*/$v=/" $ENV
	no_empieza "api.env con $campo vacío" "$campo" "/tmp/$A-sana"
	pone_env
done
sed -i 's/^PHARMA__JWT__TTL_SECONDS=.*/PHARMA__JWT__TTL_SECONDS=una-hora/' $ENV
no_empieza "pharma config rechaza un valor" "pharma config" "/tmp/$A-sana"
cp "$N/api.env.ejemplo" $ENV
no_empieza "api.env con el secreto en CAMBIAME" CAMBIAME "/tmp/$A-sana"
rm $ENV
no_empieza "falta api.env" "$ENV" "/tmp/$A-sana"
pone_env
sed -i 's/^PHARMA__BIND=.*/PHARMA__BIND=0.0.0.0:8080/' $ENV
no_empieza "api.env manda a escuchar en 0.0.0.0" bind "/tmp/$A-sana"
pone_env
touch /etc/systemd/system/pharma-api.service
no_empieza "existe pharma-api.service" "se mudan los datos" "/tmp/$A-sana"
rm /etc/systemd/system/pharma-api.service
python3 -m http.server 8080 --bind 127.0.0.1 >/dev/null 2>&1 &
ajeno=$!
until [ -n "$(version_viva)" ]; do sleep 0.1; done
no_empieza "el puerto es de otro programa" "se mudan los datos" "/tmp/$A-sana"
kill $ajeno
cp -r "/tmp/$A-sana" /tmp/cortada
truncate -s 100 /tmp/cortada/pharma-api
no_empieza "la carpeta llegó a medias" incompleta /tmp/cortada

echo "== configurar.sh =="

rm -r /etc/rutbusiness
salida=$(bash "$N/configurar.sh" 2>&1) || true
nuevo=$(sed -n 's/^PHARMA__JWT__SECRET=//p' $ENV)
if [[ $nuevo =~ ^[0-9a-f]{64}$ ]]; then bien "crea un secreto al azar"; else mal "crea un secreto al azar: $salida"; fi
if [[ -n $nuevo && $salida != *"$nuevo"* ]]; then bien "no muestra el secreto"; else mal "no muestra el secreto"; fi
igual "lo demás queda como el ejemplo" "$(sed 's/^PHARMA__JWT__SECRET=.*/PHARMA__JWT__SECRET=CAMBIAME/' $ENV)" "$(<"$N/api.env.ejemplo")"
igual "solo deja api.env, cerrado" "$(find /etc/rutbusiness -mindepth 1 -printf '%f %m\n')" "api.env 640"
sed -i 's#^PHARMA__DB__PATH=.*#PHARMA__DB__PATH=/otra/ruta#' $ENV
antes=$(sha256sum $ENV)
caso "repetirlo avisa" pasa "no lo toqué" bash "$N/configurar.sh"
igual "repetirlo no cambia la configuración" "$(sha256sum $ENV)" "$antes"
rm -r /etc/rutbusiness
bash "$N/configurar.sh" >/dev/null
caso "comprobar.sh acepta lo que crea" pasa "" bash "$N/comprobar.sh" antes "/tmp/$A-sana/pharma"
pone_env

echo "== instalar.sh: instala, repite y cambia de versión =="

caso "caja limpia" pasa "$A" instalar "/tmp/$A-sana"
igual "atiende la versión instalada" "$(version_viva)" "$A"
igual "la API corre como rutbusiness" "$(stat -c %U "/proc/$(systemctl show -p MainPID --value rutbusiness-api)")" rutbusiness
igual "api.env solo lo leen root y el servicio" "$(stat -c '%U %G %a' $ENV)" "root rutbusiness 640"
igual "queda encendida para el próximo arranque" "$(systemctl is-enabled rutbusiness-api && echo sí)" sí
if [ -f "$N/backup.timer" ]; then
	igual "deja la copia diaria encendida" "$(systemctl is-enabled backup-rutbusiness.timer && stat -c %a /opt/rutbusiness/bin/backup.sh)" 750
fi
antes=$(foto)
caso "repetir la misma" pasa "$A" instalar "/tmp/$A-sana"
igual "repetir deja todo igual" "$(foto)" "$antes"
touch /run/mentira/falla-stop
no_empieza "la parada falla" detener "/tmp/$B-sana"
rm /run/mentira/falla-stop
flock /run/rutbusiness-backup.lock sleep 60 &
copia=$!
until ! flock -n /run/rutbusiness-backup.lock true; do sleep 0.1; done
RB_ESPERA=1 no_empieza "hay una copia en curso" copia "/tmp/$B-sana"
pkill -P $copia sleep
wait $copia || true
touch /run/mentira/corta
caso "corte a la mitad" falla "" instalar "/tmp/$B-sana"
caso "se repite tras el corte" pasa "$B" instalar "/tmp/$B-sana"
igual "atiende la versión nueva" "$(version_viva)" "$B"
igual "queda la anterior y nada a medias" "$(ls -A /opt/rutbusiness/versiones)" "$(printf '%s\n' "$A" "$B")"
caso "vuelve a la anterior con la carpeta que quedó en la caja" pasa "$A" instalar "/opt/rutbusiness/versiones/$A"
igual "atiende la anterior" "$(version_viva)" "$A"
if [ -f "$N/backup.timer" ]; then
	sed -i '/ backup\./d' "/tmp/$A-sana/SHA256SUMS"
	rm "/tmp/$A-sana"/backup.*
	caso "una versión sin backup.* también se instala" pasa "$A" instalar "/tmp/$A-sana"
	caso "y después una que sí la trae" pasa "$B" instalar "/tmp/$B-sana"
fi

echo "== comprobar.sh =="

pone_caddy "$N/Caddyfile"
caso "todo bien" pasa "" comprobar
echo '# cambiada a mano' >>$UNIDAD
caso "la unidad no es la de la versión" falla "no es la de esta versión" comprobar
cp $ACTUAL/rutbusiness-api.service $UNIDAD
if [ -f "$N/backup.timer" ]; then
	rm /run/mentira/backup-rutbusiness.timer.enabled
	caso "la copia diaria está apagada" falla "copia diaria" comprobar
	systemctl enable backup-rutbusiness.timer
fi
for campo in bind db.path db.namespace db.database jwt.secret jwt.issuer jwt.ttl_seconds otlp.service_name; do
	v=PHARMA__${campo^^} && v=${v/./__}
	sed -i "/^$v=/d" $ENV
	caso "api.env sin $campo" falla "$campo" comprobar
	pone_env
done
sed -i 's/^PHARMA__JWT__SECRET=.*/PHARMA__JWT__SECRET=CAMBIAME/' $ENV
caso "el secreto sigue en CAMBIAME" falla CAMBIAME comprobar
rm $ENV
caso "falta api.env" falla "$ENV" comprobar
pone_env
chmod 644 $ENV
caso "cualquiera puede leer api.env" falla "$ENV" comprobar
pone_env
for r in docs metrics agent api/v1/setup api/v1/admin/backup app; do
	sed -E ":x; s#(@cerradas path.*) /$r(/\*)?( |\$)#\1\3#; tx" "$N/Caddyfile" >/tmp/Caddyfile
	pone_caddy /tmp/Caddyfile
	caso "Caddy deja pasar /$r" falla "/$r" comprobar
done
pone_caddy "$N/Caddyfile"
systemctl stop caddy
caso "Caddy caído" falla caddy comprobar
rm /etc/systemd/system/caddy.service.d/rutbusiness.conf
systemctl daemon-reload
printf ':443 {\n\ttls internal\n\trespond 404\n}\n' >/etc/caddy/Caddyfile
systemctl start caddy
caso "Caddy sin el nombre del sitio" falla RUTAGENT_HOST comprobar
pone_caddy "$N/Caddyfile"
systemctl stop rutbusiness-api
caso "API caída" falla rutbusiness-api comprobar
for modo in 503 abierta muerta; do
	paquete "$B" $modo
	case $modo in 503) dice=503 ;; abierta) dice=0.0.0.0 ;; muerta) dice=rutbusiness-api ;; esac
	caso "instalar.sh avisa: API $modo" falla "$dice" instalar "/tmp/$B-$modo"
	caso "API $modo" falla "$dice" comprobar
done

echo "== guiones =="

for f in "$N"/*.sh; do caso "se lee sin errores: ${f##*/}" pasa "" bash -n "$f"; done

echo "== $((casos - malos)) de $casos bien =="
[ "$malos" = 0 ]
