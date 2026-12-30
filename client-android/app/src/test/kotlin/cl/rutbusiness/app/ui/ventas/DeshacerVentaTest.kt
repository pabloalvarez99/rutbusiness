package cl.rutbusiness.app.ui.ventas

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Qué ventas se pueden deshacer desde la app. Puro JVM. */
class DeshacerVentaTest {

    private val cobrada = VentaDto(
        id = "order:venta",
        status = "paid",
        metodoDePago = "pos_cash",
        total = "3000",
    )

    @Test
    fun `una venta cobrada o terminada se puede deshacer`() {
        assertNull(cobrada.porQueNoSeDeshace())
        assertNull(cobrada.copy(status = "completed").porQueNoSeDeshace())
        assertNull(
            cobrada.copy(totalDevuelto = "0.00", descuento = "0.00").porQueNoSeDeshace(),
        )
    }

    @Test
    fun `lo que el server devolveria mal no se ofrece`() {
        assertEquals(
            PorQueNoSeDeshace.YaEstaDeshecha,
            cobrada.copy(status = "refunded", totalDevuelto = "3000").porQueNoSeDeshace(),
        )
        assertEquals(
            PorQueNoSeDeshace.PagoMixto,
            cobrada.copy(metodoDePago = "pos_mixed").porQueNoSeDeshace(),
        )
        assertEquals(
            PorQueNoSeDeshace.DevueltaEnParte,
            cobrada.copy(totalDevuelto = "1500.00").porQueNoSeDeshace(),
        )
        assertEquals(
            PorQueNoSeDeshace.ConDescuento,
            cobrada.copy(descuento = "500").porQueNoSeDeshace(),
        )
        for (estado in listOf("pending", "reserved", "cancelled", "")) {
            assertEquals(
                "estado «$estado»",
                PorQueNoSeDeshace.OtroEstado,
                cobrada.copy(status = estado).porQueNoSeDeshace(),
            )
        }
    }

    @Test
    fun `un monto que no se entiende no deja deshacer`() {
        assertEquals(
            PorQueNoSeDeshace.ConDescuento,
            cobrada.copy(descuento = "raro").porQueNoSeDeshace(),
        )
    }

    @Test
    fun `solo vuelve a existencias lo que tiene producto y no es venta suelta`() {
        val tomate = ItemDeVentaDto(product = "product:tomate", nombreDelProducto = "Tomate")
        assertTrue(tomate.vuelveAExistencias)
        assertFalse(tomate.copy(product = null).vuelveAExistencias)
        assertFalse(tomate.copy(nombreDelProducto = " venta suelta ").vuelveAExistencias)
    }

    @Test
    fun `una linea sin producto se manda sin reponer`() {
        val devolucion = DetalleDeVentaDto(
            order = cobrada,
            items = listOf(
                ItemDeVentaDto(nombreDelProducto = "Tomate", quantity = 1, precioUnitario = "3000"),
            ),
        ).comoDevolucion("motivo")

        assertFalse(devolucion.items.single().restock)
    }
}
