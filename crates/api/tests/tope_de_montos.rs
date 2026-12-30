//! Tope de montos: un monto o una cantidad fuera de rango se rechaza con 400 y
//! no deja nada escrito, en venta, devolución, venta histórica y caja.

mod e2e_common;

use axum::{http::StatusCode, Router};
use e2e_common::*;
use serde_json::{json, Value};
use surrealdb::sql::Thing;

const MONTO_DE_28_CIFRAS: &str = "9999999999999999999999999999";
const MENSAJE: &str = "Ese monto es demasiado grande. Revísalo.";

struct Puesto {
    app: Router,
    token: String,
    tenant: Thing,
    producto: String,
    tdb: TestDb,
}

impl Puesto {
    async fn abrir(slug: &str) -> Self {
        let tdb = spawn_db().await;
        let (tid, uid, roles) =
            seed_tenant_admin(&tdb.db, slug, &format!("admin@{slug}.test")).await;
        let tenant = tid_thing(&tid);
        let producto = seed_product(&tdb.db, &tenant, "Tomate", "2000", "1000", 5000, None).await;
        tdb.db
            .query("UPDATE product SET external_id = 'TOMATE' WHERE tenant = $t")
            .bind(("t", tenant.clone()))
            .await
            .unwrap()
            .check()
            .unwrap();
        Self {
            app: api::build_router(state_free(tdb.db.clone())),
            token: token_for(&uid, &tid, roles),
            tenant,
            producto,
            tdb,
        }
    }

    async fn post(&self, uri: &str, body: Value) -> (StatusCode, Value) {
        req_json(&self.app, "POST", uri, Some(&self.token), Some(body), &[]).await
    }

    async fn get(&self, uri: &str) -> Value {
        let (st, body) = req_json(&self.app, "GET", uri, Some(&self.token), None, &[]).await;
        assert_eq!(st, StatusCode::OK, "GET {uri}: {body}");
        body
    }

    async fn cuantos(&self, uri: &str) -> usize {
        self.get(uri).await.as_array().expect("lista").len()
    }

    fn venta(&self, precio: &str, cantidad: i64) -> Value {
        json!({
            "items": [{
                "product": self.producto,
                "product_name": "Tomate",
                "quantity": cantidad,
                "unit_price": precio
            }],
            "payment_method": "pos_cash"
        })
    }

    fn devolucion(&self, precio: &str, cantidad: i64) -> Value {
        json!({
            "tipo": "venta",
            "motivo": "cliente devuelve",
            "items": [{
                "product": self.producto,
                "product_name": "Tomate",
                "quantity": cantidad,
                "unit_price": precio,
                "restock": false
            }]
        })
    }

    async fn vende_normal(&self) {
        let (st, body) = self.post("/api/v1/pos/sale", self.venta("2000", 1)).await;
        assert_eq!(st, StatusCode::CREATED, "venta normal: {body}");
    }

    async fn abrir_caja(&self) -> String {
        let (st, body) = self
            .post(
                "/api/v1/cash-sessions",
                json!({"register_name": "Caja 1", "opening_cash": "10000"}),
            )
            .await;
        assert_eq!(st, StatusCode::CREATED, "abrir caja: {body}");
        body["id"].as_str().expect("id de la caja").to_string()
    }
}

fn assert_tope(respuesta: (StatusCode, Value)) {
    let (st, body) = respuesta;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "INVALID_INPUT", "{body}");
    let mensaje = body["error"]["message"].as_str().unwrap_or_default();
    assert!(mensaje.contains(MENSAJE), "{body}");
}

#[tokio::test]
async fn venta_con_precio_fuera_de_rango_se_rechaza_y_se_sigue_vendiendo() {
    let p = Puesto::abrir("tope-venta").await;
    assert_tope(
        p.post("/api/v1/pos/sale", p.venta(MONTO_DE_28_CIFRAS, 1000))
            .await,
    );
    assert_eq!(p.cuantos("/api/v1/orders").await, 0);
    p.vende_normal().await;
    assert_eq!(p.cuantos("/api/v1/orders").await, 1);
}

#[tokio::test]
async fn venta_con_cantidad_o_descuento_fuera_de_rango_se_rechaza() {
    let p = Puesto::abrir("tope-cantidad").await;
    assert_tope(p.post("/api/v1/pos/sale", p.venta("1", i64::MAX)).await);
    for descuento in [
        MONTO_DE_28_CIFRAS.to_string(),
        format!("-{MONTO_DE_28_CIFRAS}"),
    ] {
        let mut venta = p.venta("2000", 1);
        venta["discount"] = json!(descuento);
        assert_tope(p.post("/api/v1/pos/sale", venta).await);
    }
    assert_eq!(p.cuantos("/api/v1/orders").await, 0);
}

#[tokio::test]
async fn devolucion_fuera_de_rango_se_rechaza_y_se_sigue_devolviendo() {
    let p = Puesto::abrir("tope-devolucion").await;
    let uri = "/api/v1/pos/returns";
    assert_tope(p.post(uri, p.devolucion(MONTO_DE_28_CIFRAS, 1000)).await);
    assert_tope(p.post(uri, p.devolucion("1", i64::MAX)).await);
    assert_eq!(p.cuantos("/api/v1/returns").await, 0);

    let (st, body) = p.post(uri, p.devolucion("2000", 1)).await;
    assert_eq!(st, StatusCode::CREATED, "devolución normal: {body}");
}

/// La importación contesta 200 con un error por orden: una orden mala no bota
/// las demás del lote.
#[tokio::test]
async fn venta_historica_fuera_de_rango_queda_como_error_y_el_lote_sigue() {
    let p = Puesto::abrir("tope-historica").await;
    let orden = |precio: &str, cantidad: i64| {
        json!({
            "created_at": "2026-01-15T12:00:00Z",
            "items": [{"external_id": "TOMATE", "quantity": cantidad, "unit_price": precio}]
        })
    };
    let mut total_enorme = orden("2000", 1);
    total_enorme["total"] = json!(format!("-{MONTO_DE_28_CIFRAS}"));
    let (st, body) = p
        .post(
            "/api/v1/admin/import-historic-orders",
            json!({"orders": [
                orden(MONTO_DE_28_CIFRAS, 1000),
                orden("1", i64::MAX),
                total_enorme,
                orden("2000", 1),
            ]}),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(body["created"], 1, "{body}");
    let errores = body["errors"].as_array().expect("errors");
    assert_eq!(errores.len(), 3, "{body}");
    for (idx, error) in errores.iter().enumerate() {
        assert_eq!(error["idx"], idx, "{body}");
        assert!(
            error["message"].as_str().unwrap().contains(MENSAJE),
            "{body}"
        );
    }
    assert_eq!(p.cuantos("/api/v1/orders").await, 1);
}

#[tokio::test]
async fn pago_mixto_fuera_de_rango_se_rechaza() {
    let p = Puesto::abrir("tope-mixto").await;
    for (efectivo, tarjeta) in [
        (MONTO_DE_28_CIFRAS, MONTO_DE_28_CIFRAS),
        (MONTO_DE_28_CIFRAS, "0"),
        ("0", MONTO_DE_28_CIFRAS),
    ] {
        let mut venta = p.venta("2000", 1);
        venta["payment_method"] = json!("pos_mixed");
        venta["cash_amount"] = json!(efectivo);
        venta["card_amount"] = json!(tarjeta);
        assert_tope(p.post("/api/v1/pos/sale", venta).await);
    }
    assert_eq!(p.cuantos("/api/v1/orders").await, 0);
}

#[tokio::test]
async fn caja_no_abre_con_un_monto_fuera_de_rango() {
    let p = Puesto::abrir("tope-apertura").await;
    assert_tope(
        p.post(
            "/api/v1/cash-sessions",
            json!({"register_name": "Caja 1", "opening_cash": MONTO_DE_28_CIFRAS}),
        )
        .await,
    );
    assert_eq!(p.cuantos("/api/v1/cash-sessions").await, 0);
    p.abrir_caja().await;
}

#[tokio::test]
async fn movimiento_y_cierre_fuera_de_rango_dejan_la_caja_como_estaba() {
    let p = Puesto::abrir("tope-caja").await;
    let caja = p.abrir_caja().await;
    let uri = format!("/api/v1/cash-sessions/{caja}");
    let arqueo = format!("{uri}/arqueo");
    let antes = p.get(&arqueo).await;

    for tipo in ["ingreso", "retiro"] {
        assert_tope(
            p.post(
                &format!("{uri}/movements"),
                json!({"tipo": tipo, "amount": MONTO_DE_28_CIFRAS, "reason": "sencillo"}),
            )
            .await,
        );
    }
    assert_tope(
        p.post(
            &format!("{uri}/close"),
            json!({"closing_cash_counted": MONTO_DE_28_CIFRAS}),
        )
        .await,
    );

    assert_eq!(p.cuantos(&format!("{uri}/movements")).await, 0);
    assert_eq!(p.get(&arqueo).await, antes);
    let (st, body) = p
        .post(
            &format!("{uri}/close"),
            json!({"closing_cash_counted": "10000"}),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "cierre normal: {body}");
}

#[tokio::test]
async fn linea_sin_nombre_se_rechaza_y_con_espacios_pasa() {
    let p = Puesto::abrir("tope-nombre").await;
    let mut venta = p.venta("2000", 1);
    venta["items"][0]["product_name"] = json!("");
    let (st, body) = p.post("/api/v1/pos/sale", venta.clone()).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "INVALID_INPUT", "{body}");
    assert_eq!(p.cuantos("/api/v1/orders").await, 0);

    venta["items"][0]["product_name"] = json!("  ");
    let (st, body) = p.post("/api/v1/pos/sale", venta).await;
    assert_eq!(st, StatusCode::CREATED, "nombre con espacios: {body}");
}

#[tokio::test]
async fn venta_grande_dentro_del_tope_se_vende() {
    let p = Puesto::abrir("tope-guardia").await;
    let (st, body) = p.post("/api/v1/pos/sale", p.venta("999999999", 1000)).await;
    assert_eq!(st, StatusCode::CREATED, "{body}");
    assert_eq!(body["order"]["total"], "999999999000");
}

/// Un teléfono que reenvía una venta ya guardada recibe la misma respuesta,
/// aunque esa venta se haya hecho antes de que existiera el tope.
#[tokio::test]
async fn reenvio_de_una_venta_guardada_antes_del_tope_contesta_lo_guardado() {
    let p = Puesto::abrir("tope-reenvio").await;
    let venta = p.venta(MONTO_DE_28_CIFRAS, 1);
    let huella =
        domain::sales::repo::body_fingerprint(&serde_json::from_value(venta.clone()).unwrap())
            .unwrap();
    domain::sales::repo::store_idempotency(
        &p.tdb.db,
        &p.tenant,
        "venta-vieja",
        &huella,
        r#"{"guardada":true}"#,
        200,
    )
    .await
    .unwrap();

    let (st, body) = req_json(
        &p.app,
        "POST",
        "/api/v1/pos/sale",
        Some(&p.token),
        Some(venta),
        &[("Idempotency-Key", "venta-vieja")],
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(body["guardada"], true);
}
