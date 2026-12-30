# Vender en el POS — paso a paso

El **POS** (Punto de Venta) es donde armas el carrito de la persona que está
frente al mostrador y le cobras. Es la pantalla que más vas a usar.

Para entrar al POS, haz click en el botón **POS** del menú de la izquierda.

La pantalla se divide en **dos columnas**:

- **Izquierda — buscador de productos.** Una barra arriba que dice **Buscar
  producto para agregar...** y debajo una lista con los productos que el
  sistema encuentra.
- **Derecha — el carrito y el cobro.** El título **Carrito**, debajo las líneas
  de productos que vas agregando, debajo el **Total** en grande, después los
  botones para elegir el medio de pago, y abajo de todo el botón **Cobrar**.

## Paso 1 — Busca el producto

Haz click en la barra de búsqueda de la izquierda y empieza a escribir. Puedes
buscar por:

- **Nombre del producto** — "paracetamol", "alka", "ibuprofeno".
- **Laboratorio** — "Bagó", "Roche".
- **Principio activo** — "amoxicilina".

A medida que escribes, la lista de abajo se va filtrando sola. No hace falta
apretar ningún botón de "buscar": el sistema busca a medida que escribes.

**Si la lista te muestra "Sin resultados"**:
- Revisa si escribiste bien el nombre.
- Prueba con un trozo del nombre (en vez de "Paracetamol 500mg" prueba sólo con
  "paracetamol").
- Si igual no aparece, mira la entrada **"El producto no aparece"** en
  [Problemas comunes](./06-problemas-comunes.md).

## Paso 2 — Agrega productos al carrito

Cada resultado es una **tarjeta** clickeable que muestra el nombre, el precio,
el stock disponible y un pequeño estado (**OK**, **Bajo**, **Agotado**).

Haz click sobre la tarjeta del producto que quieres vender. Vas a ver que
aparece en el carrito de la derecha con cantidad **1**.

**Si quieres vender más de una unidad**:

En la línea del carrito vas a ver dos botones chicos:
- El botón **−** (menos) baja la cantidad.
- El botón **+** (más) sube la cantidad.

Haz click en **+** las veces que necesites. La cantidad se va actualizando y
el subtotal de esa línea también.

**Si te equivocaste y agregaste un producto que no querías**:

Haz click en **−** hasta que la cantidad llegue a 0. La línea desaparece sola
del carrito.

**Si tocaste un producto que está agotado**:

El sistema no te deja agregarlo. La tarjeta no responde al click. El badge
**Agotado** aparece en rojo.

## Paso 3 — Mira el total

Debajo del carrito, en grande, está el **Total** con el monto en pesos
chilenos (formato `$1.234`). Se actualiza solito cada vez que agregas, sacas o
cambias la cantidad de algún producto.

Dile el monto a la persona que está pagando.

## Paso 4 — Elige el medio de pago

Debajo del Total están los botones de medio de pago:

- **Efectivo** — la persona paga con billetes y monedas.
- **Débito** — paga con tarjeta de débito.
- **Crédito** — paga con tarjeta de crédito.
- **Mixto** — una parte en efectivo y otra con tarjeta. Escribe cada monto.
- **Transferencia** — paga por transferencia bancaria.
- **Fiar** — queda como deuda en la cuenta del cliente. Primero elige el cliente.

Haz click en el que corresponda. El botón elegido queda marcado.

## Paso 5 — Toca COBRAR

Haz click en el botón grande que dice **Cobrar**.

**Lo que pasa cuando funciona**:
1. El botón empieza a pulsar (procesando).
2. Aparece arriba un mensaje verde tipo "Venta registrada · 3 ítem(es) ·
   $4.530".
3. El carrito se vacía solo.
4. La lista de productos de la izquierda se actualiza para mostrar el stock
   que ya bajó.
5. Listo, ya puedes atender al siguiente cliente.

**El comprobante**: después de cobrar, toca **Imprimir** y sale el comprobante de
la venta: dice **Comprobante de venta** y lleva su número. **No es una boleta
del SII.**

## Qué hacer si aparece "Stock insuficiente"

Este es el error más común. Significa que, mientras tú estabas armando el
carrito, alguien más vendió las últimas unidades de un producto desde otra
caja, **o** el stock que mostraba el sistema estaba desactualizado.

**Acción del cajero**:

1. Mira la línea del carrito que el sistema indica (queda marcada).
2. Reduce la cantidad de ese producto con el botón **−** hasta el máximo que
   diga el sistema, o quítalo del todo si ya no queda nada.
3. Vuelve a tocar **Cobrar**.
4. Si la persona se enoja porque "estaba ahí hace dos minutos", explícale que
   se vendió en otra caja del local en ese mismo momento.

**Acción del admin / encargado de stock** (después, no en el momento):
- Haz un conteo físico de ese producto.
- Si el stock del sistema y el físico no coinciden, hay un problema más grande
  que hay que investigar — avisa al dueño.

## Otros mensajes de error y qué significan

- **"El carrito está vacío"** — apretaste Cobrar sin agregar nada. Agrega al
  menos un producto.
- **"No se pudo conectar al servidor"** — el servidor del local podría estar
  caído. Mira [Problemas comunes](./06-problemas-comunes.md), sección
  "Servidor caído".
- **"Producto inactivo"** — el producto fue dado de baja por el admin. No se
  puede vender. Sácalo del carrito.

## Atajos de teclado

- **Enter** en el buscador agrega el primer resultado.
- **F2** deja la venta en espera para atender a otra persona. Para recuperarla,
  toca su etiqueta.

## Devolución de una venta — no se hace desde el POS

Si la persona vuelve al rato pidiendo cambiar un producto o devolverlo, **no
hagas otra venta en negativo**. Pídele ayuda al admin: las devoluciones se
manejan desde otro módulo y dejan rastro en el sistema. Mira la entrada
"El cliente quiere devolución" en [Problemas comunes](./06-problemas-comunes.md).

> Siguiente paso: [Revisar el inventario](./03-inventario.md).
