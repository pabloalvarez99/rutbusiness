//! «Devuelve la última venta» de punta a punta: el agente propone y confirma
//! por HTTP, contra una base con todas las migraciones.
//!
//! La venta del mostrador nace `paid`; el agente exigía `completed` y
//! contestaba siempre que no se podía devolver. Al arreglarlo, el agente saca
//! plata de la caja por primera vez, así que cada caso mira también la caja y
//! la deuda.

mod e2e_common;

use axum::{http::StatusCode, Router};
use domain::money::Decimal;
use domain::sales::model::{
    NewDevolucion, NewDevolucionItem, OrderDto, PosSaleItem, PosSaleRequest,
};
use e2e_common::*;
use surrealdb::sql::Thing;

const DEVUELVE: &str = "devuelve la última venta";

fn dec(s: &str) -> Decimal {
    s.parse().expect("monto")
}

/// Un negocio con la caja abierta con $10.000 y 20 tomates a $2.000.
struct Puesto {
    app: Router,
    token: String,
    tenant: Thing,
    user: Thing,
    caja: String,
    tomate: String,
    tdb: TestDb,
}

impl Puesto {
    async fn nuevo(slug: &str) -> Self {
        let tdb = spawn_db().await;
        let (tid, uid, roles) =
            seed_tenant_admin(&tdb.db, slug, &format!("{slug}@devuelve.cl")).await;
        let tenant = tid_thing(&tid);
        let user = tid_thing(&uid);
        let caja = seed_cash_session(&tdb.db, &tenant, &user, "caja-1", "10000").await;
        let tomate = seed_product(&tdb.db, &tenant, "Tomate", "2000", "1000", 20, None).await;
        Puesto {
            app: api::build_router(state_free(tdb.db.clone())),
            token: token_for(&uid, &tid, roles),
            tenant,
            user,
            caja,
            tomate,
            tdb,
        }
    }

    async fn post(&self, ruta: &str, body: serde_json::Value) -> serde_json::Value {
        let (st, resp) =
            req_json(&self.app, "POST", ruta, Some(&self.token), Some(body), &[]).await;
        assert_eq!(st, StatusCode::OK, "{ruta}: {resp}");
        resp
    }

    async fn dice(&self, frase: &str) -> serde_json::Value {
        self.post(
            "/api/v1/assist/ask",
            serde_json::json!({ "question": frase }),
        )
        .await
    }

    /// Dice la frase, confirma lo propuesto y devuelve (resumen, resultado).
    async fn dice_y_confirma(&self, frase: &str) -> (String, serde_json::Value) {
        let ask = self.dice(frase).await;
        let confirm = ask["action"]["confirm_token"]
            .as_str()
            .unwrap_or_else(|| panic!("«{frase}» no propuso nada: {ask}"));
        let act = self
            .post(
                "/api/v1/assist/act",
                serde_json::json!({ "confirm_token": confirm }),
            )
            .await;
        let resumen = ask["action"]["summary"].as_str().expect("resumen");
        (resumen.to_string(), act)
    }

    async fn orden(&self, id: &str) -> OrderDto {
        domain::sales::service::get_order(&self.tdb.db, &self.tenant, id)
            .await
            .expect("la venta existe")
            .0
    }

    async fn existencias(&self, producto: &str) -> i64 {
        domain::catalog::service::get_product(&self.tdb.db, &self.tenant, producto)
            .await
            .expect("el producto existe")
            .stock
    }

    /// Lo que debería haber en el cajón si se contara ahora.
    async fn caja_esperada(&self) -> Decimal {
        domain::cash_register::service::compute_summary(&self.tdb.db, &self.tenant, &self.caja)
            .await
            .expect("la caja existe")
            .4
    }

    /// Vende tomates por fuera del agente, como lo haría la pantalla.
    async fn vende_por_pantalla(
        &self,
        cantidad: i64,
        medio: &str,
        efectivo: Option<&str>,
        tarjeta: Option<&str>,
        descuento: Option<&str>,
    ) -> String {
        let req = PosSaleRequest {
            items: vec![PosSaleItem {
                product: self.tomate.clone(),
                product_name: "Tomate".into(),
                quantity: cantidad,
                unit_price: dec("2000"),
            }],
            payment_method: medio.into(),
            cash_amount: efectivo.map(dec),
            card_amount: tarjeta.map(dec),
            discount: descuento.map(dec),
            customer: None,
            customer_name: None,
            customer_phone: None,
            notes: None,
            external_ref: None,
            prescriptions: Vec::new(),
            branch: None,
        };
        let user = Some(&self.user);
        domain::sales::service::post_sale(&self.tdb.db, &self.tenant, user, None, None, req)
            .await
            .expect("la venta entra")
            .order
            .id
    }
}

#[tokio::test]
async fn en_efectivo_vuelven_la_caja_y_el_stock() {
    let p = Puesto::nuevo("efectivo").await;

    let (_, venta) = p.dice_y_confirma("vendí 3 tomate").await;
    let id = venta["data"]["id"].as_str().expect("id de la venta");
    assert_eq!(p.orden(id).await.status, "paid");
    assert_eq!(p.existencias(&p.tomate).await, 17);
    assert_eq!(p.caja_esperada().await, dec("16000"));

    let (resumen, vuelta) = p.dice_y_confirma(DEVUELVE).await;
    assert_eq!(vuelta["action"], "devolver_venta");
    assert_eq!(vuelta["data"]["order"], id);
    assert!(
        resumen.contains("Vuelven $6.000 de la caja"),
        "el resumen dice cuánto sale y de dónde: {resumen}"
    );
    assert_eq!(p.orden(id).await.status, "refunded");
    assert_eq!(p.existencias(&p.tomate).await, 20);
    assert_eq!(p.caja_esperada().await, dec("10000"));

    // Repetirlo no saca la plata dos veces.
    let otra = p.dice(DEVUELVE).await;
    assert!(otra["action"].is_null(), "no propone otra vez: {otra}");
}

#[tokio::test]
async fn un_fiado_baja_la_deuda_y_no_toca_la_caja() {
    let p = Puesto::nuevo("fiado").await;
    let rosa = tid_thing(&seed_customer(&p.tdb.db, &p.tenant, "Rosa").await);

    let (_, venta) = p.dice_y_confirma("anota 3 tomate fiado a Rosa").await;
    let id = venta["data"]["id"].as_str().expect("id de la venta");
    let deuda = || domain::credit::repo::balance(&p.tdb.db, &p.tenant, &rosa);
    assert_eq!(p.orden(id).await.payment_method, "pos_fiado");
    assert_eq!(deuda().await.expect("deuda"), dec("6000"));
    assert_eq!(p.caja_esperada().await, dec("10000"));

    let (resumen, _) = p.dice_y_confirma(DEVUELVE).await;
    assert!(resumen.contains("Se descuentan $6.000"), "{resumen}");
    assert!(
        !resumen.contains("Vuelven"),
        "nadie pagó, no hay plata que devolver: {resumen}"
    );
    assert_eq!(p.orden(id).await.status, "refunded");
    assert_eq!(deuda().await.expect("deuda"), Decimal::ZERO);
    assert_eq!(p.caja_esperada().await, dec("10000"));
    assert_eq!(p.existencias(&p.tomate).await, 20);
}

#[tokio::test]
async fn en_la_feria_devolver_no_inventa_existencias() {
    let p = Puesto::nuevo("feria").await;
    // Producto simple del puesto: nombre y precio, sin llevar existencias.
    let lechuga =
        domain::catalog::feria::ensure_simple_product(&p.tdb.db, &p.tenant, "Lechuga", dec("1000"))
            .await
            .expect("producto simple")
            .id;

    let (_, venta) = p.dice_y_confirma("vendí 2 lechuga").await;
    let id = venta["data"]["id"].as_str().expect("id de la venta");
    assert_eq!(p.existencias(&lechuga).await, 0);

    let (resumen, vuelta) = p.dice_y_confirma(DEVUELVE).await;
    assert_eq!(p.orden(id).await.status, "refunded");
    assert_eq!(p.caja_esperada().await, dec("10000"));
    assert_eq!(
        p.existencias(&lechuga).await,
        0,
        "la venta no descontó nada, así que devolverla no puede sumar"
    );
    let resultado = vuelta["text"].as_str().expect("texto");
    for texto in [resumen.as_str(), resultado] {
        assert!(!texto.contains("stock"), "promete stock: {texto}");
    }
}

/// `create_refund` devuelve precio por cantidad. Cuando eso no es lo que se
/// cobró, el agente no propone nada: prometería un monto y sacaría otro.
#[tokio::test]
async fn lo_que_no_devolveria_justo_no_se_propone() {
    let p = Puesto::nuevo("justo").await;

    let id = p
        .vende_por_pantalla(1, "pos_cash", Some("1900"), None, Some("100"))
        .await;
    rechaza(&p, &id, "descuento").await;

    let id = p
        .vende_por_pantalla(2, "pos_mixed", Some("1000"), Some("3000"), None)
        .await;
    rechaza(&p, &id, "tarjeta").await;

    let id = p
        .vende_por_pantalla(1, "pos_cash", Some("1000"), None, None)
        .await;
    rechaza(&p, &id, "menos efectivo").await;

    let id = p
        .vende_por_pantalla(2, "pos_cash", Some("4000"), None, None)
        .await;
    let una = NewDevolucion {
        order: Some(id.clone()),
        tipo: "venta".into(),
        motivo: "trajo uno de vuelta".into(),
        notas: None,
        items: vec![NewDevolucionItem {
            product: Some(p.tomate.clone()),
            product_name: "Tomate".into(),
            quantity: 1,
            unit_price: dec("2000"),
            restock: true,
        }],
        metodo_reembolso: Some("efectivo".into()),
    };
    domain::sales::service::create_refund(&p.tdb.db, &p.tenant, Some(&p.user), una)
        .await
        .expect("devolución de una parte");
    rechaza(&p, &id, "una parte").await;
}

/// El abono paga la cuenta, no una venta. Si ya pagó parte, bajar la deuda por
/// la venta entera la dejaría negativa y escondería plata que es del cliente.
#[tokio::test]
async fn un_fiado_ya_pagado_no_deja_la_deuda_negativa() {
    let p = Puesto::nuevo("abonado").await;
    let rosa = tid_thing(&seed_customer(&p.tdb.db, &p.tenant, "Rosa").await);
    let deuda = || domain::credit::repo::balance(&p.tdb.db, &p.tenant, &rosa);
    let abona = |monto: &str| {
        let monto = dec(monto);
        domain::credit::service::record_abono(
            &p.tdb.db,
            &p.tenant,
            &rosa,
            monto,
            None,
            None,
            Some(&p.user),
        )
    };

    let (_, venta) = p.dice_y_confirma("anota 3 tomate fiado a Rosa").await;
    let id = venta["data"]["id"].as_str().expect("id de la venta");

    // El abono cae justo entre la propuesta y el «sí».
    let ask = p.dice(DEVUELVE).await;
    let confirm = ask["action"]["confirm_token"].as_str().expect("propuesta");
    abona("2000").await.expect("abono de una parte");
    let (st, resp) = req_json(
        &p.app,
        "POST",
        "/api/v1/assist/act",
        Some(&p.token),
        Some(serde_json::json!({ "confirm_token": confirm })),
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "{resp}");
    assert!(resp.to_string().contains("ya te pagaron"), "{resp}");
    assert_eq!(deuda().await.expect("deuda"), dec("4000"));

    rechaza(&p, id, "ya te pagaron").await;
    assert_eq!(deuda().await.expect("deuda"), dec("4000"));

    abona("4000").await.expect("abono del resto");
    rechaza(&p, id, "ya te pagaron").await;
    assert_eq!(deuda().await.expect("deuda"), Decimal::ZERO);
}

#[tokio::test]
async fn sin_caja_abierta_lo_dice_antes_de_confirmar() {
    let p = Puesto::nuevo("cerrada").await;
    let (_, venta) = p.dice_y_confirma("vendí 3 tomate").await;
    let id = venta["data"]["id"].as_str().expect("id de la venta");
    let cierre = domain::cash_register::model::CloseSessionInput {
        closing_cash_counted: dec("16000"),
        notes: None,
    };
    domain::cash_register::service::close_session(&p.tdb.db, &p.tenant, &p.caja, cierre)
        .await
        .expect("cierre de caja");
    rechaza(&p, id, "caja abierta").await;
}

async fn rechaza(p: &Puesto, venta: &str, motivo: &str) {
    let caja = p.caja_esperada().await;
    let resp = p.dice(DEVUELVE).await;
    assert!(resp["action"].is_null(), "no debe proponer: {resp}");
    let texto = resp["text"].as_str().expect("texto");
    assert!(texto.contains(motivo), "debe decir por qué: {texto}");
    assert_eq!(p.orden(venta).await.status, "paid");
    assert_eq!(p.caja_esperada().await, caja);
}
