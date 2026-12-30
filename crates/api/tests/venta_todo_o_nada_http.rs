//! Lo que ve la app cuando una venta no se puede grabar entera
//! (`crates/domain/tests/venta_todo_o_nada.rs` mira la base con detalle).

mod e2e_common;

use axum::http::StatusCode;
use e2e_common::*;
use serde_json::{json, Value};
use surrealdb::sql::Thing;

struct Puesto {
    base: TestDb,
    app: axum::Router,
    token: String,
    negocio: Thing,
}

impl Puesto {
    async fn abrir() -> Self {
        let base = spawn_db().await;
        let (negocio, usuario, roles) =
            seed_tenant_admin(&base.db, "feria", "admin@feria.example").await;
        let token = token_for(&usuario, &negocio, roles);
        let app = api::build_router(state_free(base.db.clone()));
        Self {
            base,
            app,
            token,
            negocio: tid_thing(&negocio),
        }
    }

    async fn vender(&self, cuerpo: Value) -> (StatusCode, Value) {
        req_json(
            &self.app,
            "POST",
            "/api/v1/pos/sale",
            Some(&self.token),
            Some(cuerpo),
            &[],
        )
        .await
    }

    async fn ordenes(&self) -> usize {
        let mut r = self
            .base
            .db
            .query("SELECT VALUE id FROM order")
            .await
            .unwrap();
        r.take::<Vec<Thing>>(0).unwrap().len()
    }
}

fn venta(producto: &str, medio: &str, persona: Option<&str>) -> Value {
    json!({
        "items": [{
            "product": producto,
            "product_name": "Tomate",
            "quantity": 2,
            "unit_price": "1000",
        }],
        "payment_method": medio,
        "customer": persona,
    })
}

#[tokio::test]
async fn si_falla_la_deuda_contesta_500_y_no_hay_venta() {
    let p = Puesto::abrir().await;
    let tomate = seed_product(&p.base.db, &p.negocio, "Tomate", "1000", "400", 20, None).await;
    let rosa = seed_customer(&p.base.db, &p.negocio, "Rosa").await;
    p.base
        .db
        .query(
            "DEFINE EVENT falla ON customer_ledger WHEN $event = 'CREATE' \
             THEN { THROW 'falla a propósito' }",
        )
        .await
        .unwrap()
        .check()
        .unwrap();
    let (estado, cuerpo) = p.vender(venta(&tomate, "pos_fiado", Some(&rosa))).await;
    assert_eq!(p.ordenes().await, 0, "{cuerpo}");
    assert_eq!(estado, StatusCode::INTERNAL_SERVER_ERROR, "{cuerpo}");
}

#[tokio::test]
async fn una_persona_ajena_contesta_400_y_no_hay_venta() {
    let p = Puesto::abrir().await;
    let tomate = seed_product(&p.base.db, &p.negocio, "Tomate", "1000", "400", 20, None).await;
    let (otro, _, _) = seed_tenant_admin(&p.base.db, "otro", "admin@otro.example").await;
    let ajena = seed_customer(&p.base.db, &tid_thing(&otro), "Ajena").await;
    for persona in [ajena.as_str(), "customer:nadie"] {
        let (estado, cuerpo) = p.vender(venta(&tomate, "pos_fiado", Some(persona))).await;
        assert_eq!(p.ordenes().await, 0, "{persona}: {cuerpo}");
        assert_eq!(estado, StatusCode::BAD_REQUEST, "{persona}: {cuerpo}");
        assert_eq!(cuerpo["error"]["code"], "INVALID_INPUT", "{cuerpo}");
    }
}

#[tokio::test]
async fn una_receta_incompleta_contesta_400_y_no_hay_venta() {
    let p = Puesto::abrir().await;
    let clona = seed_product(
        &p.base.db,
        &p.negocio,
        "Clonazepam",
        "1000",
        "400",
        20,
        Some("clonazepam 2 mg"),
    )
    .await;
    let mut pedido = venta(&clona, "pos_cash", None);
    pedido["prescriptions"] =
        json!([{"product": clona, "patient_name": "Ana", "patient_rut": "1-1"}]);
    let (estado, cuerpo) = p.vender(pedido).await;
    assert_eq!(p.ordenes().await, 0, "{cuerpo}");
    assert_eq!(estado, StatusCode::BAD_REQUEST, "{cuerpo}");
    assert_eq!(cuerpo["error"]["code"], "INVALID_INPUT", "{cuerpo}");
}
