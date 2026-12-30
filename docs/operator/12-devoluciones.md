---
title: 12 · Devoluciones y reembolsos
audience: cajeros, dueños y administradores
---

# Devoluciones y reembolsos

Cuando un cliente devuelve un producto, registrás una **devolución** sobre la
venta original. Esto deja constancia del dinero reembolsado y de qué se devolvió.

> **Lo más importante de este capítulo**: la devolución registra el **dinero** y
> el **motivo**, pero **no reingresa el stock automáticamente**. Si el producto
> devuelto está en buen estado y lo vas a volver a vender, tenés que
> **reingresar el stock a mano** por Inventario (ver más abajo). Es a propósito:
> muchas devoluciones son de productos que **no** vuelven a la góndola (vencidos,
> dañados, abiertos), y el sistema no asume por vos cuáles sí.

## Registrar una devolución

1. Entrá a **Devoluciones** en el menú de la izquierda.
2. **Nueva devolución**.
3. Escribe `order:` y, pegado, el número que sale en el comprobante de la venta.
   Después toca **Cargar boleta**.
4. Aparecen los productos de esa venta. Elegí **cuánto** devolver de cada uno
   (parcial o todo).
5. Completá:
   - **Tipo**: parcial (algunos productos) o total (toda la venta).
   - **Método de reembolso**: efectivo, tarjeta o transferencia (cómo le
     devolvés la plata al cliente).
   - **Motivo** (obligatorio): por qué se devuelve.
   - **Notas** (opcional).
6. **Confirmar devolución**.

La venta queda marcada como devuelta (total o parcialmente) y la devolución
aparece en el listado **Devoluciones recientes** con su fecha, monto y método.

## Reingresar el stock (cuando corresponde)

Si el producto devuelto **vuelve a la venta**, reingresá su stock:

1. Entrá a **Inventario**.
2. Buscá el producto.
3. Usá **Ajustar stock** y sumá la cantidad que volvió, anotando el motivo
   (por ejemplo "devolución orden …").

Si el producto **no** vuelve a la venta (vencido, dañado, abierto), **no**
reingreses stock: la plata se devolvió, pero esa unidad ya no existe como
vendible.

## Si la venta tenía boleta o factura del SII

- **La devolución** anota aquí la plata que le devolviste al cliente. No corrige
  la boleta ni la factura del SII.
- **La boleta**: si la hiciste en e-Boleta y te devolvieron todo, anúlala también
  en el SII. En [Boletas: qué puedes hacer hoy](./08-boletas-sii.md) está la guía.
  Si te devolvieron solo una parte, la guía dice que hay que anularla y hacer otra
  por el monto correcto.
- **La factura**: si la hiciste en el SII, pregúntale a tu contador cómo
  corregirla. No uses la nota de crédito de **Facturas**: no llega al SII.

## Efectivo y caja

Si reembolsás en **efectivo**, estás sacando plata del cajón. Tenelo presente al
hacer el **cierre de caja**: el arqueo va a esperar menos efectivo. Anotá el
motivo en la nota de cierre si hace falta (ver
[Cierre de caja](./05-fin-de-dia.md)).

## Problemas comunes

| Qué ves | Qué significa | Qué hacer |
|---|---|---|
| "Cargar boleta" no trae nada | El número no existe, está mal escrito o le falta `order:` delante | Escribe `order:` y, pegado, el número del comprobante |
| No me deja confirmar | Falta elegir cantidades o el motivo | Cargá la boleta, elegí qué devolver y completá el motivo |
| Devolví pero el stock no subió | Es el comportamiento esperado | Reingresá el stock a mano por Inventario si el producto vuelve a la venta |
| El cliente tiene boleta o factura del SII | La devolución no corrige ninguna de las dos | Sigue los pasos de «Si la venta tenía boleta o factura del SII» |
