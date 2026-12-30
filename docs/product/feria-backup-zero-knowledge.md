# Copia cifrada del teléfono (feria)

Puesto al día el 2026-12-22, leyendo el código de `main`.

**Estado en una línea:** cifrar, subir, bajar y abrir la copia está escrito; el
depósito donde se guarda viene apagado, así que hoy ningún servidor con la
configuración de fábrica guarda copias.

Decisiones: [ADR-0022](../adr/0022-feria-agent-first-identity-backup.md) (la llave
la tiene la persona), [ADR-0023](../adr/0023-respaldo-real-bucket-r2.md) (cuotas y
rescate) y [ADR-0024](../adr/0024-nube-solo-con-numero.md) (dónde se guarda). Qué lleva la
copia por dentro:
[formato de la copia](./feria-backup-formato.md).

## Qué vuelve y con qué

Si el teléfono se pierde, hay dos caminos y cada uno devuelve cosas distintas.

| Qué | Dónde vive | Vuelve con |
|---|---|---|
| Ventas que ya llegaron al servidor | Servidor | La cuenta |
| Fiados y abonos | Servidor | La cuenta |
| Productos y precios | Servidor | La cuenta |
| Ventas que no alcanzaron a enviarse | Solo en el teléfono | La tarjeta, si había una copia guardada |
| Rubro elegido | Teléfono y servidor | La cuenta o la tarjeta |

La tarjeta **no** devuelve fiados ni productos: la copia de hoy no los trae. La
cuenta **no** devuelve las ventas que quedaron esperando en el teléfono perdido.

## Qué protege la copia y qué no

**Protege** lo que va dentro del sobre cifrado. Se cifra en el teléfono, y el
servidor recibe el sobre cerrado. No tiene la llave ni una ruta que la pida. Lo
revisa la prueba `crates/api/tests/user_backup_zero_knowledge.rs`.

**No protege** lo demás:

- Los fiados, las ventas y los productos que están en el servidor son legibles
  para quien lo administra. «El servidor no puede leerlo» vale solo para el sobre.
- Del sobre, el servidor sí ve de qué negocio es, cuánto pesa, su huella SHA-256,
  la fecha y la etiqueta, si trae una.
- Quien tenga la tarjeta y el nombre del negocio puede bajar la copia y abrirla.
- Si se pierde la tarjeta, la copia no se puede abrir. No hay forma de recuperar
  la clave, tampoco pidiéndola a soporte.
- Una venta cobrada después de la última copia no está en ninguna copia.

## La tarjeta

- Trae **12 palabras** y **5 bloques de 4 caracteres**. Las dos formas son la
  misma clave: basta una. Manda el teléfono (`BLOQUES_TARJETA` en
  `ClaveDelNegocio.kt`).
- Trae el nombre corto del negocio, que también hace falta para el rescate.
- El código QR lleva el nombre y los bloques, nunca las 12 palabras:
  `rutbusiness-rescue:v1:<negocio>:<5 bloques>`.
- Se muestra una vez, a pantalla completa, al entrar con el rubro feria. Se puede
  copiar, compartir, imprimir o guardar como PDF.
- La app no guarda la clave. La pide cada vez que se prepara o se abre una copia.

## Cómo se guarda una copia

No es automático: la persona abre las ventas pendientes, escribe la tarjeta y toca
«Preparar respaldo».

| Paso | Dónde | Qué pasa |
|---|---|---|
| Armar | Teléfono | Junta la cola de ventas, el rubro y el nombre del aparato. Con la cola vacía no se arma sobre |
| Sacar la llave | Teléfono | PBKDF2-HMAC-SHA256, 210.000 vueltas |
| Cifrar | Teléfono | AES-256-GCM, sobre `RB1` |
| Dejar una a mano | Teléfono | El último sobre queda cifrado en el disco del aparato |
| Subir | `POST /api/v1/user-backup` | Va el sobre en base64, sus datos y la huella de la prueba de retiro. Nunca la tarjeta |
| Revisar | Servidor | Forma, huella, tamaño y cuotas |
| Guardar | Servidor | Según el depósito. Apagado contesta `accepted: false` y la razón |

## El depósito

Se elige en `config/default.toml`, sección `[user_backup]`, campo `backend`.

| Valor | Qué hace | Estado |
|---|---|---|
| `none` | Revisa y no guarda | Es el valor de fábrica |
| `memory` | Guarda en la memoria del proceso | Solo para probar: **se borra al reiniciar** |
| `s3` | Guarda en un bucket compatible con S3 | Escrito; no es el camino elegido |
| En la base de datos que ya existe | Detrás del mismo `BlobStore` | **Decidido, sin escribir** |

Para probar en un equipo propio, la variable es:

```
PHARMA__USER_BACKUP__BACKEND=memory
```

El prefijo es `PHARMA` y el separador son dos guiones bajos
(`crates/core/src/config.rs`).

### Límites

| Límite | Valor |
|---|---|
| Versiones por negocio | 5; al entrar otra sale la más vieja |
| Espera entre subidas | 900 segundos |
| Subidas por día (UTC) | 6 |
| Retención | 400 días |
| Tamaño real de un sobre | Cerca de **1,5 MB** |

La configuración dice 4 MiB (`max_envelope_bytes`), pero un sobre de ese tamaño no
llega. La copia viaja en base64, que la agranda un tercio, y axum rechaza pedidos de
más de 2 MiB. En la nube, Caddy deja pasar 6 MB (`deploy/nube/Caddyfile`, `max_size`),
que alcanzan para 4 MiB en base64: para subir el tope falta solo axum.
Los sobres medidos pesan mucho menos: 108 KB con la cola llena de 200 ventas.

## Flujo restore

**Con la cuenta.** La persona entra en el otro teléfono y la app lee del servidor
los fiados, los productos y los totales de venta. No necesita la tarjeta. La lista
de ventas una por una no está en la app de `main`; existe solo en la rama
`feat/nube-feria`.

**Con la tarjeta, sin sesión.** Desde la pantalla de rescate escribe el nombre del
negocio y las 12 palabras o los 5 bloques. El teléfono calcula una prueba y la
manda a `POST /api/v1/user-backup/rescue`. El servidor guardó solo la huella de esa
prueba; si calza, entrega el sobre y el teléfono lo abre. Para que funcione, la
copia tuvo que subirse con esa huella.

**Con sesión.** Desde las ventas pendientes, «Traer de la nube» baja la copia más
nueva y «Abrir respaldo» la abre con la tarjeta. También abre el último sobre
guardado en el mismo aparato.

En los dos casos con tarjeta, las ventas vuelven a la cola y **hoy salen solas** en
cuanto hay sesión y señal.

### El límite de las 24 horas

Cada venta lleva una clave para que mandarla dos veces no la anote dos veces. El
servidor recuerda esa clave **24 horas** (`IDEMPOTENCY_TTL_HOURS` en
`crates/domain/src/sales/model.rs`). Pasado ese plazo la olvida.

Por eso reenviar no siempre es seguro. Ejemplo: la copia se hizo con una venta en
espera, la venta salió después y el teléfono se perdió a los tres días. Al abrir
la copia, esa venta vuelve a la cola, sale de nuevo y el servidor puede anotarla
otra vez, con su descuento de stock y su plata en la caja. La app no avisa de ese riesgo.

### Otros límites de hoy

- El rescate sin sesión entrega **solo la copia más nueva**
  (`crates/domain/src/user_backup_repo.rs`), aunque el servidor guarde hasta 5. Si
  un teléfono de reemplazo ya subió la suya, tapa la del perdido.
- Una venta que el servidor había rechazado vuelve como si estuviera esperando: se
  borran el rechazo y su motivo.
- Con más de 200 ventas entre la cola y la copia, las que no caben se quedan fuera.
- La copia se abre entera o no se abre. Una fila que la app no entienda, como una
  cantidad de medio kilo, impide abrir todo.

## Qué está hecho y qué falta

**Hecho en `main`:** la tarjeta, el sobre `RB1`, preparar y subir, listar y bajar
con sesión, el rescate sin sesión, las cuotas, la rotación, la retención y el
borrado por la API (`DELETE /api/v1/user-backup/all`).

**La app Android no tiene un botón para borrar las copias.** Entrar con Google está
escrito en la app y en el servidor, y solo se activa si ambos tienen su
identificador de cliente configurado.

**El depósito no se enciende hasta que estén en `main` estas cuatro cosas:**

1. La clave de una venta no vence.
2. La venta rechazada vuelve rechazada, con su motivo, y ninguna venta recuperada
   sale sola.
3. Existe la pantalla donde se revisan y se mandan las ventas recuperadas.
4. El rescate entrega todas las copias de esa tarjeta (hasta 5), no solo la última.

**Otros pendientes:**

- Escribir el depósito que guarda en la base de datos.
- Construir el [formato decidido](./feria-backup-formato.md), que suma productos,
  fiados y el total del día para mirar.
- Decidir si se comprime antes de cifrar.
- `RECOVERY_BLOCK_COUNT` en `crates/domain/src/user_backup.rs` todavía dice 8. Lo
  usan solo sus pruebas; el valor correcto es 5.
- La app todavía nombra, en un mensaje de «Traer de la nube», una variable de
  laboratorio que ningún código lee (`ContenedorDeDestinos.kt`).
- Argon2id sigue como objetivo. Hoy la llave se saca con PBKDF2.

## Dónde está el código

| Pieza | Ruta |
|---|---|
| Rutas de la API, depósitos y rotación | `crates/api/src/v1/user_backup/` |
| Formas, validación y cuotas | `crates/domain/src/user_backup.rs` |
| Índice en la base | `crates/domain/src/user_backup_repo.rs` |
| Tablas | `migrations/0047_user_backup_index.surql`, `migrations/0048_user_backup_uso_diario.surql` |
| Configuración | `crates/core/src/config.rs`, `config/default.toml` |
| Pruebas del servidor | `crates/api/tests/user_backup_zero_knowledge.rs`, `crates/api/tests/user_backup_cuotas.rs` |
| Clave, sobre, copia y rescate en el teléfono | `client-android/core/src/commonMain/kotlin/cl/rutbusiness/core/backup/` |
| Cola de ventas | `client-android/core/src/commonMain/kotlin/cl/rutbusiness/core/offline/ColaDeVentas.kt` |
| Pantalla de la tarjeta | `client-android/app/src/main/kotlin/cl/rutbusiness/app/ui/entrada/TarjetaRescate.kt` |
| Pantalla de rescate | `client-android/app/src/main/kotlin/cl/rutbusiness/app/ui/entrada/RescateScreen.kt` |
| QR e impresión | `client-android/app/src/main/kotlin/cl/rutbusiness/app/entrada/QrRescate.kt`, `client-android/app/src/main/kotlin/cl/rutbusiness/app/entrada/PaginaRescatePrint.kt` |
| Preparar y abrir | `client-android/app/src/main/kotlin/cl/rutbusiness/app/ui/offline/PantallaDeCola.kt`, `client-android/app/src/main/kotlin/cl/rutbusiness/app/ui/nav/ContenedorDeDestinos.kt` |

La copia de administración (`POST /api/v1/admin/backup`) es **otra cosa**: guarda los
datos completos del servidor y la maneja quien lo administra.

## No hacer

- Guardar la tarjeta en el servidor, en registros o en notas del equipo.
- Ofrecer «recuperar la clave».
- Subir la copia sin cifrar para cifrarla en el servidor.
- Decir que la copia quedó guardada cuando el servidor contestó `accepted: false`.
