# Bienvenida a RutBusiness

**RutBusiness** es la aplicación que vas a usar todos los días para **atender al
público, registrar las ventas, revisar el stock y mirar cómo va el negocio**.

Sirve para **cualquier rubro**: farmacia, minimarket o almacén, restaurant, café,
tienda, servicios. Al crear tu cuenta eliges tu rubro y la aplicación muestra
sólo las secciones que te sirven (por ejemplo, las **Recetas** sólo aparecen en
farmacia).

Se instala una sola vez en el computador del local. Una vez instalada, aparece
un icono en el escritorio que dice **RutBusiness**. Haces doble click sobre ese
icono y se abre la aplicación.

## Qué hace este sistema

- **Vender** — registrar ventas, cobrar en efectivo o con tarjeta.
- **Inventario** — saber cuántas unidades de cada producto tienes, en qué lote y
  cuándo se vencen.
- **Caja** — abrir caja en la mañana, hacer arqueo al cierre del día.
- **Clientes** — guardar tus clientes y sus puntos de fidelidad.
- **Compras** — pedir mercadería a proveedores, recibirla (sube el stock) y
  llevar lo que les debes.
- **Documentos firmados** — boletas, facturas, notas y guías que firmas y quedan
  guardadas aquí. **No llegan al SII.**
- **Devoluciones** — reembolsar una venta cuando el cliente devuelve algo.
- **Recetas** — registrar recetas magistrales y el libro de productos
  controlados (Ley 20.000). **(solo rubro farmacia)**
- **Reportes** — cuánto vendiste hoy, tus productos estrella y tus márgenes.
- **Respaldo** — cada noche el servidor guarda una copia de la información.
- **Sucursales** — ver y administrar los locales del negocio.

No hace falta que aprendas todo de una vez: cada parte tiene su capítulo en este
manual (mira el [índice](./README.md)). Empieza por **vender** y **mirar el
inventario**; el resto lo vas usando a medida que lo necesitas.

En la instalación normal, todo eso pasa **adentro del computador del local**.
Si se corta internet puedes seguir trabajando.

## Cómo se ve la aplicación

La **primera vez** que abres RutBusiness en un servidor recién instalado vas a
ver una pantalla para **crear tu cuenta** (ver
[Tu primer inicio de sesión](./01-primer-inicio.md)). Después de eso, cada vez
que abres la aplicación vas a ver, en orden, **dos pantallas**.

### Pantalla 1 — el inicio de sesión

A la **izquierda** hay un panel con el logo, el nombre **RutBusiness** (*Punto de
venta y gestión*) y la frase **Ventas, stock y caja**. Debajo dice *Tu catálogo,
tus ventas y tu caja — siempre en tu local. Tu RUT es la llave.*

A la **derecha** está el formulario **Iniciar sesión**, con tres campos:

- **Sucursal** — el nombre corto de tu local (por ejemplo `principal`).
- **Correo** — tu dirección de correo registrada en el sistema (por ejemplo
  `usuario@minegocio.cl`).
- **Contraseña** — tu clave personal (con un ícono de ojo para mostrarla).

Y abajo de todo, un botón grande que dice **ENTRAR**.

Si necesitas cambiar la dirección del servidor (algo que normalmente no toca al
operador), hay un enlace gris que dice **Conexión avanzada**. Lo dejas como
está si tu técnico no te dijo lo contrario.

### Pantalla 2 — el panel principal (AppShell)

Cuando entras correctamente, la pantalla de login se desvanece y aparece el
**panel principal** del sistema. Tiene tres zonas:

**Columna izquierda — el menú**

Es una barra angosta a la izquierda. Arriba aparece el wordmark **RutBusiness**
chiquito, y debajo la lista de **módulos**. Los que más vas a usar en el
mostrador:

- **Panel** — un resumen del día.
- **POS** (Punto de venta) — para cobrar.
- **Devoluciones** — para reembolsar una venta.
- **Inventario** (Stock y lotes) — para ver qué tienes.
- **Caja** — apertura y arqueo del turno.

Y los que usa más quien administra el negocio: **Clientes**, **Compras**,
**Boletas**, **Facturas**, **Gastos**, **Reportes**, **Auditoría**,
**Sucursales**, **Importar** y **Configuración**. En **Feria** no aparecen **Boletas** ni
**Facturas**. En el rubro **Farmacia** además aparece **Recetas**. No te asustes
por la cantidad: cada uno tiene su capítulo y los vas conociendo de a poco.

Al final del menú hay un botón gris que dice **Cerrar sesión**. Lo usas cuando
terminas tu turno.

**Arriba — la barra superior**

A la izquierda dice el nombre de tu **Negocio**. A la derecha:
- **Estás en**: la sucursal en la que trabajas. Aparece solo si el negocio tiene
  más de un local.
- El correo con el que entraste.
- El **plan** de tu negocio (Free, Pro, Business o Enterprise).
- El **estado del servidor**: **Operativo**, **Degradado** o **Sin conexión**. Si
  no dice **Operativo**, mira [Problemas comunes](./06-problemas-comunes.md).

**Centro — el contenido**

Es la zona más grande, donde aparece lo que estás haciendo. Cuando recién
entras, te muestra el **Panel** (un resumen del día). Si tocas el botón **POS**
del menú, la zona del centro cambia y te muestra el punto de venta. Y así con
cada módulo.

## Si te equivocas

Desde el menú de la izquierda siempre puedes volver a otra sección. Una venta ya
cobrada se corrige con **Devoluciones**.

> Siguiente paso: [Tu primer inicio de sesión](./01-primer-inicio.md).
