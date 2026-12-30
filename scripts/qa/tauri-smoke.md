# Prueba manual de la app de escritorio

Las pruebas automáticas cubren la lógica y el contrato HTTP, pero no abren la
ventana. Esta guía recorre el binario real (WebView2 y el puente `invoke`).
Requiere una sesión de Windows con escritorio.

## 1. Levantar el servidor con datos de demostración

En Git Bash, desde la raíz del repo:

```bash
cargo build --bin pharma --bin pharma-api

export PHARMA__DB__PATH="$(mktemp -d)/surreal"
export PHARMA__BIND="127.0.0.1:8097"
export PHARMA__JWT__SECRET="$(openssl rand -hex 32)"
export PHARMA_PASSWORD="<tu contraseña>"

./target/debug/pharma.exe migrate --dir ./migrations
./target/debug/pharma.exe tenant-create "Demo" --slug demo
./target/debug/pharma.exe user-create --tenant demo --email admin@example.com --roles owner
./target/debug/pharma.exe seed-demo --tenant demo --vertical pharmacy --force

# La base admite un solo proceso: la CLI termina antes de arrancar el servidor.
./target/debug/pharma-api.exe &
curl -fsS http://127.0.0.1:8097/health/ready
```

## 2. Abrir el cliente

```bash
cd client && npm install && npm run tauri dev
```

En la pantalla de ingreso, apunta el servidor a `http://127.0.0.1:8097`.

## 3. Recorrido

Repítelo con `--vertical minimarket`, donde no deben aparecer recetas,
controlados ni principio activo.

1. Ingreso y apertura de caja con un monto inicial.
2. Venta con efectivo y tarjeta, con descuento por línea y global. Revisa el
   vuelto y que el total no baje de cero.
3. Devolución parcial y total por número de orden. Un id inexistente o un motivo
   vacío muestran un error y no envían nada.
4. Arqueo con monto exacto, sobrante y faltante; cierre.
5. Cliente nuevo, venta a su nombre y revisión de puntos, total e historial.

Busca pantallas rotas, errores de `invoke` (nombres de argumentos o formas que no
calzan), foco de teclado, demora al agregar productos y listas que no se
actualizan después de una operación.

Los montos viajan como texto decimal de punta a punta. Si un total aparece como
`NaN`, revisa qué envió la app.

## 3c. Contrato HTTP

Los comandos de `client/src-tauri` autentican y llaman a la API. Antes de abrir la
ventana, `bash scripts/qa/tauri-contract-probe.sh` recorre devoluciones, caja y
clientes contra un servidor real y comprueba que la respuesta traiga los campos
que la app necesita.

## 4. Limpiar

Cierra la ventana, detén `pharma-api` (`kill %1`) y borra el directorio temporal.
