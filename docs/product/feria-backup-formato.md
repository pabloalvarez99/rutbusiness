# Formato de la copia del teléfono

Qué va dentro del sobre cifrado. Para qué sirve la copia y qué falta para
encenderla está en [la copia cifrada del teléfono](./feria-backup-zero-knowledge.md).

Este documento tiene dos partes que no se mezclan:

1. **Lo que la app escribe hoy**, leído del código de `main` el 2026-12-22.
2. **Decidido y sin construir**. Ningún código lo escribe ni lo lee todavía.

---

# 1. Lo que la app escribe hoy

## El sobre

```
RB1\n
<cabecera en JSON>\n
<datos cifrados y sello de AES-GCM>
```

La cabecera lleva `format_version` (1), `kdf`, `kdf_memory_kib`, `kdf_iterations`,
`kdf_parallelism`, `aead`, `salt_hex` y `nonce_hex`. Código: `CifrarSobre.kt` y
`SobreCifrado.kt`, en
`client-android/core/src/commonMain/kotlin/cl/rutbusiness/core/backup/`.

## Lo de adentro

Es un JSON en UTF-8. Código: `SnapshotBackup.kt`, en la misma carpeta.

| Campo | Qué trae |
|---|---|
| `snapshot_version` | 1. La app rechaza cualquier otro número |
| `created_at_unix` | Hora del teléfono, en segundos |
| `tenant_id` | Hoy viaja `local`: la app nunca pide al servidor el identificador del negocio |
| `rubro` | Rubro activo |
| `device_label` | `android` |
| `pending_sales` | La cola de ventas completa, también las rechazadas |
| `sections` | Textos: `rubro` y `pending_sales`, que es la **cantidad** de ventas, no las ventas |

No trae productos, fiados, abonos ni el total del día.

Cada venta de `pending_sales` es una `VentaEnCola`
(`client-android/core/src/commonMain/kotlin/cl/rutbusiness/core/offline/ColaDeVentas.kt`):

| Campo | Qué trae |
|---|---|
| `clave` | Clave para no anotar la venta dos veces |
| `solicitud` | Lo que se manda al servidor: `items`, `payment_method`, `cash_amount`, `customer` |
| `cobradaEn` | Hora del teléfono al cobrar, en **milisegundos** |
| `lineas` | Cuántos productos distintos lleva |
| `intentos`, `proximoIntentoEn` | Control de los reintentos |
| `rechazada`, `motivo` | Si el servidor dijo que no, y por qué |

Cada fila de `items` lleva `product`, `product_name`, `quantity` (**entero**) y
`unit_price` (texto).

## Cómo se comporta hoy

- Con la cola vacía no se arma sobre.
- Lee el JSON entero de una vez. Una sola fila con medio kilo en `quantity` impide
  abrir la copia completa.
- Ignora los campos que no conoce.
- Al recuperar no repite una clave que ya está en el teléfono. Borra los intentos,
  el rechazo y el motivo, y deja la venta lista para salir sola.
- Corta en 200 ventas, contando las que ya estaban en el teléfono.

## Pesos medidos

Los imprime la prueba
`client-android/core/src/commonTest/kotlin/cl/rutbusiness/core/backup/TamanoDelSobreTest.kt`,
con datos inventados: 65.795 B con 120 ventas y 108.073 B con 200, que es la cola
llena. El sobre agrega 230 B.

---

# 2. Decidido y sin construir

Nada de esta parte existe en el código.

## Reglas

1. **El sobre no cambia.** Sigue `RB1` con `format_version` 1. `snapshot_version`
   sigue en 1, porque la app de hoy rechaza cualquier otro número. Todo lo nuevo es
   opcional y se suma.
2. **Lo nuevo va como objetos propios**, no como texto dentro de `sections`.
3. **Cada parte se abre por separado**, y las ventas se leen fila por fila. Lo que
   una app no entiende queda fuera, se cuenta y se dice. Nunca se reenvía recortado.
4. **La plata va en texto decimal**, como la manda el servidor. El teléfono no suma
   ni recalcula saldos.
5. **Cada parte lleva la hora** en que el servidor la entregó, en segundos.
6. **En `pending_sales` van solo ventas con `solicitud` completa.**
7. **La copia se arma si hay ventas esperando, fiados o productos.** Una cola vacía
   no impide guardar. Antes de armarla, el teléfono pide lo último al servidor. Si
   no responde, usa lo que tenga. Si una parte no va, lo dice.

## Forma

| Campo | Qué trae |
|---|---|
| `snapshot_version` | 1 |
| `created_at_unix` | Hora del teléfono al armarla, en segundos |
| `tenant_id` | Identificador del negocio (`tenant:…`). Informativo: no se compara al abrir |
| `rubro`, `device_label`, `sections` | Igual que hoy |
| `pending_sales` | Lo de hoy más `negocio`, `persona`, `contador` y `arranque` (nulos por defecto) y `detenida` (falso por defecto) |
| `productos` | `v` (1), `leido_en_unix`, `completo`, `rows` |
| `fiados` | `v` (1), `leido_en_unix`, `completo`, `total_por_cobrar`, `debtor_count`, `rows` |
| `dia` | `v` (1), `leido_en_unix`, `orders`, `revenue`, `cash`, `card` |
| `abonos`, `frases` | Nombres reservados. Nadie los escribe todavía |

Filas (`?` marca lo opcional):

- `productos.rows`: `id`, `name`, `price`, `physical_stock`, `stock`, `barcode?`, `attrs?`
- `fiados.rows`: `customer`, `name`, `phone?`, `balance`, `last_movement`

Los nombres de adentro son los del servidor: `ProductDto`
(`crates/domain/src/catalog/model.rs`), `DebtorsReport`
(`crates/domain/src/credit/model.rs`) y `ventas_hoy` del resumen
(`crates/api/src/v1/dashboard.rs`). El servidor corta ese día en hora UTC, no en
hora de Chile.

`completo` es falso si el teléfono no tenía todo. Una parte que nunca se leyó no va:
**ausente no es lo mismo que vacía**.

`cobradaEn` sigue en milisegundos, como hoy. Las horas nuevas van en segundos.

**Qué ventas van:** solo las del negocio abierto. Las que no tienen marca de negocio
van y siguen sin marca.

## Ejemplo completo

Todo es inventado. La primera venta espera, la segunda fue rechazada y no tiene
marca, y los productos no estaban completos en el teléfono.

```json
{
  "snapshot_version": 1,
  "created_at_unix": 1800000600,
  "tenant_id": "tenant:ejemplo",
  "rubro": "feria",
  "device_label": "android",
  "sections": {
    "rubro": "feria",
    "pending_sales": "2"
  },
  "pending_sales": [
    {
      "clave": "clave-de-ejemplo-1",
      "solicitud": {
        "items": [
          {
            "product": "product:ejemplo1",
            "product_name": "Producto de ejemplo 1",
            "quantity": 3,
            "unit_price": "2000"
          }
        ],
        "payment_method": "pos_cash",
        "cash_amount": "10000",
        "customer": null
      },
      "cobradaEn": 1800000300000,
      "lineas": 1,
      "intentos": 0,
      "proximoIntentoEn": 0,
      "rechazada": false,
      "motivo": null,
      "negocio": "tenant:ejemplo",
      "persona": "user:ejemplo",
      "contador": null,
      "arranque": null,
      "detenida": false
    },
    {
      "clave": "clave-de-ejemplo-2",
      "solicitud": {
        "items": [
          {
            "product": "product:ejemplo2",
            "product_name": "Producto de ejemplo 2",
            "quantity": 1,
            "unit_price": "1500"
          }
        ],
        "payment_method": "pos_fiado",
        "cash_amount": null,
        "customer": "customer:ejemplo1"
      },
      "cobradaEn": 1800000100000,
      "lineas": 1,
      "intentos": 1,
      "proximoIntentoEn": 0,
      "rechazada": true,
      "motivo": "Motivo de ejemplo",
      "negocio": null,
      "persona": null,
      "contador": null,
      "arranque": null,
      "detenida": false
    }
  ],
  "productos": {
    "v": 1,
    "leido_en_unix": 1800000540,
    "completo": false,
    "rows": [
      {
        "id": "product:ejemplo1",
        "name": "Producto de ejemplo 1",
        "price": "2000",
        "physical_stock": true,
        "stock": 40,
        "attrs": { "unidad": "kilo" }
      },
      {
        "id": "product:ejemplo2",
        "name": "Producto de ejemplo 2",
        "price": "1500",
        "physical_stock": true,
        "stock": 12,
        "barcode": "codigo-de-ejemplo"
      }
    ]
  },
  "fiados": {
    "v": 1,
    "leido_en_unix": 1800000545,
    "completo": true,
    "total_por_cobrar": "17000",
    "debtor_count": 2,
    "rows": [
      {
        "customer": "customer:ejemplo1",
        "name": "Clienta de ejemplo 1",
        "balance": "12000",
        "last_movement": "2027-01-14T15:30:00Z"
      },
      {
        "customer": "customer:ejemplo2",
        "name": "Clienta de ejemplo 2",
        "balance": "5000",
        "last_movement": "2027-01-10T13:00:00Z"
      }
    ]
  },
  "dia": {
    "v": 1,
    "leido_en_unix": 1800000550,
    "orders": 9,
    "revenue": "48000",
    "cash": "36000",
    "card": "12000"
  }
}
```

## Al recuperar

**Ventas**

- **Ninguna sale sola.** Queda `detenida` hasta que la persona la revise y toque el
  botón de mandar. Una copia vieja puede traer como «esperando» una venta que
  después se devolvió.
- Se puede sacar una sola.
- Se muestra con su fecha y sus productos. El total lo pone el servidor.
- Conserva marca, clave, rechazo, motivo y persona. Borra `contador` y `arranque`,
  que son del otro teléfono.
- Si la clave ya está en el teléfono, gana la del teléfono.
- Vuelven todas, aunque pasen de 200. Ese tope frena solo ventas nuevas.

**Fiados, productos y día** son solo para mirar, con su fecha. Nunca se mandan al
servidor: volver a cargar una deuda la duplicaría.

**Cuidado con la app de hoy.** Abriría una copia nueva, porque ignora los campos que
no conoce. Eso incluye `detenida`: mandaría las ventas sin preguntar.

## Peso

Es un **cálculo con datos inventados, no una medición**.

| Contenido | Peso |
|---|---|
| 120 productos y 60 fiados | 26 KB |
| Lo anterior con 120 ventas | 98 KB |
| 200 productos, 200 ventas y 200 fiados | 176 KB |

El tope del paquete antes de cifrar es 1 MB. Si se pasa, salen primero los
productos. Las ventas y los fiados no se cortan.

## Antes de encender el depósito

Tienen que estar en `main` las cuatro:

- a) La clave de una venta no vence. Hoy el servidor la olvida a las 24 horas.
- b) La venta rechazada vuelve rechazada, con su motivo, y ninguna venta recuperada
  sale sola.
- c) La pantalla donde se revisan y se mandan las ventas recuperadas.
- d) El rescate entrega todas las copias de esa tarjeta (hasta 5), no solo la
  última, para que un teléfono de reemplazo no tape la del perdido.

## Falta decidir

Comprimir antes de cifrar. Pide `format_version` 2 y sale gratis solo antes de
repartir el primer APK.
