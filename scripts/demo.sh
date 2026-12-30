#!/usr/bin/env bash
# RutBusiness en tu equipo, con datos inventados, en un comando:
#     ./scripts/demo.sh
# Necesita Rust (la versión de rust-toolchain.toml) y Node 22 o más.
# La primera vez compila el servidor y tarda varios minutos.
# Los datos van a una carpeta temporal que se borra al salir (Ctrl+C).
#
# DEMO_PORT (4173) y DEMO_API_PORT (18080) cambian los puertos.
# DEMO_PROBAR=1 levanta todo, comprueba que responde y sale.
# DEMO_CAPTURAS=carpeta saca las capturas (scripts/capturas.mjs) y sale.
set -euo pipefail
cd "$(dirname "$0")/.."

export DEMO_PORT=${DEMO_PORT:-4173} DEMO_API_PORT=${DEMO_API_PORT:-18080}
export DEMO_URL=http://127.0.0.1:$DEMO_PORT
export DEMO_PUESTO=puesto-demo DEMO_CORREO=rosa@ejemplo.cl
DEMO_CLAVE=$(od -An -N6 -tx1 /dev/urandom | tr -d ' \n')
export DEMO_CLAVE

for programa in cargo node npm curl; do
  command -v "$programa" >/dev/null || { echo "Falta instalar: $programa"; exit 1; }
done
for puerto in "$DEMO_PORT" "$DEMO_API_PORT"; do
  if curl -s -o /dev/null "http://127.0.0.1:$puerto"; then
    echo "El puerto $puerto está ocupado. Cambia DEMO_PORT o DEMO_API_PORT."; exit 1
  fi
done

datos=$(mktemp -d)
api_pid='' web_pid=''
salir() {
  [ -z "$web_pid" ] || kill "$web_pid" 2>/dev/null || true
  [ -z "$api_pid" ] || kill "$api_pid" 2>/dev/null || true
  wait 2>/dev/null || true
  rm -rf -- "$datos"
}
trap salir EXIT
trap 'exit 130' INT TERM

echo "1/4 Compilando el servidor…"
cargo build --locked -p api -p cli
bin=${CARGO_TARGET_DIR:-target}/debug

echo "2/4 Armando la web…"
[ -d client/node_modules ] || (cd client && npm ci --no-audit --no-fund)
(cd client && VITE_DEFAULT_SERVER_URL=$DEMO_URL \
  npx vite build --mode web --outDir "$datos/web" --emptyOutDir --logLevel warn)

echo "3/4 Creando el puesto…"
export PHARMA__DB__PATH=$datos/db
PHARMA__JWT__SECRET=$(od -An -N32 -tx1 /dev/urandom | tr -d ' \n')
export PHARMA__JWT__SECRET
export PHARMA__BIND=127.0.0.1:$DEMO_API_PORT PHARMA__BACKUP__ENABLED=false RUST_LOG=${RUST_LOG:-warn}
"$bin/pharma" migrate >/dev/null
"$bin/pharma" tenant-create "Puesto de la Rosa" --slug "$DEMO_PUESTO" >/dev/null
PHARMA_PASSWORD=$DEMO_CLAVE "$bin/pharma" user-create \
  --tenant "$DEMO_PUESTO" --email "$DEMO_CORREO" --roles owner,admin >/dev/null
"$bin/pharma" seed-demo --tenant "$DEMO_PUESTO" --vertical feria >/dev/null

echo "4/4 Levantando…"
"$bin/pharma-api" &
api_pid=$!
(cd client && exec node node_modules/vite/bin/vite.js preview \
  --config vite.demo.config.ts --mode web --outDir "$datos/web" --logLevel warn) &
web_pid=$!

listo=''
for _ in $(seq 60); do
  if curl -fs -o /dev/null "$DEMO_URL/health/ready"; then listo=1; break; fi
  kill -0 "$api_pid" 2>/dev/null && kill -0 "$web_pid" 2>/dev/null || break
  sleep 1
done
[ -n "$listo" ] || { echo "No levantó. Revisa los mensajes de arriba."; exit 1; }
node scripts/demo-datos.mjs

cat <<FIN

  RutBusiness de demostración: $DEMO_URL

    Negocio:  $DEMO_PUESTO
    Correo:   $DEMO_CORREO
    Clave:    $DEMO_CLAVE

  Ctrl+C para salir.
FIN

if [ -n "${DEMO_CAPTURAS:-}" ]; then
  node scripts/capturas.mjs
  exit 0
fi
if [ -n "${DEMO_PROBAR:-}" ]; then
  curl -fs "$DEMO_URL/" | grep -q '<title>RutBusiness</title>'
  echo "PRUEBA OK"
  exit 0
fi
wait "$api_pid"
