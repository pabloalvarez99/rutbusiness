# Repetir un envío sin anotar dos veces

La señal se corta justo después de cobrar. El teléfono no sabe si la venta quedó, y la manda otra vez. Este documento dice qué hacen el servidor y el cliente para que quede una sola.

La tabla del cliente está también en datos, en [`repeticion-casos.json`](./repeticion-casos.json). Hoy lo lee la prueba del servidor; las de Android, web y escritorio tienen que leer el mismo.

**Esto es el acuerdo, no lo que hay hoy.** Al 23-12-2026 ningún servidor lo cumple completo: `GET /` todavía no trae `idempotent_operations`, y solo la venta lee la clave, por 24 horas. Con ese servidor, reenviar una venta puede anotarla dos veces si los dos envíos llegan juntos, si el primero se cortó a la mitad o si pasaron más de 24 horas. Lo que falta está en `crates/api/tests/integration_repeticion.rs`, marcado con `#[ignore]` y su motivo.

## Qué cubre

| Operación | Ruta | Clave |
|---|---|---|
| `pos_sale` | `POST /api/v1/pos/sale` | cabecera `Idempotency-Key` |
| `pos_refund` | `POST /api/v1/pos/returns` | cabecera `Idempotency-Key` |
| `customer_abono` | `POST /api/v1/customers/{id}/abono` | cabecera `Idempotency-Key` |
| `expense` | `POST /api/v1/expenses` | cabecera `Idempotency-Key` |
| `cash_movement` | `POST /api/v1/cash-sessions/{id}/movements` | cabecera `Idempotency-Key` |
| lo que confirma el agente | `POST /api/v1/assist/act` | el `confirm_token` de la propuesta |

Después vienen el ajuste y el traslado de stock y el pago de una orden de compra. Abrir, cerrar, recibir y cancelar quedan fuera. El pedido web (`/api/v1/public/{slug}/orders/web`) conserva su propia clave, que vence a las 24 horas.

**Cómo saber si un servidor ya cumple.** `GET /` trae `idempotent_operations`, la lista de operaciones que siguen este documento. El agente se anuncia por el nombre de la propuesta (`vender`, `fiar_venta`, `registrar_abono`…). Una operación entra a la lista en el mismo cambio que la hace cumplir. Un servidor sin la lista no cumple ninguna: ahí solo la venta lee la clave, la recuerda 24 horas y contesta `CONFLICT` si el contenido cambió.

## Reglas

1. **Una clave por intención.** La crea el cliente: al tocar Cobrar, al abrir el formulario o con el carrito. Si hay cola, la guarda en disco antes del primer envío.
2. **Formato.** UUID v4 o 32 hexadecimales al azar. La venta acepta también las claves antiguas. Las demás aceptan de 16 a 64 letras, números o guiones; otra cosa es 400.
3. **Alcance.** Negocio + operación + clave. La clave de una venta no calza con un abono.
4. **Duración.** No vence: dura lo mismo que el registro que creó.
5. **Todo o nada.** La clave, el registro y sus efectos (stock, caja, deuda, puntos) se graban juntos o no se graba nada.
6. **Repetir igual.** La primera vez, 201. Las siguientes, 200 con el mismo id y los mismos montos, aunque después se haya acabado el stock, cerrado la caja o devuelto la venta. En la venta repetida, `stock_movements` y `prescriptions` van vacías. `/assist/act` contesta siempre 200.
7. **Dos envíos a la vez.** Uno graba y recibe 201; el otro espera y recibe 200 con el mismo id.
8. **Misma clave, otro contenido.** 409 `IDEMPOTENCY_KEY_REUSED`, con el `id` y el `total` de lo grabado en `details`, los dos como texto. No escribe nada.
9. **Sin clave.** Funciona como siempre: cada envío es un registro nuevo.
10. **Lo grabado no se edita.** Se corrige con otro registro. Por eso la repetición se compara contra lo guardado.

**Qué es «otro contenido».** En la venta: productos, cantidades, precios, medio, montos y persona. En la devolución: orden, productos, cantidades, precios y medio. En el abono: persona, monto y medio. En el gasto: categoría, descripción, monto, medio, proveedor y la fecha, si viene. En la caja: caja, tipo, monto y motivo. No cuentan la hora del cobro, un campo nuevo que falta, ni `2` frente a `2.0`.

**El agente.** Cada propuesta trae un `confirm_token` al azar que sirve para una sola acción, así que es la clave; si llega `Idempotency-Key`, se ignora. Repetir una confirmación que ya se anotó devuelve 200 con el mismo id, aunque el token esté usado o vencido.

## Qué hace el cliente

Se decide por `error.code`, nunca por el estado HTTP. Un error sin código, o con uno desconocido, cuenta como «sin respuesta». Se revisa en este orden:

| Respuesta | Qué pasó | Qué hace el cliente |
|---|---|---|
| 200 o 201 con el id de lo creado | Quedó anotado | Suelta la clave |
| 200 o 201 sin ese id (la portada de un wifi) | No se sabe | Repite igual |
| `IDEMPOTENCY_KEY_REUSED`, o `CONFLICT` cuyo mensaje contiene `IDEMPOTENCY_KEY_REUSE_CONFLICT` | La clave ya anotó otra cosa | Muestra lo grabado; no reintenta solo |
| `WHICH_CUSTOMER` | No se grabó nada | La persona elige; se manda con la misma clave |
| `CONFLICT` con otro mensaje | No se grabó nada | Muestra el motivo |
| `INVALID_INPUT`, `NOT_FOUND`, `INSUFFICIENT_STOCK` | No se grabó nada | Muestra el motivo; se puede mandar igual, con la misma clave |
| `FORBIDDEN` | Este envío no grabó nada; uno anterior sin respuesta sigue en duda | Muestra el motivo y conserva la clave |
| `MISSING_TOKEN`, `INVALID_TOKEN` | No se procesó | Entra de nuevo y repite igual |
| `PROPOSAL_GONE` (solo el agente) | No se sabe | No reenvía: recarga la cuenta |
| Sin respuesta, 408, 425, 429, cualquier 5xx | No se sabe | Repite igual |

«Repite igual» es la misma clave y el mismo cuerpo. Vale solo si la operación estaba en `idempotent_operations` antes del primer envío y sigue estando. Si no, el cliente no reenvía: recarga la cuenta y mira si quedó. La venta es la excepción: se reenvía siempre. Si el servidor no anuncia `pos_sale`, un 400, 413, 415 o 422 sin código es un rechazo y se muestra.

Con cola, el cliente no cambia el pedido de una clave, salvo la persona al contestar `WHICH_CUSTOMER`. Si cambió otra cosa, es otra venta y lleva otra clave.

`WHICH_CUSTOMER` trae en `details.customers` hasta 5 personas: `id`, `name`, `hint` (últimos 4 números del teléfono), `match` (`same` o `similar`), `balance` y `last_fiado` (`amount` y `at`, en UTC). No se escribe en registros ni se guarda en la cola.

## Qué garantiza el servidor

- Con clave, busca lo ya grabado antes de revisar stock, caja o deuda.
- Buscar y grabar van dentro de un candado por negocio. La base sola no alcanza: medido el 23-12-2026 con la máquina cargada, aceptó dos altas a la vez con la misma clave única en 2 de 200 rondas (`crates/db/tests/transacciones.rs`).
- El formato de un pedido solo se amplía. En la respuesta de la venta, `order.id`, `order.status`, `order.payment_method` y `order.total` no cambian de nombre ni de tipo.
- Un pedido que siempre va a fallar contesta con un código de rechazo, nunca con 5xx. Uno que no se puede leer contesta `INVALID_INPUT`.
- `INSUFFICIENT_STOCK` y `NOT_FOUND` de una línea de venta dicen qué producto fue en `details.products` (`id` y, si es del negocio, `name`).

## Ejemplo: se corta la respuesta de una venta

```http
POST /api/v1/pos/sale
Idempotency-Key: 5b1f0c5e-2f0a-4c55-9a57-0d2c1f6a7e31

{"items":[{"product":"product:tomate","product_name":"Tomate","quantity":3,"unit_price":"990"}],"payment_method":"pos_cash"}
```

El servidor graba la venta, descuenta 3 y contesta 201, pero la señal se corta y la respuesta no llega. El teléfono manda lo mismo, con la misma clave:

```http
HTTP/1.1 200 OK

{"order":{"id":"order:a1","status":"paid","payment_method":"pos_cash","total":"2970"},"items":[…],"stock_movements":[],"prescriptions":[]}
```

Queda una venta y el stock bajó 3. Si el primer envío no hubiera llegado, el segundo habría contestado 201: el teléfono hace lo mismo en los dos casos. Si alguien usa esa clave con 4 tomates:

```http
HTTP/1.1 409 Conflict

{"error":{"code":"IDEMPOTENCY_KEY_REUSED","message":"…","details":{"id":"order:a1","total":"2970"}}}
```
