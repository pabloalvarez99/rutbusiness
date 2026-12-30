---
title: Manual del operador — RutBusiness
audience: cajeros, encargados de stock, dueños y administradores de cualquier rubro
status: vigente
idioma: español (Chile)
last_review: 2026-06-16
---

# Manual del operador — RutBusiness

Bienvenida y bienvenido. **RutBusiness** es el sistema operativo de tu negocio:
ventas, inventario y caja, todo local y sin internet. Sirve para
cualquier rubro — farmacia, minimarket, restaurant, tienda, servicios. Este
manual está pensado para que cualquier persona que trabaja en el negocio pueda
**usar el sistema desde el día uno**, sin saber de computadores ni de
programación. Está escrito en español, con palabras simples, mostrando
exactamente lo que vas a ver en la pantalla.

> **Multi-rubro**: algunas secciones marcadas **(solo rubro farmacia)** —
> Recetas y el Libro de controlados (Ley 20.000) — sólo aparecen si elegiste el
> rubro *Farmacia* al crear tu cuenta. Si tu negocio es otro rubro, saltátelas:
> todo lo demás (POS, inventario, caja, reportes) funciona igual.

Si encontrás un botón o una palabra que no entendés, buscá esa palabra en el
índice de abajo. Cada sección es corta y va al grano.

## Para quién es este manual

- **Cajeras y cajeros** — la persona que está en el mostrador atendiendo público
  y registrando ventas.
- **Encargados de stock** — quien revisa el inventario, los vencimientos y las
  compras. En una farmacia este rol suele ser el **químico farmacéutico** (que
  además revisa recetas y controlados).
- **Dueño o administradora** — quien mira los reportes del día, hace el cierre
  de caja y verifica que el sistema esté funcionando.

**No** es un manual para programadores ni para el técnico que instala el
servidor. Para eso existe el manual técnico (`docs/ops/`).

## Índice

1. [Bienvenida y vista general](./00-bienvenida.md)
   — qué es la aplicación, cómo se ve, qué módulos tiene.
2. [Tu primer inicio de sesión](./01-primer-inicio.md)
   — cómo crear tu cuenta y elegir tu rubro la primera vez, y cómo entrar
   después.
3. [Vender en el POS](./02-pos-cobrar.md)
   — cómo buscar un producto, armar el carrito y cobrar.
4. [Revisar el inventario](./03-inventario.md)
   — cómo ver el stock, las valorizaciones y los productos por estado.
5. [Mirar los reportes](./04-reportes.md)
   — ventas del día, productos más vendidos, márgenes.
6. [Cierre de caja al final del día](./05-fin-de-dia.md)
   — cómo cerrar la jornada y qué hacer con la plata.
7. [Problemas comunes y cómo resolverlos](./06-problemas-comunes.md)
   — qué hacer si algo no funciona como esperás.
8. [Respaldo de la información](./07-respaldo.md)
   — para el administrador: cómo verificar que el respaldo nocturno corrió.
9. [Boletas: qué puedes hacer hoy](./08-boletas-sii.md)
   — qué hacer con lo que firmas aquí, que no llega al SII, y cómo dar boletas
   mientras tanto con e-Boleta, la app gratis del SII.
10. [Facturas, notas y guías: qué puedes hacer hoy](./09-facturas-notas-guias.md)
   — qué hacer con lo que firmas aquí, que no llega al SII, y cómo hacer facturas
   mientras tanto en el sistema gratis del SII.
11. [Compras a proveedores](./10-compras.md)
   — proveedores, órdenes de compra, recepción de mercadería (sube el stock) y
   cuenta por pagar.
12. [Recetas y libro de controlados](./11-recetas-controlados.md) **(solo rubro farmacia)**
   — registro de recetas y libro de controlados (Ley 20.000) con export CSV.
13. [Devoluciones y reembolsos](./12-devoluciones.md)
   — devolver una venta ya hecha; por qué el stock no vuelve solo y qué hacer si
   la venta tenía boleta o factura.
14. [Cargar tu catálogo desde un Excel/CSV](./13-importar-datos.md)
   — para el administrador: subir tus productos en masa desde una planilla, con
   vista previa antes de guardar, y cargar datos de ejemplo para probar.
15. [Checklist del primer día (piloto)](./14-piloto-primer-dia.md)
   — para el dueño que arranca solo: del MSI a tu primera venta sin técnico y
   sin línea de comandos, con una casilla de verificación en cada paso.

## Cómo imprimir todo el manual

Si necesitás una copia en papel para tenerla en el mostrador, abrí cada archivo
de la lista de arriba en tu navegador o editor de Markdown, y usá la opción
**Imprimir** del menú **Archivo**. Recomendado: imprimir las páginas 3, 4 y 7
plastificadas, son las que más se consultan en el día a día.

Si tu computador tiene **Pandoc** o **glow** instalados, tu técnico puede armar
un PDF único de todo el manual con un solo comando (no es tarea del operador,
se la pedís a él/ella).

## Una nota antes de empezar

El sistema **funciona sin internet**. Eso quiere decir que aunque se corte la
luz del módem o el WiFi se caiga, vos podés seguir cobrando, registrando ventas
y consultando el stock con normalidad. Toda la información vive en el computador
del local, no en una nube lejana. Si el computador se apaga, la información
sigue ahí cuando se prende otra vez.

Cualquier duda que no resuelva este manual, escribíle a soporte.
