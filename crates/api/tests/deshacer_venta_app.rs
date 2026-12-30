//! Deshacer una venta desde la app, contra el servidor real con todas sus
//! migraciones.
//!
//! El cuerpo de cada devolución no se escribe acá: son los mismos archivos de
//! `client-android/app/src/test/resources/contrato/` contra los que
//! `VentasApiTest` compara lo que sale del teléfono. Si la app cambia lo que
//! manda, se cae una de las dos pruebas.

mod e2e_common;

use std::sync::Arc;

use axum::{http::StatusCode, Router};
use domain::money::Decimal;
use e2e_common::*;
use serde_json::{json, Value};
use surrealdb::sql::Thing;

const EFECTIVO: &str =
    include_str!("../../../client-android/app/src/test/resources/contrato/deshacer-efectivo.json");
const TRANSFERENCIA: &str = include_str!(
    "../../../client-android/app/src/test/resources/contrato/deshacer-transferencia.json"
);
const FIADO: &str =
    include_str!("../../../client-android/app/src/test/resources/contrato/deshacer-fiado.json");
const VENTA_SUELTA: &str = include_str!(
    "../../../client-android/app/src/test/resources/contrato/deshacer-venta-suelta.json"
);

/// Con cuánta plata y con cuántos tomates parte el puesto en cada caso.
const SENCILLO: &str = "10000";
const TOMATES: i64 = 20;

/// Un puesto recién creado, con su base propia.
struct Puesto {
    tdb: TestDb,
    app: Router,
    token: String,
    tenant: Thing,
    user: Thing,
}

/// Lo que una devolución puede mover: existencias, plata de la caja y venta.
#[derive(Debug, PartialEq)]
struct Foto {
    existencias: i64,
    caja: Option<Decimal>,
    estado: String,
    devuelto: Decimal,
}

impl Puesto {
    async fn nuevo(slug: &str) -> Self {
        let tdb = spawn_db().await;
        let (tid, uid, roles) =
            seed_tenant_admin(&tdb.db, slug, &format!("admin@{slug}.example")).await;
        let token = token_for(&uid, &tid, roles);
        let app = api::build_router(state_free(Arc::clone(&tdb.db)));
        Self {
            app,
            token,
            tenant: tid_thing(&tid),
            user: surrealdb::sql::thing(&uid).expect("usuario"),
            tdb,
        }
    }

    async fn abre_caja(&self) -> String {
        seed_cash_session(&self.tdb.db, &self.tenant, &self.user, "Puesto", SENCILLO).await
    }

    async fn tomate(&self) -> String {
        seed_product(
            &self.tdb.db,
            &self.tenant,
            "Tomate",
            "1500",
            "800",
            TOMATES,
            None,
        )
        .await
    }

    async fn post(&self, uri: &str, cuerpo: Value) -> (StatusCode, Value) {
        req_json(&self.app, "POST", uri, Some(&self.token), Some(cuerpo), &[]).await
    }

    async fn get(&self, uri: &str) -> Value {
        let (st, v) = req_json(&self.app, "GET", uri, Some(&self.token), None, &[]).await;
        assert_eq!(st, StatusCode::OK, "GET {uri}: {v}");
        v
    }

    /// Vende la línea del contrato por el mismo endpoint que usa la app y
    /// devuelve el id de la venta.
    async fn vende(&self, contrato: &str, producto: &str, pago: Value) -> String {
        let linea = &serde_json::from_str::<Value>(contrato).expect("contrato")["items"][0];
        let mut venta = json!({
            "items": [{
                "product": producto,
                "product_name": linea["product_name"],
                "quantity": linea["quantity"],
                "unit_price": linea["unit_price"],
            }],
        });
        for (clave, valor) in pago.as_object().expect("pago") {
            venta[clave.as_str()] = valor.clone();
        }
        let (st, v) = self.post("/api/v1/pos/sale", venta).await;
        assert_eq!(st, StatusCode::CREATED, "vender: {v}");
        v["order"]["id"].as_str().expect("id de la venta").into()
    }

    /// Manda tal cual lo que manda la app, con los identificadores de esta venta.
    async fn deshace(&self, contrato: &str, venta: &str, producto: &str) -> (StatusCode, Value) {
        let mut cuerpo: Value = serde_json::from_str(contrato).expect("contrato");
        assert_eq!(cuerpo["items"].as_array().map(Vec::len), Some(1));
        cuerpo["order"] = venta.into();
        cuerpo["items"][0]["product"] = producto.into();
        self.post("/api/v1/pos/returns", cuerpo).await
    }

    async fn existencias(&self, producto: &str) -> i64 {
        domain::catalog::service::get_product(&self.tdb.db, &self.tenant, producto)
            .await
            .expect("producto")
            .stock
    }

    /// La plata que la caja espera tener ahora.
    async fn caja(&self, sesion: &str) -> Decimal {
        let v = self
            .get(&format!("/api/v1/cash-sessions/{sesion}/arqueo"))
            .await;
        plata(&v["session"]["closing_cash_expected"])
    }

    async fn deuda(&self, cliente: &str) -> Decimal {
        let v = self
            .get(&format!("/api/v1/customers/{cliente}/cuenta"))
            .await;
        plata(&v["balance"])
    }

    async fn foto(&self, venta: &str, producto: &str, sesion: Option<&str>) -> Foto {
        let v = self.get(&format!("/api/v1/orders/{venta}")).await;
        let caja = match sesion {
            Some(s) => Some(self.caja(s).await),
            None => None,
        };
        Foto {
            existencias: self.existencias(producto).await,
            caja,
            estado: v["order"]["status"].as_str().expect("estado").into(),
            devuelto: plata(&v["order"]["refunded_total"]),
        }
    }
}

/// Compara montos por valor: `6000` y `6000.0` son la misma plata.
fn plata(v: &Value) -> Decimal {
    v.as_str()
        .unwrap_or_else(|| panic!("monto en texto, no {v}"))
        .parse()
        .expect("monto")
}

fn pesos(texto: &str) -> Decimal {
    texto.parse().expect("monto")
}

fn en_efectivo(monto: &str) -> Value {
    json!({ "payment_method": "pos_cash", "cash_amount": monto })
}

#[tokio::test]
async fn en_efectivo_vuelven_las_existencias_y_la_plata_de_la_caja() {
    let p = Puesto::nuevo("deshacer-efectivo").await;
    let sesion = p.abre_caja().await;
    let tomate = p.tomate().await;
    let venta = p.vende(EFECTIVO, &tomate, en_efectivo("3000")).await;
    assert_eq!(p.existencias(&tomate).await, TOMATES - 2);
    assert_eq!(p.caja(&sesion).await, pesos("13000"));

    let (st, v) = p.deshace(EFECTIVO, &venta, &tomate).await;

    assert_eq!(st, StatusCode::CREATED, "deshacer: {v}");
    assert_eq!(v["order_marked_refunded"], json!(true), "{v}");
    assert_eq!(
        p.foto(&venta, &tomate, Some(&sesion)).await,
        Foto {
            existencias: TOMATES,
            caja: Some(pesos(SENCILLO)),
            estado: "refunded".into(),
            devuelto: pesos("3000"),
        }
    );
}

/// Al escribir «10.000» con punto viajaban 10 pesos: a la caja entraron 10, así
/// que al deshacer salen 10 y no el total de la venta.
#[tokio::test]
async fn anotada_con_menos_efectivo_sale_de_la_caja_solo_lo_que_entro() {
    let p = Puesto::nuevo("deshacer-menos-efectivo").await;
    let sesion = p.abre_caja().await;
    let tomate = p.tomate().await;
    let venta = p.vende(EFECTIVO, &tomate, en_efectivo("10")).await;
    assert_eq!(p.caja(&sesion).await, pesos("10010"));

    let (st, v) = p.deshace(EFECTIVO, &venta, &tomate).await;

    assert_eq!(st, StatusCode::CREATED, "deshacer: {v}");
    assert_eq!(
        p.foto(&venta, &tomate, Some(&sesion)).await,
        Foto {
            existencias: TOMATES,
            caja: Some(pesos(SENCILLO)),
            estado: "refunded".into(),
            devuelto: pesos("3000"),
        }
    );
}

#[tokio::test]
async fn con_vuelto_sale_de_la_caja_el_total_y_no_el_billete() {
    let p = Puesto::nuevo("deshacer-con-vuelto").await;
    let sesion = p.abre_caja().await;
    let tomate = p.tomate().await;
    let venta = p.vende(EFECTIVO, &tomate, en_efectivo("5000")).await;
    assert_eq!(p.caja(&sesion).await, pesos("13000"));

    let (st, v) = p.deshace(EFECTIVO, &venta, &tomate).await;

    assert_eq!(st, StatusCode::CREATED, "deshacer: {v}");
    assert_eq!(p.caja(&sesion).await, pesos(SENCILLO));
}

#[tokio::test]
async fn con_transferencia_la_caja_queda_igual() {
    let p = Puesto::nuevo("deshacer-transferencia").await;
    let sesion = p.abre_caja().await;
    let tomate = p.tomate().await;
    let venta = p
        .vende(
            TRANSFERENCIA,
            &tomate,
            json!({ "payment_method": "pos_transferencia" }),
        )
        .await;
    assert_eq!(p.caja(&sesion).await, pesos(SENCILLO));

    let (st, v) = p.deshace(TRANSFERENCIA, &venta, &tomate).await;

    assert_eq!(st, StatusCode::CREATED, "deshacer: {v}");
    assert_eq!(
        p.foto(&venta, &tomate, Some(&sesion)).await,
        Foto {
            existencias: TOMATES,
            caja: Some(pesos(SENCILLO)),
            estado: "refunded".into(),
            devuelto: pesos("3000"),
        }
    );
}

#[tokio::test]
async fn fiado_baja_la_deuda_y_la_caja_queda_igual() {
    let p = Puesto::nuevo("deshacer-fiado").await;
    let sesion = p.abre_caja().await;
    let tomate = p.tomate().await;
    let cliente = seed_customer(&p.tdb.db, &p.tenant, "Cliente de prueba").await;
    let venta = p
        .vende(
            FIADO,
            &tomate,
            json!({ "payment_method": "pos_fiado", "customer": cliente }),
        )
        .await;
    assert_eq!(p.deuda(&cliente).await, pesos("3000"));

    let (st, v) = p.deshace(FIADO, &venta, &tomate).await;

    assert_eq!(st, StatusCode::CREATED, "deshacer: {v}");
    assert_eq!(p.deuda(&cliente).await, pesos("0"));
    assert_eq!(
        p.foto(&venta, &tomate, Some(&sesion)).await,
        Foto {
            existencias: TOMATES,
            caja: Some(pesos(SENCILLO)),
            estado: "refunded".into(),
            devuelto: pesos("3000"),
        }
    );
}

/// Devolverlo entero dejaría la deuda bajo cero y escondería lo que ya pagó.
#[tokio::test]
async fn fiado_con_abono_se_rechaza_y_no_escribe_nada() {
    let p = Puesto::nuevo("deshacer-fiado-abono").await;
    let sesion = p.abre_caja().await;
    let tomate = p.tomate().await;
    let cliente = seed_customer(&p.tdb.db, &p.tenant, "Cliente de prueba").await;
    let venta = p
        .vende(
            FIADO,
            &tomate,
            json!({ "payment_method": "pos_fiado", "customer": cliente }),
        )
        .await;
    let (st, v) = p
        .post(
            &format!("/api/v1/customers/{cliente}/abono"),
            json!({ "amount": "1000" }),
        )
        .await;
    assert!(st.is_success(), "abonar: {st} {v}");
    assert_eq!(p.deuda(&cliente).await, pesos("2000"));
    let antes = p.foto(&venta, &tomate, Some(&sesion)).await;

    let (st, v) = p.deshace(FIADO, &venta, &tomate).await;

    assert_eq!(st, StatusCode::CONFLICT, "deshacer: {v}");
    assert_eq!(p.deuda(&cliente).await, pesos("2000"));
    assert_eq!(p.foto(&venta, &tomate, Some(&sesion)).await, antes);
    let devoluciones = p.get("/api/v1/returns").await;
    assert_eq!(devoluciones.as_array().map(Vec::len), Some(0));
}

#[tokio::test]
async fn en_efectivo_sin_caja_abierta_se_rechaza_y_no_escribe_nada() {
    let p = Puesto::nuevo("deshacer-sin-caja").await;
    let tomate = p.tomate().await;
    let venta = p.vende(EFECTIVO, &tomate, en_efectivo("3000")).await;
    let antes = p.foto(&venta, &tomate, None).await;

    let (st, v) = p.deshace(EFECTIVO, &venta, &tomate).await;

    assert_eq!(st, StatusCode::CONFLICT, "{v}");
    assert_eq!(p.foto(&venta, &tomate, None).await, antes);
    let devoluciones = p.get("/api/v1/returns").await;
    assert_eq!(
        devoluciones.as_array().map(Vec::len),
        Some(0),
        "{devoluciones}"
    );
}

#[tokio::test]
async fn deshacer_dos_veces_devuelve_la_plata_una_sola_vez() {
    let p = Puesto::nuevo("deshacer-dos-veces").await;
    let sesion = p.abre_caja().await;
    let tomate = p.tomate().await;
    let venta = p.vende(EFECTIVO, &tomate, en_efectivo("3000")).await;
    let (st, v) = p.deshace(EFECTIVO, &venta, &tomate).await;
    assert_eq!(st, StatusCode::CREATED, "la primera: {v}");
    let despues_de_la_primera = p.foto(&venta, &tomate, Some(&sesion)).await;

    let (st, v) = p.deshace(EFECTIVO, &venta, &tomate).await;

    assert_eq!(st, StatusCode::BAD_REQUEST, "la segunda: {v}");
    assert_eq!(
        p.foto(&venta, &tomate, Some(&sesion)).await,
        despues_de_la_primera
    );
}

#[tokio::test]
async fn venta_suelta_devuelve_la_plata_y_no_inventa_existencias() {
    let p = Puesto::nuevo("deshacer-venta-suelta").await;
    let sesion = p.abre_caja().await;
    // Como la crea la app: un producto sin existencias que solo sirve de renglón.
    let (st, v) = p
        .post(
            "/api/v1/products",
            json!({
                "name": "Venta suelta",
                "price": "0",
                "stock": 0,
                "physical_stock": false,
            }),
        )
        .await;
    assert!(st.is_success(), "crear «Venta suelta»: {st} {v}");
    let suelta = v["id"].as_str().expect("id del producto").to_string();
    let venta = p.vende(VENTA_SUELTA, &suelta, en_efectivo("2500")).await;
    let existencias = p.existencias(&suelta).await;
    assert_eq!(p.caja(&sesion).await, pesos("12500"));

    let (st, v) = p.deshace(VENTA_SUELTA, &venta, &suelta).await;

    assert_eq!(st, StatusCode::CREATED, "deshacer: {v}");
    assert_eq!(
        p.foto(&venta, &suelta, Some(&sesion)).await,
        Foto {
            existencias,
            caja: Some(pesos(SENCILLO)),
            estado: "refunded".into(),
            devuelto: pesos("2500"),
        }
    );
}
