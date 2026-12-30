# Revisar el inventario

El **Inventario** es donde miras cuántas unidades de cada producto tienes en el
local, cuánto valen y qué productos están por agotarse o ya se agotaron.

Para entrar, haz click en el botón **Inventario** del menú de la izquierda.

## Las cuatro tarjetas de arriba (KPI)

Arriba de todo vas a ver **cuatro tarjetas** con números grandes. Cada una te
da un dato clave:

### Tarjeta 1 — Productos

Te dice **cuántos productos distintos** tiene el sistema cargados, y debajo
cuántos están **activos** (es decir, se pueden vender). Por ejemplo:

```
Productos
1.842
1.780 activos
```

Si la diferencia entre el total y los activos es grande, es porque hay
productos dados de baja (descontinuados, retirados de mercado, etc.).

### Tarjeta 2 — Stock bajo

Te dice **cuántos productos están con poco stock** (bajo el mínimo). Si el número es mayor
que cero, la tarjeta se pone con borde **amarillo** para llamar tu atención.

Estos son los productos que tienes que pedir pronto al proveedor.

### Tarjeta 3 — Sin stock

Te dice **cuántos productos están agotados**. Si el número es mayor que cero,
la tarjeta se pone con borde **rojo**.

Estos productos **no se pueden vender** hasta que llegue mercadería nueva.

### Tarjeta 4 — Valorización

Te dice **cuánta plata vale tu inventario** sumando todos los productos al
precio de venta. Por ejemplo `$24.350.000` significa que si vendieras todo tu
stock al precio actual, recaudarías esa cifra.

Útil para el dueño cuando quiere saber el "tamaño" del local.

## La barra de búsqueda

Arriba a la derecha hay una barra que dice **Buscar producto...**.

Es igual a la del POS: escribes y la lista de abajo se filtra sola. Puedes
buscar por:

- Nombre del producto
- Laboratorio
- Principio activo

Si no escribes nada, te muestra los primeros **60 productos** del catálogo.

## La tabla de productos

Debajo de las tarjetas y la búsqueda hay una **tabla** con cuatro columnas:

| Producto | Precio | Stock | Estado |
|---|---|---|---|
| Paracetamol 500mg x20 (Bagó) | $1.290 | 47 | **OK** |
| Ibuprofeno 400mg x10 (Andrómaco) | $1.850 | 3 | **Bajo** |
| Aspirina 100mg x30 (Bayer) | $2.100 | 0 | **Agotado** |

### La columna "Estado" — qué significa cada badge

El badge es la palabrita de colores al final de cada fila. Hay tres posibles:

- **OK** (verde) — el producto tiene stock suficiente, lo puedes vender sin
  preocuparte.
- **Bajo** (amarillo) — el producto tiene 5 unidades o menos, o está debajo
  del mínimo configurado. Conviene anotarlo en la próxima orden de compra.
- **Agotado** (rojo) — el producto tiene 0 unidades. El sistema **no te va a
  dejar agregarlo al carrito** en el POS. Necesitas recibir mercadería antes
  de poder venderlo.

### El subtítulo debajo del nombre

Debajo del nombre del producto, en gris chiquito, aparece la **categoría** o la
**presentación** del producto. En el rubro **Farmacia** ahí se muestra el
**laboratorio** o el **principio activo** — te sirve para distinguir, por
ejemplo, dos paracetamoles de marcas distintas. En otros rubros esos campos no
se usan y simplemente no aparecen.

## Qué puede hacer el administrador desde aquí

- **+ Nuevo producto** crea un producto.
- Al abrir un producto puedes **Ajustar stock** (cantidad y motivo), agregar un
  lote y, según el rubro, manejar variantes.

Estas operaciones requieren rol de administrador. Si tu usuario no lo tiene, el
sistema muestra un aviso de permiso. La mercadería que llega de un proveedor se
recibe mejor desde [Compras](./10-compras.md), que además actualiza el costo.

## Qué hacer si el stock del sistema no coincide con la realidad

Si cuentas físicamente un producto en la góndola y te da distinto al sistema:

1. **No** ajustes el stock por las tuyas. Eso deja un hueco en la auditoría.
2. Avisa al admin con: nombre del producto, conteo físico, conteo del sistema,
   hora del conteo.
3. El admin investiga si hubo una venta mal cargada, una merma, un robo o un
   error de recepción.

Todo movimiento de stock queda en un **log de auditoría** que se puede
consultar. Si alguien quiere saber "por qué se descontó esto", la respuesta
está siempre disponible.

## ¿Qué productos están por vencer?

En los rubros que usan lotes, la pestaña **Próximos a vencer** de Inventario
muestra los lotes que vencen en 30, 60 o 90 días, y marca los ya vencidos.

> Siguiente paso: [Mirar los reportes](./04-reportes.md).
