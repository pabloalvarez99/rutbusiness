package cl.rutbusiness.app.ui.ventas

import cl.rutbusiness.core.pos.MedioDePago

/**
 * Copy de "Lo que vendiste" según feria vs retail formal (ADR-0022).
 *
 * Extraído para tests unitarios sin montar Compose, mismo criterio que
 * `CopyMenu.kt` y `CopyResumen.kt`.
 *
 * Nunca en feria: boleta, catálogo, stock, cajón, arqueo, transacción, orden,
 * pedido, SKU, ítem. En feria se dice: lo que vendiste, una venta, lo que
 * llevaba, papel, el día, el puesto.
 *
 * Español de Chile, tuteo chileno. Nunca voseo argentino.
 */

// --- pantalla principal -------------------------------------------------

internal fun tituloHistorial(feria: Boolean): String =
    if (feria) "Lo que vendiste hoy" else "Ventas de hoy"

internal fun subtituloHistorial(feria: Boolean): String =
    if (feria) {
        "Revisa el día y deshaz una venta si te equivocaste"
    } else {
        "Revisa las ventas del día y anula una si hubo un error"
    }

/** Entrada del menú del puesto que abre esta pantalla. */
internal fun tituloEntradaHistorial(feria: Boolean): String =
    if (feria) "Lo que vendiste" else "Ventas de hoy"

internal fun subtituloEntradaHistorial(feria: Boolean): String =
    if (feria) "Ve el día y deshaz una venta si te equivocaste" else "Ver y anular ventas del día"

// --- fila de una venta ----------------------------------------------------

/**
 * Con qué se pagó, en palabras. Un código que esta versión no conoce dice
 * «Otro medio»: el código del server nunca llega a la pantalla.
 */
internal fun nombreDelMedio(metodo: String): String = when (metodo) {
    MedioDePago.Efectivo.codigo, "cash" -> "Efectivo"
    MedioDePago.Transferencia.codigo, "transfer" -> "Transferencia"
    MedioDePago.Fiado.codigo -> "Fiado"
    "pos_debit", "pos_card", "card" -> "Tarjeta"
    "pos_credit" -> "Tarjeta de crédito"
    "pos_mixed" -> "Efectivo y tarjeta"
    else -> "Otro medio"
}

internal fun etiquetaVentaDevuelta(feria: Boolean): String =
    if (feria) "Deshecha" else "Devuelta"

// --- vacío del día ----------------------------------------------------------

internal fun tituloVacioHistorial(feria: Boolean): String =
    if (feria) "Todavía no vendes nada hoy" else "Todavía no hay ventas hoy"

internal fun beneficioVacioHistorial(feria: Boolean): String =
    if (feria) {
        "Cuando vendas algo, aparece acá para que puedas revisarlo o deshacerlo si te equivocaste."
    } else {
        "Cada venta que hagas aparece acá, para revisarla o anularla si hubo un error."
    }

internal fun pistaVacioHistorial(feria: Boolean): String =
    if (feria) "Vende algo y vuelve a mirar." else "Registra una venta y vuelve a mirar."

// --- error de carga ----------------------------------------------------------

internal fun tituloErrorHistorial(feria: Boolean): String =
    if (feria) "No pudimos traer lo que vendiste" else "No pudimos traer las ventas"

// --- detalle de una venta ----------------------------------------------------

internal fun tituloDetalleVenta(feria: Boolean): String =
    if (feria) "Lo que llevó" else "Detalle de la venta"

internal fun subtituloDetalleVenta(): String = "Qué se llevó y cómo pagó"

internal fun tituloQueLlevaba(feria: Boolean): String =
    if (feria) "Lo que llevaba" else "Lo que compró"

internal fun tituloComoPago(): String = "Cómo pagó"

internal fun tituloCuandoFue(): String = "Cuándo fue"

// --- botón y confirmación de deshacer ----------------------------------------

internal fun ctaDeshacerVenta(feria: Boolean): String =
    if (feria) "Me equivoqué" else "Devolver esta venta"

internal fun ctaDeshaciendo(feria: Boolean): String =
    if (feria) "Deshaciendo..." else "Devolviendo..."

internal fun tituloConfirmarDeshacer(feria: Boolean): String =
    if (feria) "¿Deshacer esta venta?" else "¿Devolver esta venta?"

/**
 * Qué va a pasar en mercadería y en plata — no "¿estás seguro?". [montoFormateado]
 * ya viene formateado con la moneda del negocio, no se recalcula acá.
 *
 * [vuelvenCosas] es falso en una venta suelta: ahí no hay nada que reponer. En
 * feria no se habla de lo que vuelve: el puesto no lleva la cuenta de lo que hay.
 */
internal fun mensajeConfirmarDeshacer(
    feria: Boolean,
    montoFormateado: String,
    metodo: String,
    vuelvenCosas: Boolean,
): String {
    val venta = when {
        feria -> "Se deshace la venta completa."
        vuelvenCosas -> "Se anula la venta completa y los productos vuelven al stock."
        else -> "Se anula la venta completa."
    }
    return "$venta ${quePasaConLaPlata(montoFormateado, metodo)}"
}

private fun quePasaConLaPlata(monto: String, metodo: String): String = when (metodo) {
    MedioDePago.Efectivo.codigo, "cash" -> "Tienes que devolver $monto en efectivo."
    MedioDePago.Transferencia.codigo, "transfer" ->
        "Tienes que devolver $monto por transferencia: la app no manda la plata."

    MedioDePago.Fiado.codigo -> "Se descuentan $monto de lo que te debe."
    "pos_debit", "pos_card", "card", "pos_credit" ->
        "Tienes que devolver $monto en la máquina de la tarjeta."

    else -> "Tienes que devolver $monto por donde te pagaron."
}

/** La línea que va donde iría el botón. `null` si basta con la etiqueta de deshecha. */
internal fun porQueNoSeDeshaceEnPalabras(motivo: PorQueNoSeDeshace, feria: Boolean): String? {
    val accion = if (feria) "deshacer" else "devolver"
    return when (motivo) {
        PorQueNoSeDeshace.YaEstaDeshecha -> null
        PorQueNoSeDeshace.PagoMixto ->
            "Se pagó una parte en efectivo y otra con tarjeta. Todavía no se puede $accion desde acá."

        PorQueNoSeDeshace.DevueltaEnParte ->
            "Ya se devolvió una parte de esta venta. Lo que queda no se puede $accion desde acá."

        PorQueNoSeDeshace.ConDescuento ->
            "Esta venta tuvo un descuento. Todavía no se puede $accion desde acá."

        PorQueNoSeDeshace.OtroEstado -> "Esta venta no se puede $accion desde acá."
    }
}

internal fun botonConfirmarDeshacer(feria: Boolean): String =
    if (feria) "Sí, deshacer" else "Sí, devolver"

internal fun botonCancelarDeshacer(): String = "No, dejarla como está"

/** Motivo que se manda al server; el server exige que no vaya vacío. */
internal fun motivoDeDevolucion(feria: Boolean): String =
    if (feria) "La feriante deshizo la venta desde la app" else "Devolución anulada desde la app"

// --- resultado de deshacer ----------------------------------------------------

internal fun avisoDeshecha(feria: Boolean): String =
    if (feria) "Listo, quedó deshecha." else "Listo, quedó devuelta."

internal fun tituloErrorDeshacer(feria: Boolean): String =
    if (feria) "No se pudo deshacer" else "No se pudo devolver"

/** Se cortó antes de la respuesta: puede haber quedado deshecha o no. */
internal fun tituloDeshacerEnDuda(feria: Boolean): String =
    if (feria) "No sabemos si quedó deshecha" else "No sabemos si quedó devuelta"

internal fun mensajeDeshacerEnDuda(): String =
    "Se cortó antes de confirmar. Mira cómo quedó antes de intentar de nuevo."

internal fun ctaVerComoQuedo(): String = "Ver cómo quedó"

internal fun mensajeDeshacerRechazado(feria: Boolean): String =
    if (feria) {
        "Esta venta ya estaba deshecha o cambió. Vuelve a la lista y ábrela otra vez."
    } else {
        "Esta venta ya estaba devuelta o cambió. Vuelve a la lista y ábrela otra vez."
    }

/** Un fiado con abono: devolverlo entero dejaría la deuda bajo cero. */
internal fun mensajeDeshacerFiadoConAbono(feria: Boolean): String =
    "Ya te pagó una parte. Todavía no se puede ${if (feria) "deshacer" else "devolver"} desde acá."

internal fun mensajeDeshacerSinCaja(feria: Boolean): String =
    if (feria) {
        "Primero abre el puesto para devolver la plata en efectivo."
    } else {
        "Primero abre la caja para devolver la plata en efectivo."
    }

internal fun mensajeSinPermisoDeshacer(feria: Boolean): String =
    if (feria) {
        "Deshacer una venta lo hace quien administra el puesto. Pídeselo a esa persona."
    } else {
        "Devolver una venta lo hace quien administra el negocio. Pídeselo a esa persona."
    }
