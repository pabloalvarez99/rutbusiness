# Cargar tu catálogo desde un Excel/CSV

Cuando recién empiezas con RutBusiness no quieres cargar tus productos uno por uno.
El módulo **Importar** te deja subir **todo tu catálogo de una vez** desde una
planilla de Excel guardada como **CSV**. También sirve para **migrar** desde otro
sistema: exportas tu catálogo viejo a CSV, lo ajustas y lo subes aquí.

> Esta sección es para el **administrador**. En el menú de la izquierda se llama
> **Importar**.

## Antes de tus datos reales: los datos demo

Si lo que quieres es **practicar** sin riesgo, no importes nada todavía. Ve a
**Configuración** y usa el bloque **Cargar datos demo**:

1. Elige tu **rubro** en la grilla (Farmacia, Minimarket, etc.). Los rubros que
   tienen pack de ejemplo muestran la etiqueta **datos demo**.
2. Toca **Cargar datos demo**. El sistema llena la aplicación con productos,
   proveedores, ventas y clientes de prueba de ese rubro, para que veas el POS,
   el inventario y los reportes con datos creíbles.
3. Está marcado como **DEMO** y te pide confirmación. Si ya había datos demo
   cargados, te pregunta antes de regenerarlos.

> **No uses datos demo sobre datos reales.** Es sólo para una instalación de
> prueba. Cuando estés listo para trabajar de verdad, instala limpio o pide a tu
> técnico que borre los datos demo, y recién ahí importa tu catálogo real.

## Importar tu catálogo real (paso a paso)

En el módulo **Importar / Exportar catálogo**:

### Paso 1 — Prepara la planilla

Tu archivo tiene que ser **CSV** (en Excel: *Guardar como → CSV*). La **primera
fila es la cabecera** (los nombres de las columnas).

**Columnas obligatorias:**

- `name` (o `nombre`) — el nombre del producto.
- `price` (o `precio`, o `sale_price`) — el precio de venta.

**Columnas opcionales que el sistema reconoce:**

`external_id` · `barcode` (código de barras) · `cost_price` (costo) · `stock`
(existencia) · `category` (categoría) · `presentation` (presentación) ·
`discount_percent` · `description` · `image_url` · `slug`

Y, **solo para farmacia**: `laboratory` (laboratorio) · `active_ingredient`
(principio activo) · `therapeutic_action` · `prescription_type` (tipo de receta).

**Comodidades pensadas para Chile** (no tienes que pelear con el formato):

- Acepta cabeceras en **español**: `nombre`, `precio`, `código`, `existencia`…
- Acepta separador **`;`** o **`,`** (el que usa el Excel chileno).
- Acepta precios con **punto de miles**: `1.990` se entiende como `1990`.
- Ignora el carácter invisible (BOM) que Excel a veces agrega al inicio.

### Paso 2 — Elige el archivo y previsualiza

1. Toca **Elegir archivo CSV** y selecciona tu planilla.
2. Toca **Previsualizar**.

La vista previa **no guarda nada todavía**. Te muestra un cartel
*"Vista previa — todavía no se guardó nada. Revisa los números y confirma para
importar."* y un resumen con cuántos productos se van a **crear**, cuántos
**actualizar**, cuántos **fallidos** y el **total ok**.

Si alguna fila tiene problemas, aparece una tabla **Filas rechazadas** que te
dice la **línea** y el **motivo** exacto (por ejemplo, falta el precio). Corrige
esas filas en tu Excel y vuelve a previsualizar.

### Paso 3 — Confirma

Cuando los números te cuadren, toca **Confirmar importación**. Recién ahí se
guarda. El sistema importa **exactamente lo que viste en la vista previa**. Si
te arrepientes antes de confirmar, toca **Cancelar**.

## Reimportar sin duplicar (actualizar precios/stock)

Si tu planilla incluye la columna `external_id` (un código único por producto),
puedes **volver a subir el mismo archivo** después de editarlo y el sistema
**actualiza** los productos en vez de duplicarlos. Es la forma cómoda de
cambiar precios en masa: exportas, editas en Excel, reimportas.

## Exportar tu catálogo

El botón **Exportar catálogo CSV** descarga **todo tu catálogo actual** en un
archivo con la fecha en el nombre (ej: `catalogo-2027-01-15.csv`). Usa **las
mismas columnas** que la importación, así que el ciclo natural es:
**exportar → editar en Excel → reimportar**. También sirve como copia rápida
de tus productos.

> Vuelve al [índice](./README.md).
