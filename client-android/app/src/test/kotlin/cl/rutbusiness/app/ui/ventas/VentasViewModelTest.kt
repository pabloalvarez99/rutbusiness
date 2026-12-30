package cl.rutbusiness.app.ui.ventas

import cl.rutbusiness.core.net.ApiFactory
import cl.rutbusiness.core.session.AlmacenamientoPlataforma
import cl.rutbusiness.core.session.EstadoSesion
import cl.rutbusiness.core.session.SessionRepository
import cl.rutbusiness.core.session.TokenStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * `VentasViewModel` contra un server de mentira, mismo criterio que
 * `CobrarSesionYClientesTest`: `SessionRepository` arma su propio
 * `ApiFactory` con el motor de la plataforma, así que no hay `MockEngine`
 * posible acá — se levanta un `ServerSocket` de mentira en su lugar.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
@OptIn(ExperimentalCoroutinesApi::class)
class VentasViewModelTest {

    private class ServerDeMentira(private val responder: (String) -> String) {
        private val socket = ServerSocket(0)
        val pedidos = CopyOnWriteArrayList<String>()

        /** Lo que llegó en cada `POST /api/v1/pos/returns`. */
        val devoluciones = CopyOnWriteArrayList<String>()
        val puerto: Int get() = socket.localPort
        val baseUrl: String get() = "http://127.0.0.1:$puerto"

        private val hilo = Thread {
            while (!socket.isClosed) {
                val cliente = try {
                    socket.accept()
                } catch (_: Exception) {
                    return@Thread
                }
                // Un hilo por pedido: así una respuesta demorada no frena a las otras.
                Thread { runCatching { atender(cliente) } }.apply { isDaemon = true; start() }
            }
        }.apply { isDaemon = true; start() }

        private fun atender(cliente: Socket) = cliente.use { s ->
            val entrada = s.getInputStream().bufferedReader(Charsets.ISO_8859_1)
            val primera = entrada.readLine() ?: return
            val ruta = primera.split(" ").getOrElse(1) { "" }
            pedidos += ruta
            var largo = 0
            while (true) {
                val linea = entrada.readLine() ?: break
                if (linea.isEmpty()) break
                if (linea.startsWith("Content-Length:", ignoreCase = true)) {
                    largo = linea.substringAfter(':').trim().toIntOrNull() ?: 0
                }
            }
            // En ISO-8859-1 cada byte es un carácter, así que el largo calza.
            val cuerpo = ByteArray(largo) { entrada.read().toByte() }.decodeToString()
            if (ruta.startsWith("/api/v1/pos/returns")) devoluciones += cuerpo
            s.getOutputStream().write(responder(ruta).toByteArray())
            s.getOutputStream().flush()
        }

        fun cerrar() {
            socket.close()
            hilo.interrupt()
        }
    }

    private fun respuesta(codigo: Int, razon: String, cuerpo: String): String =
        "HTTP/1.1 $codigo $razon\r\n" +
            "Content-Type: application/json\r\n" +
            "Content-Length: ${cuerpo.toByteArray().size}\r\n" +
            "Connection: close\r\n\r\n" +
            cuerpo

    private var server: ServerDeMentira? = null

    @Before
    fun antes() {
        Dispatchers.setMain(UnconfinedTestDispatcher())
    }

    @After
    fun despues() {
        server?.cerrar()
        Dispatchers.resetMain()
    }

    private class TokenEnMemoria : TokenStore {
        private var valor: String? = null
        override suspend fun leer(): String? = valor
        override suspend fun guardar(token: String) { valor = token }
        override suspend fun borrar() { valor = null }
    }

    private fun sesionActivaContra(baseUrl: String): SessionRepository {
        val app = RuntimeEnvironment.getApplication()
        val almacen = AlmacenamientoPlataforma.conTokensDePrueba(app, TokenEnMemoria())
        val sesion = SessionRepository(almacen)
        runBlocking {
            almacen.preferencias.guardarBaseUrl(baseUrl)
            almacen.tokens.guardar("token-de-prueba")
            sesion.restaurar()
        }
        assertTrue(
            "la prueba necesita arrancar con sesión activa",
            sesion.estado.value is EstadoSesion.Activa,
        )
        return sesion
    }

    private fun esperar(ms: Long = 5_000, condicion: () -> Boolean): Boolean {
        val hasta = System.currentTimeMillis() + ms
        while (System.currentTimeMillis() < hasta) {
            if (condicion()) return true
            Thread.sleep(20)
        }
        return condicion()
    }

    @Test
    fun `un error de red no borra la lista que ya se mostraba`() {
        val ventaDeVerdad = """
            [{"id":"order:a","status":"completed","payment_method":"pos_cash","total":"1000","refunded_total":"0","created_at":"2026-08-17T10:00:00Z"}]
        """.trimIndent()
        var primeraLlamada = true
        server = ServerDeMentira { ruta ->
            when {
                ruta.startsWith("/api/v1/settings/money.currency") ->
                    respuesta(404, "Not Found", """{"error":{"code":"NOT_FOUND","message":"no"}}""")

                ruta.startsWith("/api/v1/orders") && primeraLlamada -> {
                    primeraLlamada = false
                    respuesta(200, "OK", ventaDeVerdad)
                }

                ruta.startsWith("/api/v1/orders") ->
                    respuesta(503, "Service Unavailable", """{"error":{"code":"DOWN","message":"caído"}}""")

                else -> respuesta(404, "Not Found", "{}")
            }
        }
        val sesion = sesionActivaContra(server!!.baseUrl)
        val vm = VentasViewModel(sesion)

        assertTrue(esperar { vm.ventas.isNotEmpty() })
        assertEquals(1, vm.ventas.size)

        vm.cargar()
        assertTrue(esperar { vm.error != null })
        assertEquals(1, vm.ventas.size)
    }

    @Test
    fun `una venta refunded no dispara la devolucion`() {
        val ventaDevuelta = """
            [{"id":"order:a","status":"refunded","payment_method":"pos_cash","total":"1000","refunded_total":"1000","created_at":"2026-08-17T10:00:00Z"}]
        """.trimIndent()
        val detalleDevuelto = """
            {"order":{"id":"order:a","status":"refunded","payment_method":"pos_cash","total":"1000","refunded_total":"1000","created_at":"2026-08-17T10:00:00Z"},
             "items":[{"id":"item:1","product_name":"Tomate","quantity":1,"unit_price":"1000","subtotal":"1000"}]}
        """.trimIndent()
        var devolucionesRecibidas = 0
        server = ServerDeMentira { ruta ->
            when {
                ruta.startsWith("/api/v1/settings/money.currency") ->
                    respuesta(404, "Not Found", """{"error":{"code":"NOT_FOUND","message":"no"}}""")

                ruta.startsWith("/api/v1/orders/") -> respuesta(200, "OK", detalleDevuelto)
                ruta.startsWith("/api/v1/orders") -> respuesta(200, "OK", ventaDevuelta)
                ruta.startsWith("/api/v1/pos/returns") -> {
                    devolucionesRecibidas++
                    respuesta(200, "OK", """{"order_marked_refunded":true}""")
                }

                else -> respuesta(404, "Not Found", "{}")
            }
        }
        val sesion = sesionActivaContra(server!!.baseUrl)
        val vm = VentasViewModel(sesion)

        assertTrue(esperar { vm.ventas.isNotEmpty() })
        val venta = vm.ventas.single()
        assertTrue(venta.estaDevuelta)

        vm.abrirVenta(venta)
        assertTrue(esperar { vm.detalle != null })

        vm.deshacer(feria = true)
        // El guardia de porQueNoSeDeshace corta antes de llamar al server.
        Thread.sleep(200)
        assertEquals(0, devolucionesRecibidas)
    }

    @Test
    fun `deshacer con exito recarga la lista desde el server`() {
        val ventaViva = """
            [{"id":"order:a","status":"completed","payment_method":"pos_cash","total":"1000","refunded_total":"0","created_at":"2026-08-17T10:00:00Z"}]
        """.trimIndent()
        val ventaYaDevuelta = """
            [{"id":"order:a","status":"refunded","payment_method":"pos_cash","total":"1000","refunded_total":"1000","created_at":"2026-08-17T10:00:00Z"}]
        """.trimIndent()
        val detalleVivo = """
            {"order":{"id":"order:a","status":"completed","payment_method":"pos_cash","total":"1000","refunded_total":"0","created_at":"2026-08-17T10:00:00Z"},
             "items":[{"id":"item:1","product_name":"Tomate","quantity":1,"unit_price":"1000","subtotal":"1000"}]}
        """.trimIndent()
        var listasServidas = 0
        server = ServerDeMentira { ruta ->
            when {
                ruta.startsWith("/api/v1/settings/money.currency") ->
                    respuesta(404, "Not Found", """{"error":{"code":"NOT_FOUND","message":"no"}}""")

                ruta.startsWith("/api/v1/orders/") -> respuesta(200, "OK", detalleVivo)
                ruta.startsWith("/api/v1/orders") -> {
                    listasServidas++
                    // La segunda vez que se pide la lista (después de deshacer) el
                    // server ya la muestra devuelta: es la prueba de que el
                    // ViewModel no la marcó en memoria, sino que preguntó de nuevo.
                    respuesta(200, "OK", if (listasServidas <= 1) ventaViva else ventaYaDevuelta)
                }

                ruta.startsWith("/api/v1/pos/returns") ->
                    respuesta(200, "OK", """{"order_marked_refunded":true}""")

                else -> respuesta(404, "Not Found", "{}")
            }
        }
        val sesion = sesionActivaContra(server!!.baseUrl)
        val vm = VentasViewModel(sesion)

        assertTrue(esperar { vm.ventas.isNotEmpty() })
        vm.abrirVenta(vm.ventas.single())
        assertTrue(esperar { vm.detalle != null })

        vm.deshacer(feria = true)
        assertTrue(esperar { vm.ventas.any { it.estaDevuelta } })
        assertNull(vm.errorDeAccion)
    }

    @Test
    fun `un 403 al deshacer da un mensaje que dice a quien pedirselo`() {
        val ventaViva = """
            [{"id":"order:a","status":"completed","payment_method":"pos_cash","total":"1000","refunded_total":"0","created_at":"2026-08-17T10:00:00Z"}]
        """.trimIndent()
        val detalleVivo = """
            {"order":{"id":"order:a","status":"completed","payment_method":"pos_cash","total":"1000","refunded_total":"0","created_at":"2026-08-17T10:00:00Z"},
             "items":[{"id":"item:1","product_name":"Tomate","quantity":1,"unit_price":"1000","subtotal":"1000"}]}
        """.trimIndent()
        server = ServerDeMentira { ruta ->
            when {
                ruta.startsWith("/api/v1/settings/money.currency") ->
                    respuesta(404, "Not Found", """{"error":{"code":"NOT_FOUND","message":"no"}}""")

                ruta.startsWith("/api/v1/orders/") -> respuesta(200, "OK", detalleVivo)
                ruta.startsWith("/api/v1/orders") -> respuesta(200, "OK", ventaViva)
                ruta.startsWith("/api/v1/pos/returns") ->
                    respuesta(403, "Forbidden", """{"error":{"code":"FORBIDDEN","message":"no puedes"}}""")

                else -> respuesta(404, "Not Found", "{}")
            }
        }
        val sesion = sesionActivaContra(server!!.baseUrl)
        val vm = VentasViewModel(sesion)

        assertTrue(esperar { vm.ventas.isNotEmpty() })
        vm.abrirVenta(vm.ventas.single())
        assertTrue(esperar { vm.detalle != null })

        vm.deshacer(feria = true)
        assertTrue(esperar { vm.errorDeAccion != null })
        val error = vm.errorDeAccion
        assertNotNull(error)
        assertEquals(mensajeSinPermisoDeshacer(feria = true), error!!.message)
    }

    // --- deshacer: lo que se manda y lo que pasa cuando algo sale mal ---------

    private fun orden(
        id: String = "order:venta",
        estado: String = "paid",
        devuelto: String = "0",
        descuento: String = "0",
        metodo: String = "pos_cash",
    ): String =
        """{"id":"$id","status":"$estado","payment_method":"$metodo","total":"3000","discount":"$descuento",""" +
            """"refunded_total":"$devuelto","created_at":"2026-08-17T10:00:00Z"}"""

    private fun detalleDe(orden: String): String =
        """{"order":$orden,"items":[{"id":"item:1","product":"product:tomate","product_name":"Tomate",""" +
            """"quantity":2,"unit_price":"1500","subtotal":"3000"}]}"""

    /** Un puesto con las ventas dadas, su detalle y lo que conteste al deshacer. */
    private fun puesto(
        lista: String = "[${orden()}]",
        detalle: (String) -> String = { respuesta(200, "OK", detalleDe(orden())) },
        alDeshacer: () -> String = { respuesta(201, "Created", """{"order_marked_refunded":true}""") },
    ): VentasViewModel {
        server = ServerDeMentira { ruta ->
            when {
                ruta.startsWith("/api/v1/orders/") -> detalle(ruta)
                ruta.startsWith("/api/v1/orders") -> respuesta(200, "OK", lista)
                ruta.startsWith("/api/v1/pos/returns") -> alDeshacer()
                else -> respuesta(404, "Not Found", """{"error":{"code":"NOT_FOUND","message":"no"}}""")
            }
        }
        val vm = VentasViewModel(sesionActivaContra(server!!.baseUrl))
        assertTrue("no llegó la lista", esperar { vm.ventas.isNotEmpty() })
        return vm
    }

    private fun VentasViewModel.abrirYEsperar(venta: VentaDto = ventas.first()) {
        abrirVenta(venta)
        assertTrue("no llegó el detalle", esperar { detalle != null && !cargandoDetalle })
    }

    @Test
    fun `deshacer manda una sola vez lo que dice el contrato`() {
        val vm = puesto()
        vm.abrirYEsperar()

        vm.pedirConfirmarDeshacer()
        vm.deshacer(feria = true)
        assertTrue(esperar { vm.avisoDeDeshecho != null })

        val contrato = javaClass.getResource("/contrato/deshacer-efectivo.json")!!.readText()
        assertEquals(
            ApiFactory.JSON.parseToJsonElement(contrato),
            ApiFactory.JSON.parseToJsonElement(server!!.devoluciones.single()),
        )
    }

    @Test
    fun `si se corta ofrece ver como quedo y no manda otra devolucion`() {
        var escrita = false
        val vm = puesto(
            detalle = {
                val venta = if (escrita) orden(estado = "refunded", devuelto = "3000") else orden()
                respuesta(200, "OK", detalleDe(venta))
            },
            // El server la escribió, pero la respuesta se corta a la mitad.
            alDeshacer = {
                escrita = true
                "HTTP/1.1 201 Created\r\nContent-Type: application/json\r\n" +
                    "Content-Length: 500\r\nConnection: close\r\n\r\n{\"order_mar"
            },
        )
        vm.abrirYEsperar()

        vm.deshacer(feria = true)
        assertTrue(esperar { vm.errorDeAccion != null })

        val error = vm.errorDeAccion!!
        assertEquals("No sabemos si quedó deshecha", error.title)
        assertEquals("Ver cómo quedó", error.retryLabel)
        assertNull("el botón de deshacer no puede seguir a la vista", vm.detalle)
        assertNull(vm.avisoDeDeshecho)

        vm.deshacer(feria = true)
        vm.reintentarDetalle()
        assertTrue(esperar { vm.detalle != null })

        assertTrue(vm.detalle!!.order.estaDevuelta)
        assertNull(vm.errorDeAccion)
        assertEquals(1, server!!.devoluciones.size)
    }

    @Test
    fun `el detalle que llega tarde no pisa a la venta abierta`() {
        val soltarLaPrimera = CountDownLatch(1)
        val primeraServida = CountDownLatch(1)
        val vm = puesto(
            lista = "[${orden("order:uno")},${orden("order:dos")}]",
            detalle = { ruta ->
                if (ruta.contains("uno")) {
                    soltarLaPrimera.await(5, TimeUnit.SECONDS)
                    primeraServida.countDown()
                    respuesta(200, "OK", detalleDe(orden("order:uno")))
                } else {
                    respuesta(200, "OK", detalleDe(orden("order:dos")))
                }
            },
        )

        vm.abrirVenta(vm.ventas.first { it.id == "order:uno" })
        vm.volverALaLista()
        vm.abrirYEsperar(vm.ventas.first { it.id == "order:dos" })

        soltarLaPrimera.countDown()
        assertTrue(primeraServida.await(5, TimeUnit.SECONDS))
        Thread.sleep(300)

        assertEquals("order:dos", vm.detalle?.order?.id)
        assertEquals("order:dos", vm.ventaElegida?.id)
    }

    @Test
    fun `volver no hace nada mientras se deshace`() {
        val soltar = CountDownLatch(1)
        val vm = puesto(
            alDeshacer = {
                soltar.await(5, TimeUnit.SECONDS)
                respuesta(201, "Created", """{"order_marked_refunded":true}""")
            },
        )
        vm.abrirYEsperar()
        vm.pedirConfirmarDeshacer()
        vm.deshacer(feria = true)
        assertTrue(vm.deshaciendo)

        vm.cancelarDeshacer()
        vm.volverALaLista()

        assertEquals(PasoDeVentas.Confirmando, vm.paso)
        assertEquals("order:venta", vm.ventaElegida?.id)
        soltar.countDown()
        assertTrue(esperar { !vm.deshaciendo && vm.avisoDeDeshecho != null })
        assertEquals(PasoDeVentas.Detalle, vm.paso)
    }

    @Test
    fun `sin caja abierta dice que primero abra el puesto`() {
        val vm = puesto(
            alDeshacer = {
                respuesta(409, "Conflict", """{"error":{"code":"CONFLICT","message":"no hay caja abierta"}}""")
            },
        )
        vm.abrirYEsperar()

        vm.deshacer(feria = true)
        assertTrue(esperar { vm.errorDeAccion != null })

        assertEquals("No se pudo deshacer", vm.errorDeAccion!!.title)
        assertEquals(mensajeDeshacerSinCaja(feria = true), vm.errorDeAccion!!.message)
        assertNull(vm.errorDeAccion!!.retryLabel)
    }

    @Test
    fun `un fiado con abono dice que ya pago una parte y no habla de abrir el puesto`() {
        val fiada = orden(metodo = "pos_fiado")
        val vm = puesto(
            lista = "[$fiada]",
            detalle = { respuesta(200, "OK", detalleDe(fiada)) },
            alDeshacer = {
                respuesta(409, "Conflict", """{"error":{"code":"CONFLICT","message":"debe menos"}}""")
            },
        )
        vm.abrirYEsperar()

        vm.deshacer(feria = true)
        assertTrue(esperar { vm.errorDeAccion != null })

        assertEquals("No se pudo deshacer", vm.errorDeAccion!!.title)
        assertEquals(mensajeDeshacerFiadoConAbono(feria = true), vm.errorDeAccion!!.message)
        assertNull(vm.errorDeAccion!!.retryLabel)
    }

    @Test
    fun `si el server la rechaza manda de vuelta a la lista`() {
        val vm = puesto(
            alDeshacer = {
                respuesta(400, "Bad Request", """{"error":{"code":"INVALID","message":"excede lo vendido"}}""")
            },
        )
        vm.abrirYEsperar()

        vm.deshacer(feria = true)
        assertTrue(esperar { vm.errorDeAccion != null })

        assertEquals("No se pudo deshacer", vm.errorDeAccion!!.title)
        assertEquals(mensajeDeshacerRechazado(feria = true), vm.errorDeAccion!!.message)
        assertNull(vm.errorDeAccion!!.retryLabel)
    }

    @Test
    fun `una venta con descuento no manda ninguna devolucion`() {
        val conDescuento = orden(descuento = "500")
        val vm = puesto(
            lista = "[$conDescuento]",
            detalle = { respuesta(200, "OK", detalleDe(conDescuento)) },
        )
        vm.abrirYEsperar()

        vm.deshacer(feria = true)

        assertFalse(vm.deshaciendo)
        Thread.sleep(200)
        assertTrue(server!!.devoluciones.isEmpty())
    }
}
