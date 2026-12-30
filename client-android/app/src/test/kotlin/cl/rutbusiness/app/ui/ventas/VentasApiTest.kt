package cl.rutbusiness.app.ui.ventas

import cl.rutbusiness.core.net.ApiFactory
import cl.rutbusiness.core.net.ReporteDeRed
import cl.rutbusiness.core.net.Resultado
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.request.HttpRequestData
import io.ktor.http.HttpStatusCode
import io.ktor.http.content.TextContent
import io.ktor.http.headersOf
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * `VentasApi` sin red: arma la URL de listar/detalle, parsea las dos formas
 * de respuesta, y manda el cuerpo de devolución que dicen los contratos.
 */
class VentasApiTest {

    @Test
    fun `listar arma la URL con from, to y limit`() {
        val pedidos = mutableListOf<HttpRequestData>()
        val api = apiQueResponde(pedidos, """[]""")

        runBlocking {
            VentasApi(api).ventas(desde = "2026-08-17T00:00:00Z", hasta = "2026-08-17T23:59:59Z", limite = 50)
        }

        val pedido = pedidos.single()
        assertTrue(pedido.url.encodedPath.endsWith("/api/v1/orders"))
        assertEquals("2026-08-17T00:00:00Z", pedido.url.parameters["from"])
        assertEquals("2026-08-17T23:59:59Z", pedido.url.parameters["to"])
        assertEquals("50", pedido.url.parameters["limit"])
    }

    @Test
    fun `listar parsea el array de ventas`() {
        val cuerpo = """
            [
              {
                "id": "order:abc123",
                "status": "completed",
                "payment_method": "pos_cash",
                "total": "12000.00",
                "discount": "500.00",
                "refunded_total": "0.00",
                "customer_name": null,
                "notes": null,
                "created_at": "2026-08-17T15:30:00Z"
              }
            ]
        """.trimIndent()
        val api = apiQueResponde(mutableListOf(), cuerpo)

        val r = runBlocking { VentasApi(api).ventas("a", "b", 50) }

        assertTrue("falló listar: $r", r is Resultado.Ok)
        val venta = (r as Resultado.Ok).valor.single()
        assertEquals("order:abc123", venta.id)
        assertEquals("completed", venta.status)
        assertEquals("pos_cash", venta.metodoDePago)
        assertEquals("12000.00", venta.total)
        assertEquals("500.00", venta.descuento)
        assertEquals("0.00", venta.totalDevuelto)
        assertTrue(!venta.estaDevuelta)
    }

    @Test
    fun `una venta refunded se lee por status, no restando montos`() {
        val cuerpo = """[{"id":"order:x","status":"refunded","total":"1000","refunded_total":"1000"}]"""
        val api = apiQueResponde(mutableListOf(), cuerpo)

        val r = runBlocking { VentasApi(api).ventas("a", "b", 50) } as Resultado.Ok
        assertTrue(r.valor.single().estaDevuelta)
    }

    @Test
    fun `detalle codifica el id con dos puntos en la URL`() {
        val pedidos = mutableListOf<HttpRequestData>()
        val cuerpo = """{"order":{"id":"order:abc123"},"items":[]}"""
        val api = apiQueResponde(pedidos, cuerpo)

        runBlocking { VentasApi(api).detalle("order:abc123") }

        val pedido = pedidos.single()
        assertTrue(
            "la URL debe llevar el id codificado: ${pedido.url.encodedPath}",
            pedido.url.encodedPath.endsWith("/api/v1/orders/order%3Aabc123") ||
                pedido.url.encodedPath.endsWith("/api/v1/orders/order:abc123"),
        )
    }

    @Test
    fun `detalle parsea el sobre order mas items`() {
        val cuerpo = """
            {
              "order": {"id": "order:abc123", "status": "completed", "total": "3600"},
              "items": [
                {
                  "id": "item:1",
                  "product": "product:tomate",
                  "product_name": "Tomate",
                  "quantity": 2,
                  "unit_price": "800",
                  "subtotal": "1600"
                }
              ]
            }
        """.trimIndent()
        val api = apiQueResponde(mutableListOf(), cuerpo)

        val r = runBlocking { VentasApi(api).detalle("order:abc123") }

        assertTrue("falló detalle: $r", r is Resultado.Ok)
        val detalle = (r as Resultado.Ok).valor
        assertEquals("order:abc123", detalle.order.id)
        val item = detalle.items.single()
        assertEquals("Tomate", item.nombreDelProducto)
        assertEquals(2L, item.quantity)
        assertEquals("800", item.precioUnitario)
    }

    @Test
    fun `deshacer en efectivo manda lo que dice el contrato`() =
        mandaLoDelContrato("deshacer-efectivo", ventaDeTomates("pos_cash"))

    @Test
    fun `deshacer una transferencia manda lo que dice el contrato`() =
        mandaLoDelContrato("deshacer-transferencia", ventaDeTomates("pos_transferencia"))

    @Test
    fun `deshacer un fiado manda lo que dice el contrato`() =
        mandaLoDelContrato("deshacer-fiado", ventaDeTomates("pos_fiado"))

    @Test
    fun `deshacer una venta suelta manda lo que dice el contrato`() = mandaLoDelContrato(
        "deshacer-venta-suelta",
        venta(
            metodo = "pos_cash",
            total = "2500",
            ItemDeVentaDto(
                product = "product:venta_suelta",
                nombreDelProducto = "Venta suelta",
                quantity = 1,
                precioUnitario = "2500",
                subtotal = "2500",
            ),
        ),
    )

    private fun ventaDeTomates(metodo: String) = venta(
        metodo = metodo,
        total = "3000",
        ItemDeVentaDto(
            product = "product:tomate",
            nombreDelProducto = "Tomate",
            quantity = 2,
            precioUnitario = "1500",
            subtotal = "3000",
        ),
    )

    private fun venta(metodo: String, total: String, item: ItemDeVentaDto) = DetalleDeVentaDto(
        order = VentaDto(
            id = "order:venta",
            status = "paid",
            metodoDePago = metodo,
            total = total,
        ),
        items = listOf(item),
    )

    /**
     * Los mismos archivos los manda `crates/api/tests/deshacer_venta_app.rs` al
     * server de verdad: si la app cambia lo que manda, se cae acá.
     */
    private fun mandaLoDelContrato(contrato: String, detalle: DetalleDeVentaDto) {
        val pedidos = mutableListOf<HttpRequestData>()
        val cuerpo = """{"devolucion":{},"items":[],"stock_movements":[],"order_marked_refunded":true}"""
        val api = apiQueResponde(pedidos, cuerpo)

        val r = runBlocking {
            VentasApi(api).deshacer(detalle.comoDevolucion(motivoDeDevolucion(feria = true)))
        }

        assertTrue("falló deshacer: $r", r is Resultado.Ok)
        assertTrue((r as Resultado.Ok).valor.ventaQuedoAnulada)
        val pedido = pedidos.single()
        assertTrue(pedido.url.encodedPath.endsWith("/api/v1/pos/returns"))
        assertEquals(contratoJson(contrato), cuerpoJson(pedido))
    }

    private fun contratoJson(nombre: String): JsonObject {
        val archivo = javaClass.getResource("/contrato/$nombre.json")
        assertNotNull("falta el contrato $nombre", archivo)
        return ApiFactory.JSON.parseToJsonElement(archivo!!.readText()) as JsonObject
    }

    private fun cuerpoJson(pedido: HttpRequestData): JsonObject {
        val texto = (pedido.body as? TextContent)?.text
        assertNotNull("el request salió sin cuerpo (${pedido.body::class})", texto)
        return ApiFactory.JSON.parseToJsonElement(texto!!) as JsonObject
    }

    private fun apiQueResponde(pedidos: MutableList<HttpRequestData>, cuerpo: String): ApiFactory =
        ApiFactory(
            "http://localhost:8080",
            ReporteDeRed.Nulo,
            MockEngine { pedido ->
                pedidos += pedido
                respond(
                    content = cuerpo,
                    status = HttpStatusCode.OK,
                    headers = headersOf("Content-Type", "application/json"),
                )
            },
        ) { null }
}
