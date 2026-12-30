//! La prueba común del contrato de repetición (`docs/api/repeticion.md`).
//!
//! Manda la misma operación dos veces por HTTP, como lo hace un teléfono que no
//! supo si la primera llegó, y cuenta lo que quedó en la base: registros, stock,
//! caja y deuda. Que la respuesta diga 200 no basta.
//!
//! Lo que el servidor todavía no cumple queda con `#[ignore]` y el equipo que lo
//! arregla. Para ver los números de todo:
//!
//! ```text
//! cargo test --workspace --test integration_repeticion -- --include-ignored --nocapture --test-threads=1
//! ```

mod e2e_common;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use axum::{http::StatusCode, Router};
use e2e_common::*;
use serde_json::{json, Value};
use surrealdb::sql::Thing;

const CLAVE: &str = "7d0c2b54-9a5e-4a1e-8f3a-2b9c64d1e0aa";
const CASOS: &str = include_str!("../../../docs/api/repeticion-casos.json");
const CUERPOS: &str = include_str!("repeticion/cuerpos_de_venta.json");

// --- El puesto ---------------------------------------------------------------

/// Un negocio con tomates a $990, una clienta y una caja abierta con $10.000.
struct Puesto {
    base: TestDb,
    app: Router,
    negocio: Thing,
    token: String,
    tomates: String,
    rosa: String,
    caja: String,
}

/// Lo que hay grabado. Se compara entero: un efecto de más o de menos se nota
/// aunque la respuesta diga que todo salió bien.
type Foto = BTreeMap<&'static str, String>;

const TABLAS: [&str; 9] = [
    "order",
    "order_item",
    "stock_movement",
    "devolucion",
    "customer_ledger",
    "expense",
    "cash_movement",
    "loyalty_transaction",
    "prescription",
];

async fn puesto(stock: i64) -> Puesto {
    let base = spawn_db().await;
    let (negocio, usuario, roles) =
        seed_tenant_admin(&base.db, "feria", "admin@feria.example").await;
    let token = token_for(&usuario, &negocio, roles);
    let negocio = tid_thing(&negocio);
    let tomates = seed_product(&base.db, &negocio, "Tomates", "990", "500", stock, None).await;
    let rosa = seed_customer(&base.db, &negocio, "Rosa").await;
    let caja = seed_cash_session(&base.db, &negocio, &tid_thing(&usuario), "Caja 1", "10000").await;
    let app = api::build_router(state_free(base.db.clone()));
    Puesto {
        base,
        app,
        negocio,
        token,
        tomates,
        rosa,
        caja,
    }
}

impl Puesto {
    async fn mandar(&self, ruta: &str, cuerpo: &Value, clave: Option<&str>) -> (StatusCode, Value) {
        let cabeceras: Vec<(&str, &str)> =
            clave.map(|k| ("idempotency-key", k)).into_iter().collect();
        req_json(
            &self.app,
            "POST",
            ruta,
            Some(&self.token),
            Some(cuerpo.clone()),
            &cabeceras,
        )
        .await
    }

    /// Prepara algo que la prueba necesita y que no es lo que se mide.
    async fn dado(&self, ruta: &str, cuerpo: Value) -> Value {
        let (estado, respuesta) = self.mandar(ruta, &cuerpo, None).await;
        assert!(
            estado.is_success(),
            "no se pudo preparar {ruta}: {estado} {respuesta}"
        );
        respuesta
    }

    async fn sql(&self, consulta: &str) {
        self.base
            .db
            .query(consulta)
            .await
            .unwrap_or_else(|e| panic!("«{consulta}»: {e}"))
            .check()
            .unwrap_or_else(|e| panic!("«{consulta}»: {e}"));
    }

    async fn contar(&self, tabla: &str) -> usize {
        let mut respuesta = self
            .base
            .db
            .query("SELECT VALUE id FROM type::table($tabla)")
            .bind(("tabla", tabla.to_string()))
            .await
            .expect("contar");
        let ids: Vec<Thing> = respuesta.take(0).expect("ids");
        ids.len()
    }

    async fn foto(&self) -> Foto {
        let mut foto = Foto::new();
        for tabla in TABLAS {
            foto.insert(tabla, self.contar(tabla).await.to_string());
        }
        let mut respuesta = self
            .base
            .db
            .query("SELECT VALUE stock FROM ONLY $producto")
            .bind(("producto", tid_thing(&self.tomates)))
            .await
            .expect("stock");
        let stock: Option<i64> = respuesta.take(0).expect("stock");
        foto.insert("stock", stock.expect("el producto existe").to_string());
        let deuda =
            domain::credit::repo::balance(&self.base.db, &self.negocio, &tid_thing(&self.rosa))
                .await
                .expect("deuda");
        foto.insert("deuda", deuda.normalize().to_string());
        let arqueo =
            domain::cash_register::service::arqueo(&self.base.db, &self.negocio, &self.caja)
                .await
                .expect("arqueo");
        let caja = arqueo.session.closing_cash_expected.expect("esperado");
        foto.insert("caja", caja.normalize().to_string());
        foto
    }

    fn venta(&self, cantidad: i64) -> Value {
        json!({
            "items": [self.linea(cantidad)],
            "payment_method": "pos_cash",
            "cash_amount": (990 * cantidad).to_string(),
        })
    }

    fn fiado(&self, cantidad: i64) -> Value {
        json!({
            "items": [self.linea(cantidad)],
            "payment_method": "pos_fiado",
            "customer": self.rosa,
        })
    }

    fn linea(&self, cantidad: i64) -> Value {
        json!({
            "product": self.tomates,
            "product_name": "Tomates",
            "quantity": cantidad,
            "unit_price": "990",
        })
    }

    fn devolucion(&self, orden: &Value, cantidad: i64, metodo: Option<&str>) -> Value {
        json!({
            "order": orden,
            "tipo": "venta",
            "motivo": "Salieron malos",
            "items": [{
                "product": self.tomates,
                "product_name": "Tomates",
                "quantity": cantidad,
                "unit_price": "990",
                "restock": true,
            }],
            "metodo_reembolso": metodo,
        })
    }

    /// Lo grabado pasa a tener `horas` más de antigüedad. La fila de
    /// `idempotency_key` puede no existir: el contrato la elimina.
    async fn envejecer(&self, horas: u32) {
        self.sql(&format!(
            "UPDATE type::table('order') SET created_at = created_at - {horas}h;
             UPDATE idempotency_key SET created_at = created_at - {horas}h, expires_at = expires_at - {horas}h;"
        ))
        .await;
    }

    async fn limpieza_horaria(&self) {
        domain::sales::service::purge_expired_idempotency(&self.base.db)
            .await
            .expect("limpieza");
    }
}

/// Los campos que cambiaron, para que la salida diga qué quedó y no solo que falló.
fn cambios(antes: &Foto, despues: &Foto) -> String {
    let lista: Vec<String> = antes
        .iter()
        .filter(|(campo, valor)| despues[*campo] != **valor)
        .map(|(campo, valor)| format!("{campo} {valor}→{}", despues[campo]))
        .collect();
    if lista.is_empty() {
        "nada".into()
    } else {
        lista.join(", ")
    }
}

fn codigo(cuerpo: &Value) -> &str {
    cuerpo["error"]["code"].as_str().unwrap_or("sin código")
}

// --- Las operaciones que llevan la clave en la cabecera ------------------------

#[derive(Clone, Copy, Debug)]
enum Op {
    Venta,
    Devolucion,
    Abono,
    Gasto,
    Movimiento,
}

struct Envio {
    ruta: String,
    cuerpo: Value,
    /// Lo mismo con otra cantidad o monto.
    otro: Value,
    total: &'static str,
}

impl Op {
    fn nombre(self) -> &'static str {
        match self {
            Op::Venta => "pos_sale",
            Op::Devolucion => "pos_refund",
            Op::Abono => "customer_abono",
            Op::Gasto => "expense",
            Op::Movimiento => "cash_movement",
        }
    }

    /// Dónde viene el id o el total en la respuesta, según la tabla que leen
    /// también los clientes.
    fn campo<'a>(self, cual: &str, respuesta: &'a Value) -> &'a Value {
        let tabla: Value = serde_json::from_str(CASOS).expect("repeticion-casos.json");
        let puntero = tabla["operaciones"]
            .as_array()
            .expect("operaciones")
            .iter()
            .find(|o| o["op"] == self.nombre())
            .and_then(|o| o[cual].as_str().map(str::to_string))
            .expect("puntero");
        respuesta.pointer(&puntero).unwrap_or(&Value::Null)
    }

    /// Deja listo lo que la operación necesita y devuelve el envío.
    async fn envio(self, p: &Puesto) -> Envio {
        match self {
            Op::Venta => Envio {
                ruta: "/api/v1/pos/sale".into(),
                cuerpo: p.venta(3),
                otro: p.venta(4),
                total: "2970",
            },
            Op::Devolucion => {
                let venta = p.dado("/api/v1/pos/sale", p.venta(3)).await;
                let orden = &venta["order"]["id"];
                Envio {
                    ruta: "/api/v1/pos/returns".into(),
                    cuerpo: p.devolucion(orden, 1, Some("efectivo")),
                    otro: p.devolucion(orden, 2, Some("efectivo")),
                    total: "990",
                }
            }
            Op::Abono => {
                p.dado("/api/v1/pos/sale", p.fiado(3)).await;
                Envio {
                    ruta: format!("/api/v1/customers/{}/abono", p.rosa),
                    cuerpo: json!({"amount": "1000", "cash_session": p.caja}),
                    otro: json!({"amount": "1500", "cash_session": p.caja}),
                    total: "1000",
                }
            }
            Op::Gasto => {
                let gasto = |monto: &str| {
                    json!({
                        "category": "flete",
                        "description": "Flete",
                        "amount": monto,
                        "payment_method": "cash",
                        "cash_session": p.caja,
                    })
                };
                Envio {
                    ruta: "/api/v1/expenses".into(),
                    cuerpo: gasto("5000"),
                    otro: gasto("6000"),
                    total: "5000",
                }
            }
            Op::Movimiento => {
                let retiro =
                    |monto: &str| json!({"tipo": "retiro", "amount": monto, "reason": "Cambio"});
                Envio {
                    ruta: format!("/api/v1/cash-sessions/{}/movements", p.caja),
                    cuerpo: retiro("2000"),
                    otro: retiro("2500"),
                    total: "2000",
                }
            }
        }
    }
}

// --- m) y e) Repetir igual, y repetir con otro contenido ------------------------

async fn repetir_igual(op: Op) {
    let p = puesto(10).await;
    let envio = op.envio(&p).await;
    let antes = p.foto().await;
    let (primera, uno) = p.mandar(&envio.ruta, &envio.cuerpo, Some(CLAVE)).await;
    let tras_una = p.foto().await;
    let (segunda, dos) = p.mandar(&envio.ruta, &envio.cuerpo, Some(CLAVE)).await;
    let tras_dos = p.foto().await;
    println!(
        "MIDE m {op:?} igual: {primera} y {segunda}; la primera cambió [{}]; la repetida cambió [{}]",
        cambios(&antes, &tras_una),
        cambios(&tras_una, &tras_dos)
    );
    assert_ne!(antes, tras_una, "{op:?}: la primera tenía que anotar algo");
    assert_eq!(tras_una, tras_dos, "{op:?}: la repetida anotó de nuevo");
    assert_eq!(primera, StatusCode::CREATED, "{op:?}: {uno}");
    assert_eq!(segunda, StatusCode::OK, "{op:?}: {dos}");
    assert!(op.campo("id", &uno).is_string(), "{op:?} sin id: {uno}");
    assert_eq!(
        op.campo("id", &uno),
        op.campo("id", &dos),
        "{op:?}: otro id"
    );
    assert_eq!(op.campo("total", &uno), envio.total, "{op:?}: {uno}");
    assert_eq!(op.campo("total", &dos), envio.total, "{op:?}: {dos}");
}

async fn repetir_con_otro_contenido(op: Op) {
    let p = puesto(10).await;
    let envio = op.envio(&p).await;
    let (primera, uno) = p.mandar(&envio.ruta, &envio.cuerpo, Some(CLAVE)).await;
    let tras_una = p.foto().await;
    let (segunda, dos) = p.mandar(&envio.ruta, &envio.otro, Some(CLAVE)).await;
    let tras_dos = p.foto().await;
    println!(
        "MIDE m {op:?} con otro contenido: {primera} y {segunda} {}; details={}; la segunda cambió [{}]",
        codigo(&dos),
        dos["error"]["details"],
        cambios(&tras_una, &tras_dos)
    );
    assert_eq!(primera, StatusCode::CREATED, "{op:?}: {uno}");
    assert_eq!(tras_una, tras_dos, "{op:?}: la segunda anotó algo");
    exigir_clave_reusada(segunda, &dos, op.campo("id", &uno), envio.total);
}

fn exigir_clave_reusada(estado: StatusCode, cuerpo: &Value, id: &Value, total: &str) {
    assert_eq!(estado, StatusCode::CONFLICT, "{cuerpo}");
    assert_eq!(codigo(cuerpo), "IDEMPOTENCY_KEY_REUSED", "{cuerpo}");
    let detalle = &cuerpo["error"]["details"];
    assert!(id.is_string(), "la primera no trajo id");
    assert_eq!(&detalle["id"], id, "{cuerpo}");
    assert_eq!(detalle["total"], total, "como texto: {cuerpo}");
}

#[tokio::test]
async fn m_venta_repetida_igual() {
    repetir_igual(Op::Venta).await;
}

#[tokio::test]
#[ignore = "contesta CONFLICT, sin el id ni el total de lo grabado; lo arregla 20-2.20"]
async fn m_venta_con_otro_contenido() {
    repetir_con_otro_contenido(Op::Venta).await;
}

#[tokio::test]
#[ignore = "la venta repetida trae los movimientos de la primera; lo arregla 20-2.20"]
async fn m_venta_repetida_no_nombra_movimientos_nuevos() {
    let p = puesto(10).await;
    let (_, uno) = p.mandar("/api/v1/pos/sale", &p.venta(3), Some(CLAVE)).await;
    let (_, dos) = p.mandar("/api/v1/pos/sale", &p.venta(3), Some(CLAVE)).await;
    assert_eq!(uno["order"]["id"], dos["order"]["id"]);
    assert_eq!(dos["stock_movements"], json!([]), "{dos}");
    assert_eq!(dos["prescriptions"], json!([]), "{dos}");
}

#[tokio::test]
#[ignore = "la devolución no lee la clave; lo arregla 20-2.20"]
async fn m_devolucion_repetida_igual() {
    repetir_igual(Op::Devolucion).await;
}

#[tokio::test]
#[ignore = "la devolución no lee la clave; lo arregla 20-2.20"]
async fn m_devolucion_con_otro_contenido() {
    repetir_con_otro_contenido(Op::Devolucion).await;
}

#[tokio::test]
#[ignore = "el abono no lee la clave; lo arregla 20-2.30"]
async fn m_abono_repetido_igual() {
    repetir_igual(Op::Abono).await;
}

#[tokio::test]
#[ignore = "el abono no lee la clave; lo arregla 20-2.30"]
async fn m_abono_con_otro_contenido() {
    repetir_con_otro_contenido(Op::Abono).await;
}

#[tokio::test]
#[ignore = "el gasto no lee la clave; lo arregla 20-2.50"]
async fn m_gasto_repetido_igual() {
    repetir_igual(Op::Gasto).await;
}

#[tokio::test]
#[ignore = "el gasto no lee la clave; lo arregla 20-2.50"]
async fn m_gasto_con_otro_contenido() {
    repetir_con_otro_contenido(Op::Gasto).await;
}

#[tokio::test]
#[ignore = "el movimiento de caja no lee la clave; lo arregla 20-2.20"]
async fn m_movimiento_repetido_igual() {
    repetir_igual(Op::Movimiento).await;
}

#[tokio::test]
#[ignore = "el movimiento de caja no lee la clave; lo arregla 20-2.20"]
async fn m_movimiento_con_otro_contenido() {
    repetir_con_otro_contenido(Op::Movimiento).await;
}

// --- a), b) y l) La clave no vence ----------------------------------------------

/// Vende, deja pasar `horas`, vende otra cosa y reenvía la primera tres veces.
async fn reenviar_tras(caso: &str, horas: u32, con_limpieza: bool) {
    let p = puesto(50).await;
    let (_, uno) = p.mandar("/api/v1/pos/sale", &p.venta(3), Some(CLAVE)).await;
    p.envejecer(horas).await;
    if con_limpieza {
        p.limpieza_horaria().await;
    }
    p.dado("/api/v1/pos/sale", p.venta(1)).await;
    let antes = p.foto().await;
    let mut respuestas = Vec::new();
    for _ in 0..3 {
        respuestas.push(p.mandar("/api/v1/pos/sale", &p.venta(3), Some(CLAVE)).await);
    }
    let despues = p.foto().await;
    let estados: Vec<u16> = respuestas.iter().map(|(e, _)| e.as_u16()).collect();
    println!(
        "MIDE {caso}: tres reenvíos a las {horas} h contestaron {estados:?} y cambiaron [{}]",
        cambios(&antes, &despues)
    );
    assert_eq!(antes, despues, "los reenvíos anotaron otra venta");
    for (estado, cuerpo) in &respuestas {
        assert_eq!(*estado, StatusCode::OK, "{cuerpo}");
        assert_eq!(cuerpo["order"]["id"], uno["order"]["id"]);
    }
}

#[tokio::test]
#[ignore = "la clave vence a las 24 h; lo arregla 20-2.20"]
async fn a_reenvio_pasadas_24_horas() {
    reenviar_tras("a", 25, true).await;
}

#[tokio::test]
#[ignore = "la clave vencida y sin limpiar deja vender de nuevo en cada intento; lo arregla 20-2.20"]
async fn b_reenvio_con_la_clave_vencida_y_sin_limpiar() {
    reenviar_tras("b", 25, false).await;
}

#[tokio::test]
#[ignore = "la clave vence a las 24 h; lo arregla 20-2.20"]
async fn l_una_clave_de_hace_dos_dias_devuelve_la_misma_venta() {
    reenviar_tras("l", 48, true).await;
}

// --- c) Dos envíos a la vez -------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "la clave se busca antes del candado: los dos envíos venden; lo arregla 20-2.20"]
async fn c_dos_envios_a_la_vez_dejan_una_venta() {
    const RONDAS: usize = 50;
    let p = puesto(1000).await;
    let antes = p.foto().await;
    let mut estados = BTreeMap::<String, usize>::new();
    let (mut de_mas, mut ids_distintos) = (0, 0);
    for ronda in 0..RONDAS {
        let clave = format!("{ronda:032x}");
        let cuerpo = p.venta(3);
        let habia = p.contar("order").await;
        let ((e1, uno), (e2, dos)) = tokio::join!(
            p.mandar("/api/v1/pos/sale", &cuerpo, Some(&clave)),
            p.mandar("/api/v1/pos/sale", &cuerpo, Some(&clave)),
        );
        let mut par = [e1.as_u16(), e2.as_u16()];
        par.sort_unstable();
        *estados.entry(format!("{par:?}")).or_default() += 1;
        if p.contar("order").await != habia + 1 {
            de_mas += 1;
        }
        if !uno["order"]["id"].is_string() || uno["order"]["id"] != dos["order"]["id"] {
            ids_distintos += 1;
        }
    }
    let despues = p.foto().await;
    println!(
        "MIDE c: {RONDAS} rondas; {de_mas} no dejaron una venta exacta; {ids_distintos} sin el mismo id; estados {estados:?}; cambió [{}]",
        cambios(&antes, &despues)
    );
    assert_eq!(de_mas, 0, "rondas que no dejaron exactamente una venta");
    assert_eq!(ids_distintos, 0, "rondas en que los dos no vieron la misma");
    assert_eq!(
        estados,
        BTreeMap::from([("[200, 201]".to_string(), RONDAS)])
    );
    assert_eq!(despues["stock"], (1000 - 3 * RONDAS).to_string());
}

// --- d) y h) Algo falla dentro de la transacción ------------------------------------

#[tokio::test]
async fn d_si_no_se_puede_anotar_la_deuda_no_queda_la_venta() {
    let p = puesto(10).await;
    p.sql(
        "DEFINE EVENT falla_de_prueba ON customer_ledger WHEN $event = 'CREATE' \
         THEN { THROW 'falla a propósito' }",
    )
    .await;
    let antes = p.foto().await;
    let (estado, cuerpo) = p.mandar("/api/v1/pos/sale", &p.fiado(3), Some(CLAVE)).await;
    let despues = p.foto().await;
    let claves = p.contar("idempotency_key").await;
    println!(
        "MIDE d: {estado} {}; quedaron {claves} claves; cambió [{}]",
        codigo(&cuerpo),
        cambios(&antes, &despues)
    );
    assert_eq!(antes, despues, "quedó algo de una venta que falló");
    assert_eq!(claves, 0, "quedó la clave de una venta que falló");
    assert!(!estado.is_success(), "dijo que vendió: {cuerpo}");

    p.sql("REMOVE EVENT falla_de_prueba ON customer_ledger")
        .await;
    let (estado, cuerpo) = p.mandar("/api/v1/pos/sale", &p.fiado(3), Some(CLAVE)).await;
    assert_eq!(estado, StatusCode::CREATED, "el reintento: {cuerpo}");
    assert_eq!(p.foto().await["deuda"], "2970");
}

#[tokio::test]
async fn h_un_error_de_verdad_no_se_disfraza_de_choque() {
    let p = puesto(10).await;
    p.sql(
        "DEFINE EVENT falla_de_prueba ON order_item WHEN $event = 'CREATE' \
         THEN { THROW 'falla a propósito' }",
    )
    .await;
    let antes = p.foto().await;
    let inicio = Instant::now();
    let (estado, cuerpo) = p.mandar("/api/v1/pos/sale", &p.venta(3), Some(CLAVE)).await;
    let demora = inicio.elapsed();
    let despues = p.foto().await;
    println!(
        "MIDE h: {estado} {} en {} ms; cambió [{}]",
        codigo(&cuerpo),
        demora.as_millis(),
        cambios(&antes, &despues)
    );
    assert_eq!(antes, despues, "quedó algo de una venta que falló");
    assert_eq!(estado, StatusCode::INTERNAL_SERVER_ERROR, "{cuerpo}");
}

// --- f) y g) Claves viejas y claves de otra operación --------------------------------

#[tokio::test]
#[ignore = "una clave vieja vencida no se mira y se vende de nuevo; lo arregla 20-2.20"]
async fn f_una_fila_vieja_vencida_devuelve_la_venta_que_nombra() {
    let p = puesto(10).await;
    let venta = p.dado("/api/v1/pos/sale", p.venta(3)).await;
    p.base
        .db
        .query(
            "CREATE idempotency_key SET tenant = $negocio, key = $clave, response_json = $respuesta, \
             status_code = 200, created_at = time::now() - 48h, expires_at = time::now() - 24h",
        )
        .bind(("negocio", p.negocio.clone()))
        .bind(("clave", CLAVE.to_string()))
        .bind(("respuesta", venta.to_string()))
        .await
        .expect("fila vieja")
        .check()
        .expect("fila vieja");
    let antes = p.foto().await;
    let (estado, cuerpo) = p.mandar("/api/v1/pos/sale", &p.venta(3), Some(CLAVE)).await;
    let despues = p.foto().await;
    println!(
        "MIDE f: {estado} {}; cambió [{}]",
        codigo(&cuerpo),
        cambios(&antes, &despues)
    );
    assert_eq!(antes, despues, "vendió de nuevo");
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["order"]["id"], venta["order"]["id"]);
}

#[tokio::test]
#[ignore = "el abono no lee la clave; lo arregla 20-2.30"]
async fn g_la_clave_de_una_venta_no_calza_con_un_abono() {
    let p = puesto(10).await;
    let ruta = format!("/api/v1/customers/{}/abono", p.rosa);
    let abono = json!({"amount": "1000"});
    let (e1, venta) = p.mandar("/api/v1/pos/sale", &p.fiado(3), Some(CLAVE)).await;
    let (e2, uno) = p.mandar(&ruta, &abono, Some(CLAVE)).await;
    let tras_las_dos = p.foto().await;
    let (e3, venta_otra_vez) = p.mandar("/api/v1/pos/sale", &p.fiado(3), Some(CLAVE)).await;
    let (e4, dos) = p.mandar(&ruta, &abono, Some(CLAVE)).await;
    let al_final = p.foto().await;
    println!(
        "MIDE g: venta {e1}, abono {e2}, venta repetida {e3}, abono repetido {e4}; las repetidas cambiaron [{}]",
        cambios(&tras_las_dos, &al_final)
    );
    assert_eq!(
        (e1, e2),
        (StatusCode::CREATED, StatusCode::CREATED),
        "{uno}"
    );
    assert_eq!((e3, e4), (StatusCode::OK, StatusCode::OK), "{dos}");
    assert_eq!(tras_las_dos["deuda"], "1970");
    assert_eq!(tras_las_dos, al_final, "una repetida anotó de nuevo");
    assert_eq!(venta["order"]["id"], venta_otra_vez["order"]["id"]);
    assert_eq!(uno["id"], dos["id"]);
}

// --- i) y k) El cliente cuelga a mitad del envío --------------------------------------

/// Corta el primer envío a los `corte` ms, soltándolo como lo suelta el servidor
/// cuando el teléfono se desconecta, y manda `segundo` de inmediato.
async fn cortar_y_reenviar(caso: &str, segundo: impl Fn(&Puesto) -> Value) -> Cortes {
    const RONDAS: u64 = 50;
    let p = puesto(1000).await;
    let antes = p.foto().await;
    let mut cortes = Cortes::default();
    for ronda in 0..RONDAS {
        let clave = format!("{ronda:032x}");
        let primero = p.venta(3);
        let envio = p.mandar("/api/v1/pos/sale", &primero, Some(&clave));
        if tokio::time::timeout(Duration::from_millis(ronda * 3), envio)
            .await
            .is_err()
        {
            cortes.cortados += 1;
        }
        let (estado, cuerpo) = p
            .mandar("/api/v1/pos/sale", &segundo(&p), Some(&clave))
            .await;
        *cortes
            .respuestas
            .entry(format!("{} {}", estado.as_u16(), codigo(&cuerpo)))
            .or_default() += 1;
    }
    // Lo que siguió corriendo después del corte también cuenta.
    tokio::time::sleep(Duration::from_millis(500)).await;
    let despues = p.foto().await;
    cortes.ventas = p.contar("order").await;
    cortes.rondas = RONDAS as usize;
    println!(
        "MIDE {caso}: {RONDAS} rondas, {} cortadas a medias; quedaron {} ventas; respuestas {:?}; cambió [{}]",
        cortes.cortados,
        cortes.ventas,
        cortes.respuestas,
        cambios(&antes, &despues)
    );
    cortes
}

#[derive(Default)]
struct Cortes {
    rondas: usize,
    cortados: usize,
    ventas: usize,
    respuestas: BTreeMap<String, usize>,
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "si el cliente cuelga, la venta sigue sin clave y el reenvío vende otra vez; lo arregla 20-2.20"]
async fn i_colgar_a_mitad_y_reenviar_deja_una_venta() {
    let c = cortar_y_reenviar("i", |p| p.venta(3)).await;
    assert!(c.cortados > 1, "ningún envío se cortó a medias");
    assert_eq!(c.ventas, c.rondas, "una venta por ronda");
    for respuesta in c.respuestas.keys() {
        assert!(
            ["200 sin código", "201 sin código"].contains(&respuesta.as_str()),
            "respuesta inesperada: {respuesta}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "tras un corte, corregir con la misma clave deja dos ventas; lo arregla 20-2.20"]
async fn k_corregir_tras_un_corte_deja_una_venta() {
    let c = cortar_y_reenviar("k", |p| p.venta(4)).await;
    assert!(c.cortados > 1, "ningún envío se cortó a medias");
    assert_eq!(c.ventas, c.rondas, "una venta por ronda");
    for respuesta in c.respuestas.keys() {
        assert!(
            ["201 sin código", "409 IDEMPOTENCY_KEY_REUSED"].contains(&respuesta.as_str()),
            "respuesta inesperada: {respuesta}"
        );
    }
}

// --- j) El agente ------------------------------------------------------------------------

const FRASES: [&str; 4] = [
    "vendí 3 kg de tomates a $990",
    "anota 1 tomates fiado a Rosa",
    "registra un abono de 1000 de rosa",
    "registra un gasto de 5000 en arriendo",
];

async fn confirmar(p: &Puesto, token: &str) -> (StatusCode, Value) {
    p.mandar("/api/v1/assist/act", &json!({"confirm_token": token}), None)
        .await
}

async fn confirmar_dos_veces(caso: &str, frase: &str, vida_en_segundos: i64) -> Result<(), String> {
    let p = puesto(20).await;
    p.dado("/api/v1/pos/sale", p.fiado(3)).await;
    let armada = assist::build(&p.base.db, &p.negocio, assist::parse_action(frase))
        .await
        .expect("armar la propuesta");
    let assist::BuildOutcome::Ready(accion) = armada else {
        panic!("«{frase}» no llegó a propuesta");
    };
    let moneda = domain::settings::currency(&p.base.db, &p.negocio)
        .await
        .expect("moneda");
    let propuesta = assist::store().propose_with_ttl(
        accion,
        &p.negocio,
        &assist::Money::from(moneda),
        vida_en_segundos,
    );
    let antes = p.foto().await;
    let (e1, uno) = confirmar(&p, &propuesta.confirm_token).await;
    let tras_una = p.foto().await;
    if vida_en_segundos < 60 {
        tokio::time::sleep(Duration::from_secs(vida_en_segundos as u64 + 1)).await;
    }
    let (e2, dos) = confirmar(&p, &propuesta.confirm_token).await;
    let tras_dos = p.foto().await;
    println!(
        "MIDE j {caso} «{frase}»: {e1} y {e2} {}; la primera cambió [{}]; la repetida cambió [{}]",
        codigo(&dos),
        cambios(&antes, &tras_una),
        cambios(&tras_una, &tras_dos)
    );
    assert_eq!(e1, StatusCode::OK, "la primera confirmación: {uno}");
    assert_ne!(antes, tras_una, "la primera tenía que anotar algo");
    assert!(uno["data"]["id"].is_string(), "sin id: {uno}");
    if e2 != StatusCode::OK || uno["data"]["id"] != dos["data"]["id"] || tras_una != tras_dos {
        return Err(format!("{caso} «{frase}»: {e2} {dos}"));
    }
    Ok(())
}

#[tokio::test]
#[ignore = "el token se gasta al empezar y repetirlo da 400; lo arregla 20-2.10"]
async fn j_confirmar_dos_veces_al_agente_anota_una() {
    let mut malas = Vec::new();
    for frase in FRASES {
        for (caso, vida) in [("token usado", 180), ("token vencido", 2)] {
            malas.extend(confirmar_dos_veces(caso, frase, vida).await.err());
        }
    }
    assert!(malas.is_empty(), "{}", malas.join("\n"));
}

// --- n) y o) Entre un envío y el otro cambia el puesto --------------------------------------

#[tokio::test]
#[ignore = "contesta CONFLICT, sin el id ni el total de lo grabado; lo arregla 20-2.20"]
async fn n_corregir_una_rechazada_y_que_vuelva_la_original() {
    let p = puesto(2).await;
    let ruta = "/api/v1/pos/sale";
    let (rechazada, r) = p.mandar(ruta, &p.venta(3), Some(CLAVE)).await;
    assert_eq!(rechazada, StatusCode::UNPROCESSABLE_ENTITY, "{r}");
    assert_eq!(codigo(&r), "INSUFFICIENT_STOCK");
    let (corregida, c) = p.mandar(ruta, &p.venta(2), Some(CLAVE)).await;
    assert_eq!(corregida, StatusCode::CREATED, "{c}");
    p.dado(
        "/api/v1/stock-movements/adjust",
        json!({"product": p.tomates, "set": 10, "reason": "ajuste"}),
    )
    .await;
    let antes = p.foto().await;
    let (original, o) = p.mandar(ruta, &p.venta(3), Some(CLAVE)).await;
    let despues = p.foto().await;
    println!(
        "MIDE n: {rechazada}, {corregida}, {original} {}; hay {} venta; la original cambió [{}]",
        codigo(&o),
        despues["order"],
        cambios(&antes, &despues)
    );
    assert_eq!(antes, despues, "la original anotó otra venta");
    assert_eq!(despues["order"], "1");
    exigir_clave_reusada(original, &o, &c["order"]["id"], "1980");
}

/// Manda, cambia el puesto con `entremedio` y repite: 200, el mismo id y nada nuevo.
async fn repetir_tras_un_cambio(
    op: Op,
    p: &Puesto,
    ruta: &str,
    cuerpo: &Value,
    uno: (StatusCode, Value),
) {
    let antes = p.foto().await;
    let (estado, dos) = p.mandar(ruta, cuerpo, Some(CLAVE)).await;
    let despues = p.foto().await;
    println!(
        "MIDE o {op:?}: {} y {estado} {}; la repetida cambió [{}]",
        uno.0,
        codigo(&dos),
        cambios(&antes, &despues)
    );
    assert!(uno.0.is_success(), "la primera: {}", uno.1);
    assert_eq!(antes, despues, "{op:?}: la repetida anotó de nuevo");
    assert_eq!(estado, StatusCode::OK, "{op:?}: {dos}");
    assert_eq!(
        op.campo("id", &uno.1),
        op.campo("id", &dos),
        "{op:?}: otro id"
    );
}

#[tokio::test]
async fn o_repetir_la_venta_sin_stock_o_con_el_producto_desactivado() {
    let p = puesto(3).await;
    let ruta = "/api/v1/pos/sale";
    let uno = p.mandar(ruta, &p.venta(3), Some(CLAVE)).await;
    assert_eq!(p.foto().await["stock"], "0");
    repetir_tras_un_cambio(Op::Venta, &p, ruta, &p.venta(3), uno).await;

    let p = puesto(10).await;
    let uno = p.mandar(ruta, &p.venta(3), Some(CLAVE)).await;
    p.sql(&format!("UPDATE {} SET active = false", p.tomates))
        .await;
    repetir_tras_un_cambio(Op::Venta, &p, ruta, &p.venta(3), uno).await;
}

#[tokio::test]
#[ignore = "el abono no lee la clave: al repetir dice que no hay deuda; lo arregla 20-2.30"]
async fn o_repetir_el_abono_que_dejo_la_deuda_en_cero() {
    let p = puesto(10).await;
    p.dado("/api/v1/pos/sale", p.fiado(3)).await;
    let ruta = format!("/api/v1/customers/{}/abono", p.rosa);
    let todo = json!({"amount": "2970", "cash_session": p.caja});
    let uno = p.mandar(&ruta, &todo, Some(CLAVE)).await;
    assert_eq!(p.foto().await["deuda"], "0");
    repetir_tras_un_cambio(Op::Abono, &p, &ruta, &todo, uno).await;
}

async fn repetir_con_la_caja_cerrada(op: Op) {
    let p = puesto(10).await;
    let envio = op.envio(&p).await;
    let uno = p.mandar(&envio.ruta, &envio.cuerpo, Some(CLAVE)).await;
    p.dado(
        &format!("/api/v1/cash-sessions/{}/close", p.caja),
        json!({"closing_cash_counted": p.foto().await["caja"]}),
    )
    .await;
    repetir_tras_un_cambio(op, &p, &envio.ruta, &envio.cuerpo, uno).await;
}

#[tokio::test]
#[ignore = "el gasto no lee la clave: al repetir dice que la caja está cerrada; lo arregla 20-2.50"]
async fn o_repetir_el_gasto_con_la_caja_cerrada() {
    repetir_con_la_caja_cerrada(Op::Gasto).await;
}

#[tokio::test]
#[ignore = "el movimiento no lee la clave: al repetir dice que la caja está cerrada; lo arregla 20-2.20"]
async fn o_repetir_el_movimiento_con_la_caja_cerrada() {
    repetir_con_la_caja_cerrada(Op::Movimiento).await;
}

#[tokio::test]
#[ignore = "la devolución no lee la clave: al repetir dice que excede lo vendido; lo arregla 20-2.20"]
async fn o_repetir_la_devolucion_que_ya_devolvio_todo() {
    let p = puesto(10).await;
    let venta = p.dado("/api/v1/pos/sale", p.venta(3)).await;
    let ruta = "/api/v1/pos/returns";
    let todo = p.devolucion(&venta["order"]["id"], 3, Some("efectivo"));
    let uno = p.mandar(ruta, &todo, Some(CLAVE)).await;
    repetir_tras_un_cambio(Op::Devolucion, &p, ruta, &todo, uno).await;
}

// --- p) Los cuerpos que mandan hoy los clientes ----------------------------------------------

#[tokio::test]
async fn p_los_cuerpos_de_hoy_se_graban_y_se_repiten() {
    let p = puesto(100).await;
    let texto = CUERPOS
        .replace("{{producto}}", &p.tomates)
        .replace("{{clienta}}", &p.rosa);
    let archivo: Value = serde_json::from_str(&texto).expect("cuerpos_de_venta.json");
    let ventas = archivo["ventas"].as_array().expect("ventas");
    for v in ventas {
        let quien = v["cliente"].as_str().expect("cliente");
        let clave = v["clave"].as_str();
        let (e1, uno) = p.mandar("/api/v1/pos/sale", &v["cuerpo"], clave).await;
        let tras_una = p.foto().await;
        let (e2, dos) = p.mandar("/api/v1/pos/sale", &v["cuerpo"], clave).await;
        let tras_dos = p.foto().await;
        println!(
            "MIDE p {quien}: {e1} y {e2}; la repetida cambió [{}]",
            cambios(&tras_una, &tras_dos)
        );
        assert_eq!(e1, StatusCode::CREATED, "{quien}: {uno}");
        assert_eq!(e2, StatusCode::OK, "{quien}: {dos}");
        assert_eq!(uno["order"]["id"], dos["order"]["id"], "{quien}");
        assert_eq!(tras_una, tras_dos, "{quien}: se anotó dos veces");
    }
    assert_eq!(p.contar("order").await, ventas.len());
}

// --- q) y r) Repetir lo devuelto, y un pedido que siempre va a fallar ---------------------------

#[tokio::test]
#[ignore = "la repetida devuelve la respuesta guardada, con status paid; lo arregla 20-2.20"]
async fn q_repetir_una_venta_ya_devuelta_dice_que_se_devolvio() {
    for (forma, metodo) in [("efectivo", Some("efectivo")), ("fiado", None)] {
        let p = puesto(10).await;
        let cuerpo = if forma == "fiado" {
            p.fiado(3)
        } else {
            p.venta(3)
        };
        let (e1, uno) = p.mandar("/api/v1/pos/sale", &cuerpo, Some(CLAVE)).await;
        assert_eq!(e1, StatusCode::CREATED, "{uno}");
        p.dado(
            "/api/v1/pos/returns",
            p.devolucion(&uno["order"]["id"], 3, metodo),
        )
        .await;
        let antes = p.foto().await;
        let (e2, dos) = p.mandar("/api/v1/pos/sale", &cuerpo, Some(CLAVE)).await;
        let despues = p.foto().await;
        println!(
            "MIDE q {forma}: {e2} con status {}; la repetida cambió [{}]",
            dos["order"]["status"],
            cambios(&antes, &despues)
        );
        assert_eq!(antes, despues, "{forma}: la repetida movió algo");
        assert_eq!(e2, StatusCode::OK, "{forma}: {dos}");
        assert_eq!(uno["order"]["id"], dos["order"]["id"], "{forma}");
        assert_eq!(dos["order"]["status"], "refunded", "{forma}: {dos}");
    }
}

#[tokio::test]
async fn r_un_producto_sin_nombre_se_rechaza_con_su_codigo() {
    let p = puesto(10).await;
    let mut cuerpo = p.venta(3);
    cuerpo["items"][0]["product_name"] = json!("");
    let antes = p.foto().await;
    let inicio = Instant::now();
    let (estado, respuesta) = p.mandar("/api/v1/pos/sale", &cuerpo, Some(CLAVE)).await;
    let demora = inicio.elapsed();
    let despues = p.foto().await;
    println!(
        "MIDE r: {estado} {} en {} ms; cambió [{}]",
        codigo(&respuesta),
        demora.as_millis(),
        cambios(&antes, &despues)
    );
    assert_eq!(antes, despues, "quedó algo de una venta rechazada");
    assert_eq!(estado, StatusCode::BAD_REQUEST, "{respuesta}");
    assert_eq!(codigo(&respuesta), "INVALID_INPUT");
}

// --- La tabla que leen los clientes -----------------------------------------------------------

#[test]
fn la_tabla_de_casos_se_puede_leer_y_no_se_contradice() {
    let tabla: Value = serde_json::from_str(CASOS).expect("repeticion-casos.json");
    let acciones = tabla["acciones"].as_object().expect("acciones");
    let operaciones = tabla["operaciones"].as_array().expect("operaciones");
    let mut vistos = BTreeMap::<String, String>::new();
    for caso in tabla["casos"].as_array().expect("casos") {
        let nombre = caso["caso"].as_str().expect("nombre");
        let accion = caso["accion"].as_str().expect("acción");
        assert!(acciones.contains_key(accion), "{nombre}: acción {accion}");
        assert_eq!(
            caso["cuerpo"]["error"]["code"], caso["codigo"],
            "{nombre}: el código no es el del cuerpo"
        );
        let operacion = operaciones.iter().find(|o| o["op"] == caso["operacion"]);
        assert!(
            operacion.is_some() || caso["operacion"] == "*",
            "{nombre}: operación desconocida"
        );
        if accion == "soltar" {
            let puntero = operacion.expect("operación")["id"].as_str().expect("id");
            let id = caso["cuerpo"].pointer(puntero);
            assert!(id.is_some_and(Value::is_string), "{nombre}: sin id");
        }
        let entrada = format!(
            "{} {} {} {}",
            caso["operacion"], caso["anunciada"], caso["estado"], caso["cuerpo"]
        );
        if let Some(otra) = vistos.insert(entrada, accion.to_string()) {
            assert_eq!(otra, accion, "{nombre}: la misma respuesta pide dos cosas");
        }
    }
}
