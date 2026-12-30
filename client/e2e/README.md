# Pruebas e2e: `npm run e2e`

Compila `pharma-api` y `pharma`, levanta el servidor sobre una base temporal y
recorre un día de trabajo por HTTP, en farmacia y en minimarket. No abre ventanas
ni usa la nube.

Llama a las mismas rutas `/api/v1/*` que las vistas y comprueba los efectos (stock
movido, venta creada, caja cerrada). No maneja la interfaz.

El workflow `.github/workflows/e2e.yml` corre `npm run e2e` en cada push a
`main` y en los pull requests.

## Correr

```bash
cd client
npm run e2e     # solo e2e
npm run gate    # compilación, pruebas y e2e
```

La primera vez compila en release; después reutiliza los binarios. Sale con código
distinto de cero si algo falla.

| Variable | Por defecto | Uso |
|---|---|---|
| `E2E_REBUILD` | sin definir | `1` fuerza `cargo build --release` |
| `E2E_PORT` | `18080` | puerto de `pharma-api` en 127.0.0.1 |
| `RUST_LOG` | `warn` | nivel de log del servidor |

## Qué hace

1. Compila `pharma-api` y `pharma`.
2. Crea una base SurrealKV temporal.
3. Con el servidor detenido (la base admite un solo proceso), migra y crea los
   negocios y usuarios.
4. Levanta `pharma-api` y espera `/health/ready`.
5. Por cada rubro (`pharmacy`, `minimarket`) carga datos de demostración y corre:
   venta de punta a punta (caja, venta, comprobante, boleta, devolución, cierre,
      reporte), compra (borrador, enviada, recibida), reportes y, en minimarket, que nada exija receta.
6. En otro negocio, prueba la elección de rubro: cada rubro del catálogo se guarda
   en `business.vertical` y un rubro de servicios completa el día sin inventario.
7. Apaga el servidor y borra la base temporal.

## Qué comprueba

- El ingreso entrega un JWT y el catálogo trae productos.
- En minimarket ningún producto trae `active_ingredient` y no se pide receta.
- La venta descuenta stock; la devolución con `restock=true` lo repone.
- Sin CAF ni certificado, la boleta responde un 4xx con código, no un 5xx.
- El arqueo y el cierre funcionan, y la venta aparece en `sales-daily`.

## Archivos

| Archivo | Qué hace |
|---|---|
| `run.mjs` | orquestador (`npm run e2e`) |
| `flows.mjs` | flujos por rubro |
| `lib/harness.mjs` | compilación, CLI, servidor, cliente HTTP y aserciones |
