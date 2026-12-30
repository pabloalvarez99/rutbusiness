//! El error de una transacción se ve como ese error, no como un choque.
//!
//! Cuando falla una sentencia, el motor pone «failed transaction» en todas las
//! demás. Tomar esa frase por un choque pasajero hacía reintentar 256 veces, con
//! el candado del negocio tomado, algo que nunca iba a pasar.

use domain::{CheckTx, DomainError};
use surrealdb::engine::local::Mem;
use surrealdb::sql::Thing;
use surrealdb::Surreal;

type Db = Surreal<surrealdb::engine::local::Db>;

async fn base() -> Db {
    let db = Surreal::new::<Mem>(()).await.expect("mem db");
    db.use_ns("t").use_db("t").await.unwrap();
    db
}

async fn filas(db: &Db, tabla: &str) -> usize {
    let mut r = db
        .query("SELECT VALUE id FROM type::table($tabla)")
        .bind(("tabla", tabla.to_string()))
        .await
        .unwrap();
    r.take::<Vec<Thing>>(0).unwrap().len()
}

#[tokio::test]
async fn una_transaccion_fallida_muestra_el_error_que_la_corto() {
    let db = base().await;
    db.query("DEFINE TABLE a SCHEMALESS; DEFINE FIELD n ON a TYPE int ASSERT $value >= 0")
        .await
        .unwrap()
        .check()
        .unwrap();
    let error = db
        .query("BEGIN; CREATE a:1 SET n = 1; CREATE a:2 SET n = -1; CREATE a:3 SET n = 3; COMMIT;")
        .await
        .unwrap()
        .check_tx()
        .unwrap_err();
    assert!(error.to_string().contains("a:2"), "{error}");
    assert!(!error.is_retryable_db_conflict(), "{error}");
    assert!(
        matches!(
            &error,
            DomainError::Db(e) if matches!(
                &**e,
                surrealdb::Error::Db(surrealdb::error::Db::FieldValue { thing, .. }) if thing == "a:2"
            )
        ),
        "perdió el tipo: {error:?}"
    );
    assert_eq!(filas(&db, "a").await, 0);
}

#[tokio::test]
async fn sin_error_devuelve_la_respuesta() {
    let db = base().await;
    let mut r = db
        .query("BEGIN; CREATE a:1 SET n = 1; COMMIT;")
        .await
        .unwrap()
        .check_tx()
        .unwrap();
    let id: Option<Thing> = r.take((0, "id")).unwrap();
    assert_eq!(id.unwrap().to_string(), "a:1");
}

/// La guardia del otro lado: un choque de verdad sigue siendo reintentable.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn un_choque_de_verdad_se_puede_reintentar() {
    let db = base().await;
    db.query("CREATE a:1 SET n = 0")
        .await
        .unwrap()
        .check()
        .unwrap();
    // Si la máquina va lenta, la primera puede empezar cuando la segunda ya
    // confirmó: esa vuelta no choca y se repite.
    for _ in 0..20 {
        let lenta = tokio::spawn({
            let db = db.clone();
            async move {
                db.query("BEGIN; UPDATE a:1 SET n += 1; SLEEP 100ms; COMMIT;")
                    .await
                    .unwrap()
                    .check_tx()
                    .map(|_| ())
            }
        });
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        db.query("UPDATE a:1 SET n += 1")
            .await
            .unwrap()
            .check()
            .unwrap();
        if let Err(error) = lenta.await.unwrap() {
            assert!(error.is_retryable_db_conflict(), "{error}");
            return;
        }
    }
    panic!("en 20 vueltas no hubo ningún choque");
}
