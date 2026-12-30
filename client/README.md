# RutBusiness Client

Frontend en TypeScript sin framework, con Vite. Tiene tres destinos:

- Escritorio (Tauri 2): `npm run dev`, `npm run build`, `npm run tauri dev|build`.
  Cada `invoke` llega por IPC a un comando Rust de `src-tauri/`.
- Web y PWA: `npm run dev:web`, `npm run build:web`. Es el mismo frontend. En
  `--mode web`, Vite reemplaza `@tauri-apps/api/core` por `src/web-transport/`,
  que convierte `invoke` en `fetch`, y el updater por un módulo vacío.
- Móvil (Tauri 2): ver más abajo.

La app Android nativa es otra y vive en [`client-android/`](../client-android/README.md).
La razón de compartir el frontend está en
[ADR-0015](../docs/adr/README.md).

## Web (PWA)

```bash
npm run build:web                   # salida en dist-web/
npm run dev:web
npx vite preview --outDir dist-web
```

- El servidor se fija al compilar con `VITE_DEFAULT_SERVER_URL` (si falta,
  `https://api.rutbusiness.cl`). La web siempre usa ese servidor. El escritorio
  recuerda el que eligió la persona.
- El token se guarda en memoria y en `sessionStorage`, nunca en `localStorage`:
  recargar mantiene la sesión y cerrar la pestaña la termina.
- `public/sw.js` guarda en caché solo los archivos estáticos. Los datos siempre
  van a la red.
- Imprimir en la impresora térmica, abrir el cajón y actualizar la app solo
  existen en el escritorio. En la web el punto de venta imprime con
  `window.print()`.

### Publicar

`dist-web/` es un sitio estático. El servidor bloquea otros orígenes, así que hay
que autorizar el del sitio en `config/local.toml`, en el directorio de trabajo de
`pharma-api`, y reiniciarlo. Las listas no se pueden definir con variables
`PHARMA__*`.

```toml
[cors]
allowed_origins = ["https://tienda.example.com"]
```

## Móvil (Android, con Tauri)

Las mismas vistas compiladas como app; `invoke` va por IPC, igual que en el
escritorio.

Requisitos: JDK 17 o superior, Android SDK (platform y build-tools 34), NDK 27,
y los targets de Rust:

```bash
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
```

Define `ANDROID_HOME`, `NDK_HOME` y `JAVA_HOME`. En Windows también hacen falta
las MSVC Build Tools (workload VCTools), porque los build scripts se compilan para
el host; sin ellas falla con `linker link.exe not found`. Si falta `NDK_HOME`,
`tauri android init` falla con un mensaje sobre `cmdline-tools`.

```bash
npm run android:dev
npm run android:build     # APK; agrega `-- --target x86_64` para un solo ABI
```

No uses `cargo build --target …-android` directamente: el compilador y el linker
del NDK los inyecta Tauri.

El APK de release sale sin firmar. Para probarlo, fírmalo con `apksigner` y el
keystore de debug. Para publicar se usa un keystore propio.

En el emulador, el computador anfitrión es `10.0.2.2`, no `localhost`. En un
teléfono real se usa la IP del computador en la red local, con el servidor
escuchando en `0.0.0.0`.

Las vistas se diseñaron para escritorio: en pantallas chicas las tablas piden
scroll horizontal y los atajos suponen un teclado.

iOS requiere macOS y Xcode (`npm run ios:init`, `npm run ios:dev`). No se ha
probado.

## Servidor local para desarrollo

Desde la raíz del repo. Crea los datos antes de arrancar el servidor: la base
embebida admite un solo proceso.

```bash
export PHARMA_ALLOW_INSECURE_JWT=1          # solo desarrollo
export PHARMA__DB__PATH="$PWD/data/surreal" # ruta absoluta
export PHARMA_PASSWORD="<tu contraseña>"
cargo run -p cli -- migrate
cargo run -p cli -- tenant-create "Principal" --slug principal
cargo run -p cli -- user-create --tenant principal --email admin@example.com --roles owner
cargo run -p cli -- seed-demo --tenant principal --vertical minimarket
cargo run -p api
```

Con una ruta relativa, el servidor la ancla a su directorio de instalación y abre
otra base: el ingreso responde «Credenciales inválidas». El campo Sucursal del
ingreso es el slug (`principal`).

## Pruebas

`npm test` corre Vitest. `npm run gate` corre la compilación de escritorio, las
pruebas, la compilación web y el [e2e](./e2e/README.md).
