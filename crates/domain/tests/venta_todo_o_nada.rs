//! Una venta se graba entera o no se graba.
//!
//! Orden, líneas, stock, lotes, deuda, puntos y recetas van en una sola
//! transacción. Cada prueba hace fallar una parte con un evento de la base y
//! mira que no quede nada: que la respuesta traiga un error no basta.

use std::collections::BTreeMap;
use std::str::FromStr;

use chrono::{Duration, Utc};
use domain::catalog::{model::NewProduct, service as catalog};
use domain::customers::{model::NewCustomer, service as customers};
use domain::inventory::{model::NewBatch, service as inventory};
use domain::prescriptions::{model as receta, service as recetas};
use domain::sales::{model::*, service as sales};
use rust_decimal::Decimal;
use surrealdb::engine::local::Mem;
use surrealdb::sql::Thing;
use surrealdb::Surreal;

type Db = Surreal<surrealdb::engine::local::Db>;

/// Lo que hay grabado en toda la base. Se compara entero.
type Foto = BTreeMap<String, String>;

const TABLAS: [&str; 7] = [
    "order",
    "order_item",
    "stock_movement",
    "customer_ledger",
    "loyalty_transaction",
    "prescription",
    "idempotency_key",
];

fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

struct Puesto {
    db: Db,
    negocio: Thing,
    usuario: Thing,
}

impl Puesto {
    async fn abrir() -> Self {
        let db = Surreal::new::<Mem>(()).await.expect("mem db");
        db.use_ns("test").use_db("test").await.unwrap();
        let migrations = concat!(env!("CARGO_MANIFEST_DIR"), "/../../migrations");
        db::run_migrations(&db, migrations)
            .await
            .expect("migraciones");
        let negocio = crear_negocio(&db, "feria").await;
        let mut r = db
            .query(
                "CREATE user SET tenant = $t, email = 'rosa@feria.example', \
                 password = 'x', roles = ['admin'] RETURN id",
            )
            .bind(("t", negocio.clone()))
            .await
            .unwrap();
        let usuario: Option<Thing> = r.take((0, "id")).unwrap();
        Self {
            db,
            negocio,
            usuario: usuario.expect("usuario"),
        }
    }

    async fn sql(&self, consulta: &str) {
        self.db
            .query(consulta)
            .await
            .unwrap_or_else(|e| panic!("«{consulta}»: {e}"))
            .check()
            .unwrap_or_else(|e| panic!("«{consulta}»: {e}"));
    }

    async fn producto(&self, nombre: &str, stock: i64, principio: Option<&str>) -> String {
        catalog::create_product(
            &self.db,
            &self.negocio,
            NewProduct {
                name: nombre.into(),
                slug: None,
                description: None,
                price: dec("1000"),
                cost_price: Some(dec("400")),
                stock,
                category: None,
                image_url: None,
                external_id: None,
                laboratory: None,
                therapeutic_action: None,
                active_ingredient: principio.map(str::to_string),
                prescription_type: None,
                presentation: None,
                physical_stock: None,
                discount_percent: None,
                attrs: None,
            },
        )
        .await
        .expect("producto")
        .id
    }

    /// Los lotes suben el stock del producto: el producto nace en cero.
    async fn lote(&self, producto: &str, codigo: &str, vence_en_dias: i64, stock: i64) -> String {
        inventory::create_batch(
            &self.db,
            &self.negocio,
            NewBatch {
                product: producto.into(),
                branch: None,
                batch_code: codigo.into(),
                expiry_date: Utc::now() + Duration::days(vence_en_dias),
                stock,
                cost: Some(dec("400")),
                notes: None,
            },
            None,
        )
        .await
        .expect("lote")
        .id
    }

    async fn persona(&self, nombre: &str) -> String {
        crear_persona(&self.db, &self.negocio, nombre).await
    }

    async fn vender(&self, venta: PosSaleRequest) -> domain::DomainResult<PosSaleResponse> {
        sales::post_sale(
            &self.db,
            &self.negocio,
            Some(&self.usuario),
            Some("Rosa"),
            None,
            venta,
        )
        .await
    }

    async fn contar(&self, tabla: &str) -> usize {
        let mut r = self
            .db
            .query("SELECT VALUE id FROM type::table($tabla)")
            .bind(("tabla", tabla.to_string()))
            .await
            .unwrap();
        r.take::<Vec<Thing>>(0).unwrap().len()
    }

    /// Todas las filas de `tabla` con el campo `campo`, en orden de id.
    async fn valores(&self, tabla: &str, campo: &str) -> String {
        let mut r = self
            .db
            .query(format!(
                "SELECT VALUE {campo} FROM (SELECT id, {campo} FROM {tabla} ORDER BY id)"
            ))
            .await
            .unwrap();
        format!("{:?}", r.take::<Vec<i64>>(0).unwrap())
    }

    async fn foto(&self) -> Foto {
        let mut foto = Foto::new();
        for tabla in TABLAS {
            foto.insert(tabla.into(), self.contar(tabla).await.to_string());
        }
        for (tabla, campo) in [
            ("product", "stock"),
            ("product_batch", "stock"),
            ("product_branch_stock", "stock"),
            ("customer", "loyalty_points"),
        ] {
            foto.insert(format!("{tabla}.{campo}"), self.valores(tabla, campo).await);
        }
        foto
    }

    async fn stock_del_lote(&self, lote: &str) -> i64 {
        inventory::get_batch(&self.db, &self.negocio, lote)
            .await
            .expect("lote")
            .stock
    }
}

async fn crear_negocio(db: &Db, slug: &str) -> Thing {
    let mut r = db
        .query("CREATE tenant SET name = $s, slug = $s RETURN id")
        .bind(("s", slug.to_string()))
        .await
        .unwrap();
    let id: Option<Thing> = r.take((0, "id")).unwrap();
    id.expect("negocio")
}

async fn crear_persona(db: &Db, negocio: &Thing, nombre: &str) -> String {
    customers::create_customer(
        db,
        negocio,
        NewCustomer {
            name: nombre.into(),
            rut: None,
            phone: None,
            email: None,
        },
    )
    .await
    .expect("persona")
    .id
}

fn linea(producto: &str, cantidad: i64) -> PosSaleItem {
    PosSaleItem {
        product: producto.into(),
        product_name: "Tomate".into(),
        quantity: cantidad,
        unit_price: dec("1000"),
    }
}

fn venta(medio: &str, persona: Option<&str>, lineas: Vec<PosSaleItem>) -> PosSaleRequest {
    PosSaleRequest {
        items: lineas,
        payment_method: medio.into(),
        cash_amount: None,
        card_amount: None,
        discount: None,
        customer: persona.map(str::to_string),
        customer_name: None,
        customer_phone: None,
        notes: None,
        external_ref: None,
        prescriptions: vec![],
        branch: None,
    }
}

fn devolver(orden: &str, producto: &str, cantidad: i64) -> NewDevolucion {
    NewDevolucion {
        order: Some(orden.into()),
        tipo: "venta".into(),
        motivo: "Salieron malos".into(),
        notas: None,
        items: vec![NewDevolucionItem {
            product: Some(producto.into()),
            product_name: "Tomate".into(),
            quantity: cantidad,
            unit_price: dec("1000"),
            restock: true,
        }],
        metodo_reembolso: None,
    }
}

const FALLA: &str = "falla a propósito";

// --- 1 y 2. Falla la deuda o fallan los puntos ------------------------------------

#[tokio::test]
async fn si_falla_la_deuda_no_queda_la_venta() {
    let p = Puesto::abrir().await;
    let tomate = p.producto("Tomate", 0, None).await;
    p.lote(&tomate, "A", 10, 20).await;
    let rosa = p.persona("Rosa").await;
    p.sql(&format!(
        "DEFINE EVENT falla ON customer_ledger WHEN $event = 'CREATE' THEN {{ THROW '{FALLA}' }}"
    ))
    .await;
    let antes = p.foto().await;

    let fiado = || venta("pos_fiado", Some(&rosa), vec![linea(&tomate, 2)]);
    let resultado = p.vender(fiado()).await;
    assert_eq!(antes, p.foto().await, "quedó algo de una venta que falló");
    let error = resultado.expect_err("dijo que vendió").to_string();
    assert!(error.contains(FALLA), "el error no dice qué falló: {error}");

    p.sql("REMOVE EVENT falla ON customer_ledger").await;
    p.vender(fiado()).await.expect("sin la falla, se vende");
    let despues = p.foto().await;
    assert_eq!(despues["order"], "1");
    assert_eq!(despues["customer_ledger"], "1");
}

#[tokio::test]
async fn si_fallan_los_puntos_no_queda_la_venta() {
    let p = Puesto::abrir().await;
    let tomate = p.producto("Tomate", 0, None).await;
    p.lote(&tomate, "A", 10, 20).await;
    let rosa = p.persona("Rosa").await;
    p.sql(&format!(
        "DEFINE EVENT falla ON loyalty_transaction WHEN $event = 'CREATE' THEN {{ THROW '{FALLA}' }}"
    ))
    .await;
    let antes = p.foto().await;

    let contado = || venta("pos_cash", Some(&rosa), vec![linea(&tomate, 2)]);
    let resultado = p.vender(contado()).await;
    assert_eq!(antes, p.foto().await, "quedó algo de una venta que falló");
    let error = resultado.expect_err("dijo que vendió").to_string();
    assert!(error.contains(FALLA), "el error no dice qué falló: {error}");

    p.sql("REMOVE EVENT falla ON loyalty_transaction").await;
    let hecha = p.vender(contado()).await.expect("sin la falla, se vende");
    assert_eq!(hecha.loyalty_points_awarded, 2);
    let despues = p.foto().await;
    assert_eq!(despues["order"], "1");
    assert_eq!(despues["customer_ledger"], "0");
    assert_eq!(despues["loyalty_transaction"], "1");
    assert_eq!(despues["customer.loyalty_points"], "[2]");
}

// --- 3. La persona tiene que ser de este negocio -----------------------------------

#[tokio::test]
async fn una_persona_ajena_o_que_no_existe_se_rechaza() {
    let p = Puesto::abrir().await;
    let tomate = p.producto("Tomate", 20, None).await;
    let otro = crear_negocio(&p.db, "otro").await;
    let ajena = crear_persona(&p.db, &otro, "Ajena").await;
    let antes = p.foto().await;
    for (caso, persona) in [
        ("de otro negocio", ajena.as_str()),
        ("que no existe", "customer:nadie"),
    ] {
        for medio in ["pos_fiado", "pos_cash"] {
            let resultado = p
                .vender(venta(medio, Some(persona), vec![linea(&tomate, 2)]))
                .await;
            assert_eq!(antes, p.foto().await, "persona {caso}, {medio}: quedó algo");
            let error = resultado.expect_err("dijo que vendió");
            assert_eq!(error.code(), "INVALID_INPUT", "{caso}, {medio}: {error}");
        }
    }
}

// --- 4. Recetas ---------------------------------------------------------------------

#[tokio::test]
async fn una_receta_controlada_sin_medico_no_deja_la_venta() {
    let p = Puesto::abrir().await;
    let clona = p.producto("Clonazepam", 20, Some("clonazepam 2 mg")).await;
    let antes = p.foto().await;
    let mut pedido = venta("pos_cash", None, vec![linea(&clona, 1)]);
    pedido.prescriptions = vec![PosPrescriptionInput {
        product: Some(clona.clone()),
        patient_name: "Ana".into(),
        patient_rut: "1-1".into(),
        doctor_name: None,
        doctor_rut: None,
        folio: None,
        // Sin marcar: la detecta el servidor por el principio activo.
        controlled: None,
    }];

    let resultado = p.vender(pedido.clone()).await;
    assert_eq!(antes, p.foto().await, "quedó algo de una venta rechazada");
    let error = resultado.expect_err("dijo que vendió");
    assert_eq!(error.code(), "INVALID_INPUT", "{error}");

    // Si además falta stock, gana la receta: es lo que la persona puede corregir.
    pedido.items[0].quantity = 21;
    let error = p.vender(pedido).await.expect_err("dijo que vendió");
    assert_eq!(error.code(), "INVALID_INPUT", "{error}");
}

/// Guardia: la venta graba la receta igual que la pantalla de recetas.
#[tokio::test]
async fn la_receta_queda_igual_sola_que_en_una_venta() {
    let p = Puesto::abrir().await;
    let clona = p.producto("Clonazepam", 20, Some("clonazepam 2 mg")).await;
    let ana = p.persona("Ana").await;
    let sola = recetas::create_prescription(
        &p.db,
        &p.negocio,
        receta::NewPrescription {
            product: Some(clona.clone()),
            customer: Some(ana.clone()),
            patient_name: "  Ana Rojas ".into(),
            patient_rut: " 11.111.111-1 ".into(),
            doctor_name: Some("Dr. Soto".into()),
            doctor_rut: Some("22.222.222-2".into()),
            controlled: true,
            folio: Some("F-7".into()),
            dispensed_at: None,
        },
    )
    .await
    .expect("receta sola");

    let mut pedido = venta("pos_cash", Some(&ana), vec![linea(&clona, 1)]);
    pedido.prescriptions = vec![PosPrescriptionInput {
        product: Some(clona),
        patient_name: "  Ana Rojas ".into(),
        patient_rut: " 11.111.111-1 ".into(),
        doctor_name: Some("Dr. Soto".into()),
        doctor_rut: Some("22.222.222-2".into()),
        folio: Some("F-7".into()),
        controlled: None,
    }];
    let hecha = p.vender(pedido).await.expect("venta con receta");
    assert_eq!(hecha.prescriptions.len(), 1);
    let vendida = recetas::get_prescription(&p.db, &p.negocio, &hecha.prescriptions[0])
        .await
        .expect("receta de la venta");

    let campos = |r: &receta::PrescriptionDto| {
        let mut v = serde_json::to_value(r).unwrap();
        for propio in ["id", "created_at", "dispensed_at"] {
            assert!(
                v.as_object_mut().unwrap().remove(propio).is_some(),
                "falta {propio}"
            );
        }
        v
    };
    assert_eq!(campos(&sola), campos(&vendida));
    assert_eq!(vendida.patient_name, "Ana Rojas");
    assert_eq!(vendida.patient_rut, "11.111.111-1");
    assert!(
        (vendida.dispensed_at - sola.dispensed_at)
            .num_minutes()
            .abs()
            < 5
    );
}

// --- 5 a 7. Lotes ---------------------------------------------------------------------

#[tokio::test]
async fn dos_lineas_del_mismo_producto_reparten_los_lotes() {
    let p = Puesto::abrir().await;
    let tomate = p.producto("Tomate", 0, None).await;
    let primero = p.lote(&tomate, "A", 5, 7).await;
    let segundo = p.lote(&tomate, "B", 30, 10).await;

    let hecha = p
        .vender(venta(
            "pos_cash",
            None,
            vec![linea(&tomate, 5), linea(&tomate, 5)],
        ))
        .await
        .expect("hay 17 y se llevan 10");
    assert_eq!(p.stock_del_lote(&primero).await, 0);
    assert_eq!(p.stock_del_lote(&segundo).await, 7);

    sales::create_refund(
        &p.db,
        &p.negocio,
        Some(&p.usuario),
        devolver(&hecha.order.id, &tomate, 10),
    )
    .await
    .expect("devolución");
    assert_eq!(p.stock_del_lote(&primero).await, 7);
    assert_eq!(p.stock_del_lote(&segundo).await, 10);
}

#[tokio::test]
async fn devolver_dos_lineas_del_mismo_lote_lo_repone_entero() {
    let p = Puesto::abrir().await;
    let tomate = p.producto("Tomate", 0, None).await;
    let lote = p.lote(&tomate, "A", 5, 20).await;
    let hecha = p
        .vender(venta(
            "pos_cash",
            None,
            vec![linea(&tomate, 5), linea(&tomate, 5)],
        ))
        .await
        .expect("venta");
    assert_eq!(p.stock_del_lote(&lote).await, 10);

    sales::create_refund(
        &p.db,
        &p.negocio,
        Some(&p.usuario),
        devolver(&hecha.order.id, &tomate, 10),
    )
    .await
    .expect("devolución");
    assert_eq!(p.stock_del_lote(&lote).await, 20);
    assert_eq!(p.valores("product", "stock").await, "[20]");
}

#[tokio::test]
async fn si_el_lote_se_vacia_entremedio_falta_stock_y_no_queda_nada() {
    let p = Puesto::abrir().await;
    let tomate = p.producto("Tomate", 0, None).await;
    p.lote(&tomate, "A", 5, 20).await;
    p.sql(
        "DEFINE EVENT vacia ON order WHEN $event = 'CREATE' \
         THEN { UPDATE product_batch SET stock = 0 }",
    )
    .await;
    let antes = p.foto().await;
    let resultado = p
        .vender(venta("pos_cash", None, vec![linea(&tomate, 5)]))
        .await;
    assert_eq!(antes, p.foto().await, "quedó algo de una venta rechazada");
    let error = resultado.expect_err("dijo que vendió");
    assert_eq!(error.code(), "INSUFFICIENT_STOCK", "{error}");
}

// --- Guardia, ya verde antes del cambio --------------------------------------------------

#[tokio::test]
async fn un_fiado_rebajado_a_cero_no_deja_deuda() {
    let p = Puesto::abrir().await;
    let tomate = p.producto("Tomate", 20, None).await;
    let rosa = p.persona("Rosa").await;
    let mut pedido = venta("pos_fiado", Some(&rosa), vec![linea(&tomate, 2)]);
    pedido.discount = Some(dec("2000"));
    p.vender(pedido).await.expect("venta");
    let despues = p.foto().await;
    assert_eq!(despues["order"], "1");
    assert_eq!(despues["customer_ledger"], "0");
}
