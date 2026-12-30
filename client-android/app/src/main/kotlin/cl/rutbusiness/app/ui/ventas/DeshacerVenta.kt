package cl.rutbusiness.app.ui.ventas

import cl.rutbusiness.app.ui.catalogo.NOMBRE_VENTA_SUELTA
import cl.rutbusiness.core.money.Dinero
import cl.rutbusiness.core.pos.MedioDePago

/** Valor de `metodo_reembolso` con el que el server saca la plata de la caja. */
private const val REEMBOLSO_EN_EFECTIVO = "efectivo"

/** Por qué una venta no ofrece el botón de deshacer. */
internal enum class PorQueNoSeDeshace {
    YaEstaDeshecha,

    /** Parte en efectivo y parte con tarjeta: el server no sabe separarlas. */
    PagoMixto,

    /** Ya se devolvió algo: mandarla entera pasaría de lo vendido. */
    DevueltaEnParte,

    /** El server suma las líneas sin el descuento y devolvería de más. */
    ConDescuento,

    /** Ni cobrada ni terminada: esperando, anulada u otro estado. */
    OtroEstado,
}

/** `null` si la venta se puede deshacer entera desde acá. */
internal fun VentaDto.porQueNoSeDeshace(): PorQueNoSeDeshace? = when {
    estaDevuelta -> PorQueNoSeDeshace.YaEstaDeshecha
    status != "paid" && status != "completed" -> PorQueNoSeDeshace.OtroEstado
    metodoDePago == "pos_mixed" -> PorQueNoSeDeshace.PagoMixto
    hayPlata(totalDevuelto) -> PorQueNoSeDeshace.DevueltaEnParte
    hayPlata(descuento) -> PorQueNoSeDeshace.ConDescuento
    else -> null
}

/** Un monto que no se entiende cuenta como plata: ante la duda no se deshace. */
private fun hayPlata(monto: String): Boolean =
    Dinero.deTextoDeServidor(monto)?.let { it > Dinero.CERO } ?: true

/**
 * Si al deshacer esta línea vuelve algo a lo que hay para vender.
 *
 * «Venta suelta» es un producto sin existencias: el server igual le sumaría.
 */
internal val ItemDeVentaDto.vuelveAExistencias: Boolean
    get() = product != null &&
        !nombreDelProducto.trim().equals(NOMBRE_VENTA_SUELTA, ignoreCase = true)

/**
 * El cuerpo para deshacer la venta entera, con las líneas tal como las mandó
 * el server.
 *
 * `metodo_reembolso` va solo en efectivo, que es lo único que saca plata de la
 * caja. En fiado tiene que faltar: así el server baja la deuda.
 */
internal fun DetalleDeVentaDto.comoDevolucion(motivo: String): NuevaDevolucion = NuevaDevolucion(
    order = order.id,
    motivo = motivo,
    items = items.map { item ->
        ItemDeDevolucion(
            product = item.product,
            nombreDelProducto = item.nombreDelProducto,
            quantity = item.quantity,
            precioUnitario = item.precioUnitario,
            restock = item.vuelveAExistencias,
        )
    },
    metodoDeReembolso = REEMBOLSO_EN_EFECTIVO.takeIf {
        order.metodoDePago == MedioDePago.Efectivo.codigo
    },
)
