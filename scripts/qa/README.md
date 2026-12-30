# Pruebas en vivo contra la API

Guiones que levantan un `pharma-api` real sobre una base temporal y comprueban por
HTTP estados, montos y stock. Cubren lo que las pruebas unitarias del cliente no
ven: errores del esquema, 500, códigos de estado y diferencias de forma entre
cliente y servidor.

| Guion | Qué recorre |
|---|---|
| `pos-runtime-qa.sh [pharmacy\|minimarket]` | caja, venta, comprobante, boleta, devolución, arqueo y cierre |
| `pos-payments-fidelidad-qa.sh [pharmacy\|minimarket]` | pago mixto, descuentos, puntos y reventa de lo devuelto |
| `pagos-transferencia-live-qa.sh` | transferencia fuera del efectivo del arqueo |
| `fefo-sucursales-live-qa.sh` | FEFO, stock y vencimientos por sucursal |
| `stock-compras-live-qa.sh` | orden de compra, recepción, costo promedio y gastos |
| `tauri-contract-probe.sh` | campos que la app de escritorio espera de la API |

## Correr

Requieren `curl`, `jq` y los binarios de depuración. Los guiones buscan
`pharma.exe` y `pharma-api.exe`, así que están pensados para Git Bash en Windows.

```bash
cargo build -p api -p cli --bins
bash scripts/qa/pos-runtime-qa.sh minimarket
```

Imprimen `PASS:` o `FAIL:` por paso y salen con código distinto de cero si algo
falla. `PORT` cambia el puerto.

La prueba manual de la ventana de escritorio está en
[`tauri-smoke.md`](./tauri-smoke.md).
