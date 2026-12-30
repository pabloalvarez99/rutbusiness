# API HTTP

El binario `pharma-api` genera la especificación OpenAPI 3.1 desde las anotaciones
`#[utoipa::path]` de los handlers y la sirve en:

- `http://<host>:8080/docs`: Swagger UI.
- `http://<host>:8080/docs/openapi.json`: especificación en JSON.

El proxy de [`deploy/nube`](../../deploy/nube/README.md) no publica esas dos rutas.

## Convenciones

- **Autenticación**: JWT en `Authorization: Bearer`, con `tenant_id`, `sub` y
  `roles`. El negocio se toma del token, nunca del cuerpo.
- **Roles**: `cashier` < `pharmacist` < `admin` < `owner`. Cada uno incluye a los
  anteriores (`crates/api/src/middleware/role.rs`).
- **Errores**: `{ "error": { "code", "message", "details"? } }`. `code` en
  `SCREAMING_SNAKE_CASE`, `message` en español.
- **Repetición segura**: `POST /api/v1/pos/sale` acepta `Idempotency-Key`. Ver
  [`repeticion.md`](./repeticion.md).
- **Licencia**: el envío de DTE al SII responde 402 sin el plan que lo incluye.
  El envío autenticado al SII todavía no está implementado.

## Rutas

Todas cuelgan de `/api/v1`. El esquema de cada cuerpo está en Swagger UI para las
rutas anotadas y en `crates/api/src/v1/` para el resto.

| Área | Rutas |
|---|---|
| Alta y sesión | `setup`, `setup/status`, `alta`, `login`, `me` |
| Ventas | `pos/sale`, `pos/returns`, `orders`, `returns`, `interactions/check` |
| Catálogo | `products`, `categories`, `etiquetas/search`, `rubro-pack` |
| Inventario | `inventory`, `batches`, `faltas`, `stock-movements` |
| Sucursales y cajas | `sucursales`, `cajas`, `stock/sucursales`, `stock/transferencias` |
| Caja | `cash-sessions` |
| Clientes y fiado | `clientes`, `customers`, `loyalty` |
| Compras | `suppliers`, `supplier-prices`, `purchase-orders` |
| Gastos y reportes | `expenses`, `reports` |
| Recetas | `prescriptions`, `libro-recetas`, `turnos-farmaceutico` |
| Documentos tributarios | `dte` |
| Configuración | `config`, `settings` |
| Administración | `admin` (auditoría, respaldo, licencia, importación, llaves web, datos demo) |
| Tienda web pública | `public/{slug}` |
| Asistente y pedidos de agentes | `assist`, `agent-orders` |
| Respaldo cifrado del usuario | `user-backup` |

## Generar la especificación

Con el servidor en marcha:

```sh
curl http://localhost:8080/docs/openapi.json > openapi.json
```
