package cl.rutbusiness.app.ui.ventas

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Gate de copy de "Lo que vendiste" (ola 29, ADR-0022). Puro JVM, mismo
 * criterio que `CopyMenuTest.kt`.
 */
class CopyVentasTest {

    private val palabrasProhibidasFeria = listOf(
        "boleta",
        "catálogo",
        "catalogo",
        "stock",
        "cajón",
        "cajon",
        "arqueo",
        "transacción",
        "transaccion",
        "orden",
        "pedido",
        "sku",
        "ítem",
        "item",
    )

    private val palabrasDeVoseoArgentino = listOf(
        "tenés",
        "escribí",
        "probá",
        "querés",
        "podés",
        "fijate",
    )

    @Test
    fun `titulo y subtitulo cambian por rubro`() {
        assertEquals("Lo que vendiste hoy", tituloHistorial(feria = true))
        assertEquals("Ventas de hoy", tituloHistorial(feria = false))
    }

    @Test
    fun `boton de deshacer dice me equivoque en feria`() {
        assertEquals("Me equivoqué", ctaDeshacerVenta(feria = true))
        assertEquals("Devolver esta venta", ctaDeshacerVenta(feria = false))
    }

    @Test
    fun `confirmacion dice que pasa con la plata segun como se pago`() {
        fun plata(metodo: String) =
            mensajeConfirmarDeshacer(true, "$1.200", metodo, vuelvenCosas = true)
                .removePrefix("Se deshace la venta completa. ")

        assertEquals("Tienes que devolver $1.200 en efectivo.", plata("pos_cash"))
        assertEquals(
            "Tienes que devolver $1.200 por transferencia: la app no manda la plata.",
            plata("pos_transferencia"),
        )
        assertEquals("Se descuentan $1.200 de lo que te debe.", plata("pos_fiado"))
        assertEquals("Tienes que devolver $1.200 en la máquina de la tarjeta.", plata("pos_debit"))
        assertEquals("Tienes que devolver $1.200 por donde te pagaron.", plata("webpay"))
    }

    @Test
    fun `en feria confirmar nunca promete que vuelven cosas`() {
        for (vuelven in listOf(true, false)) {
            assertEquals(
                "Se deshace la venta completa. Tienes que devolver $1.200 en efectivo.",
                mensajeConfirmarDeshacer(true, "$1.200", "pos_cash", vuelvenCosas = vuelven),
            )
        }
    }

    @Test
    fun `en retail confirmar dice si los productos vuelven al stock`() {
        assertEquals(
            "Se anula la venta completa y los productos vuelven al stock. " +
                "Tienes que devolver $1.200 en efectivo.",
            mensajeConfirmarDeshacer(false, "$1.200", "pos_cash", vuelvenCosas = true),
        )
        assertEquals(
            "Se anula la venta completa. Tienes que devolver $1.200 en efectivo.",
            mensajeConfirmarDeshacer(false, "$1.200", "pos_cash", vuelvenCosas = false),
        )
    }

    @Test
    fun `un fiado con abono dice que ya pago una parte`() {
        assertEquals(
            "Ya te pagó una parte. Todavía no se puede deshacer desde acá.",
            mensajeDeshacerFiadoConAbono(feria = true),
        )
        assertEquals(
            "Ya te pagó una parte. Todavía no se puede devolver desde acá.",
            mensajeDeshacerFiadoConAbono(feria = false),
        )
    }

    @Test
    fun `el medio de pago se lee en palabras`() {
        val nombres = mapOf(
            "pos_cash" to "Efectivo",
            "cash" to "Efectivo",
            "pos_transferencia" to "Transferencia",
            "transfer" to "Transferencia",
            "pos_fiado" to "Fiado",
            "pos_debit" to "Tarjeta",
            "pos_card" to "Tarjeta",
            "card" to "Tarjeta",
            "pos_credit" to "Tarjeta de crédito",
            "pos_mixed" to "Efectivo y tarjeta",
            "webpay" to "Otro medio",
            "store" to "Otro medio",
            "" to "Otro medio",
        )
        for ((codigo, nombre) in nombres) assertEquals(codigo, nombre, nombreDelMedio(codigo))
    }

    @Test
    fun `una venta que no se deshace dice por que`() {
        for (motivo in PorQueNoSeDeshace.entries) {
            val linea = porQueNoSeDeshaceEnPalabras(motivo, feria = true)
            if (motivo == PorQueNoSeDeshace.YaEstaDeshecha) {
                assertNull(linea)
            } else {
                assertTrue("$motivo: «$linea»", linea!!.contains("no se puede deshacer"))
            }
        }
    }

    @Test
    fun `etiqueta de venta devuelta nunca depende solo del color`() {
        assertEquals("Deshecha", etiquetaVentaDevuelta(feria = true))
        assertEquals("Devuelta", etiquetaVentaDevuelta(feria = false))
    }

    @Test
    fun `feria nunca usa vocabulario de retail`() {
        for (copy in todoCopyFeriaUsuario()) {
            val bajo = copy.lowercase()
            for (palabra in palabrasProhibidasFeria) {
                assertFalse(
                    "copy feria no puede decir «$palabra»: «$copy»",
                    Regex("""\b$palabra\b""").containsMatchIn(bajo),
                )
            }
        }
    }

    @Test
    fun `ningun copy usa voseo argentino`() {
        for (copy in todoCopyUsuario()) {
            val bajo = copy.lowercase()
            for (palabra in palabrasDeVoseoArgentino) {
                assertFalse(
                    "el copy no puede usar voseo «$palabra»: «$copy»",
                    bajo.contains(palabra),
                )
            }
        }
    }

    private fun todoCopyFeriaUsuario(): List<String> = listOf(
        tituloHistorial(true),
        subtituloHistorial(true),
        tituloEntradaHistorial(true),
        subtituloEntradaHistorial(true),
        nombreDelMedio("pos_cash"),
        nombreDelMedio("pos_transferencia"),
        nombreDelMedio("pos_fiado"),
        nombreDelMedio("webpay"),
        etiquetaVentaDevuelta(true),
        tituloVacioHistorial(true),
        beneficioVacioHistorial(true),
        pistaVacioHistorial(true),
        tituloErrorHistorial(true),
        tituloDetalleVenta(true),
        subtituloDetalleVenta(),
        tituloQueLlevaba(true),
        tituloComoPago(),
        tituloCuandoFue(),
        ctaDeshacerVenta(true),
        ctaDeshaciendo(true),
        tituloConfirmarDeshacer(true),
        mensajeConfirmarDeshacer(true, "$1.200", "pos_cash", vuelvenCosas = true),
        mensajeConfirmarDeshacer(true, "$1.200", "pos_transferencia", vuelvenCosas = false),
        mensajeConfirmarDeshacer(true, "$1.200", "pos_fiado", vuelvenCosas = true),
        tituloDeshacerEnDuda(true),
        mensajeDeshacerRechazado(true),
        mensajeDeshacerSinCaja(true),
        mensajeDeshacerFiadoConAbono(true),
        mensajeDeshacerEnDuda(),
        ctaVerComoQuedo(),
        botonConfirmarDeshacer(true),
        botonCancelarDeshacer(),
        motivoDeDevolucion(true),
        avisoDeshecha(true),
        tituloErrorDeshacer(true),
        mensajeSinPermisoDeshacer(true),
    ) + PorQueNoSeDeshace.entries.mapNotNull { porQueNoSeDeshaceEnPalabras(it, feria = true) }

    private fun todoCopyUsuario(): List<String> = todoCopyFeriaUsuario() + listOf(
        tituloHistorial(false),
        subtituloHistorial(false),
        tituloEntradaHistorial(false),
        subtituloEntradaHistorial(false),
        etiquetaVentaDevuelta(false),
        tituloVacioHistorial(false),
        beneficioVacioHistorial(false),
        pistaVacioHistorial(false),
        tituloErrorHistorial(false),
        tituloDetalleVenta(false),
        tituloQueLlevaba(false),
        ctaDeshacerVenta(false),
        ctaDeshaciendo(false),
        tituloConfirmarDeshacer(false),
        mensajeConfirmarDeshacer(false, "$1.200", "pos_cash", vuelvenCosas = true),
        mensajeConfirmarDeshacer(false, "$1.200", "pos_transferencia", vuelvenCosas = false),
        mensajeConfirmarDeshacer(false, "$1.200", "pos_fiado", vuelvenCosas = true),
        tituloDeshacerEnDuda(false),
        mensajeDeshacerRechazado(false),
        mensajeDeshacerSinCaja(false),
        mensajeDeshacerFiadoConAbono(false),
        botonConfirmarDeshacer(false),
        motivoDeDevolucion(false),
        avisoDeshecha(false),
        tituloErrorDeshacer(false),
        mensajeSinPermisoDeshacer(false),
    ) + PorQueNoSeDeshace.entries.mapNotNull { porQueNoSeDeshaceEnPalabras(it, feria = false) }
}
