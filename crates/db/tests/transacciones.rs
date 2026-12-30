//! Qué garantiza la base cuando dos escrituras se cruzan, medido en disco.
//!
//! De esto depende el contrato de repetición (`docs/api/repeticion.md`): la
//! clave, el registro y sus efectos van en una sola transacción, y eso solo
//! sirve si una transacción que falla no deja nada escrito.
//!
//! Cada prueba imprime lo que midió. Para ver los números:
//!
//! ```text
//! cargo test --workspace --test transacciones -- --include-ignored --nocapture --test-threads=1
//! ```
//!
//! `SURREAL_SYNC_DATA=true` hace que cada confirmación espere al disco; la base
//! lo lee una vez por proceso, así que se mide en otra corrida.
//! `RB_CORRIDAS` cambia cuántas veces se repite la suma (20 si no viene).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pharma_core::config::DbConfig;
use tokio::sync::Barrier;

const TAREAS: usize = 8;
const SUMAS_POR_TAREA: usize = 500;
const RONDAS_DE_CLAVES: usize = 200;
const RONDAS_DE_CHOQUE: usize = 5;

/// En el disco de `target`, no en `/tmp`: ahí puede ser memoria, y entonces
/// esperar al disco no costaría nada.
fn carpeta() -> tempfile::TempDir {
    tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("carpeta temporal en disco")
}

/// Abre la base, corre `trabajo` y la cierra entera al botar el runtime. Lo que
/// una segunda llamada lea con la misma carpeta salió del disco.
fn con_la_base<F, Fut, T>(dir: &tempfile::TempDir, trabajo: F) -> T
where
    F: FnOnce(db::Db) -> Fut,
    Fut: std::future::Future<Output = T>,
{
    let cfg = DbConfig {
        path: dir.path().to_string_lossy().into_owned(),
        namespace: "pharma_test".into(),
        database: "main".into(),
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(TAREAS)
        .thread_stack_size(8 * 1024 * 1024)
        .enable_all()
        .build()
        .expect("runtime");
    runtime.block_on(async {
        let base = db::connect(&cfg).await.expect("abrir la base");
        trabajo(base).await
    })
}

async fn correr(base: &db::Db, sql: &str) -> Result<(), String> {
    let respuesta = base.query(sql).await.map_err(|e| e.to_string())?;
    respuesta.check().map_err(|e| e.to_string())?;
    Ok(())
}

async fn preparar(base: &db::Db, sql: &str) {
    correr(base, sql)
        .await
        .unwrap_or_else(|e| panic!("no se pudo preparar «{sql}»: {e}"));
}

async fn numero(base: &db::Db, sql: &str) -> i64 {
    let mut respuesta = base.query(sql).await.expect("consulta");
    let valor: Option<i64> = respuesta.take(0).expect("un número");
    valor.unwrap_or_else(|| panic!("«{sql}» no devolvió nada"))
}

/// Cuenta recorriendo la tabla entera. Con un `WHERE` sobre el campo único la
/// base usaría el índice, que nombra una sola fila aunque haya dos.
async fn filas(base: &db::Db, tabla: &str) -> i64 {
    let mut respuesta = base
        .query(format!("SELECT VALUE id FROM {tabla}"))
        .await
        .expect("consulta");
    let ids: Vec<surrealdb::sql::Thing> = respuesta.take(0).expect("ids");
    ids.len() as i64
}

fn es_choque(error: &str) -> bool {
    error.contains("read or write conflict")
}

fn corridas() -> usize {
    std::env::var("RB_CORRIDAS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20)
}

fn modo() -> &'static str {
    match std::env::var("SURREAL_SYNC_DATA").as_deref() {
        Ok("true") => "espera al disco",
        _ => "sin esperar al disco",
    }
}

// --- 1. Una transacción que no termina no deja nada ------------------------

const ESQUEMA_DE_VENTA: &str = "
    DEFINE TABLE venta SCHEMALESS;
    DEFINE INDEX venta_clave ON venta FIELDS clave UNIQUE;
    DEFINE TABLE cargo SCHEMALESS;
    DEFINE TABLE producto SCHEMALESS;
    CREATE producto:uno SET stock = 100;";

async fn nada_escrito(base: &db::Db, caso: &str) {
    assert_eq!(filas(base, "cargo").await, 0, "{caso}: quedó un cargo");
    assert_eq!(
        numero(base, "SELECT VALUE stock FROM ONLY producto:uno").await,
        100,
        "{caso}: se movió el stock"
    );
}

#[test]
fn una_transaccion_que_falla_a_la_mitad_no_deja_nada() {
    let casos = [
        (
            "THROW al final",
            "",
            "BEGIN;
             CREATE venta:nueva SET clave = 'k-nueva';
             UPDATE producto:uno SET stock -= 1;
             CREATE cargo:nuevo SET monto = 1000;
             THROW 'a propósito';
             COMMIT;",
            0,
        ),
        (
            "un evento hace THROW al crear el cargo",
            "DEFINE EVENT falla ON cargo WHEN $event = 'CREATE' THEN { THROW 'a propósito' };",
            "BEGIN;
             CREATE venta:nueva SET clave = 'k-nueva';
             UPDATE producto:uno SET stock -= 1;
             CREATE cargo:nuevo SET monto = 1000;
             COMMIT;",
            0,
        ),
        (
            "la clave única ya existía",
            "CREATE venta:vieja SET clave = 'k-vieja';",
            "BEGIN;
             UPDATE producto:uno SET stock -= 1;
             CREATE cargo:nuevo SET monto = 1000;
             CREATE venta:nueva SET clave = 'k-vieja';
             COMMIT;",
            1,
        ),
    ];

    for (caso, extra, transaccion, ventas) in casos {
        let dir = carpeta();
        con_la_base(&dir, |base| async move {
            preparar(&base, ESQUEMA_DE_VENTA).await;
            if !extra.is_empty() {
                preparar(&base, extra).await;
            }
            let error = correr(&base, transaccion)
                .await
                .expect_err("la transacción tenía que fallar");
            println!("FALLA [{caso}] ({}): {error}", modo());
            nada_escrito(&base, caso).await;
            assert_eq!(filas(&base, "venta").await, ventas, "{caso}: ventas");
        });
        con_la_base(&dir, |base| async move {
            let caso = format!("{caso}, tras reabrir");
            nada_escrito(&base, &caso).await;
            assert_eq!(filas(&base, "venta").await, ventas, "{caso}: ventas");
            // El índice tampoco guardó nada: la misma clave todavía sirve.
            correr(&base, "CREATE venta:despues SET clave = 'k-nueva'")
                .await
                .unwrap_or_else(|e| panic!("{caso}: la clave quedó tomada: {e}"));
        });
    }
}

#[test]
fn una_transaccion_que_choca_al_confirmar_no_deja_nada() {
    let dir = carpeta();
    let choques = con_la_base(&dir, |base| async move {
        preparar(&base, ESQUEMA_DE_VENTA).await;
        let mut choques = 0;
        // Si la máquina va lenta, la primera puede empezar después de que la
        // segunda confirmó: esa vuelta no choca y se repite.
        for vuelta in 0..RONDAS_DE_CHOQUE * 4 {
            if choques == RONDAS_DE_CHOQUE {
                break;
            }
            preparar(&base, "UPDATE producto:uno SET stock = 100").await;
            let lenta = {
                let base = base.clone();
                tokio::spawn(async move {
                    correr(
                        &base,
                        &format!(
                            "BEGIN;
                             CREATE venta:v{vuelta} SET clave = 'k{vuelta}';
                             CREATE cargo:c{vuelta} SET monto = 1000;
                             UPDATE producto:uno SET stock -= 1;
                             SLEEP 1500ms;
                             COMMIT;"
                        ),
                    )
                    .await
                })
            };
            tokio::time::sleep(Duration::from_millis(500)).await;
            let rapida = correr(&base, "UPDATE producto:uno SET stock -= 10").await;
            match lenta.await.expect("tarea") {
                Err(error) => {
                    rapida.expect("si la lenta chocó, la rápida quedó");
                    assert!(es_choque(&error), "falló por otra causa: {error}");
                    choques += 1;
                    nada_escrito_tras_choque(&base, vuelta).await;
                }
                Ok(()) => {
                    println!("CHOQUE vuelta {vuelta}: no se cruzaron, se repite");
                    preparar(&base, "DELETE venta; DELETE cargo;").await;
                }
            }
        }
        choques
    });
    println!("CHOQUE ({}): {choques} transacciones chocaron", modo());
    assert_eq!(
        choques, RONDAS_DE_CHOQUE,
        "no se alcanzó a provocar el choque"
    );

    con_la_base(&dir, |base| async move {
        assert_eq!(filas(&base, "venta").await, 0, "venta tras reabrir");
        assert_eq!(filas(&base, "cargo").await, 0, "cargo tras reabrir");
        preparar(&base, "CREATE venta:despues SET clave = 'k0'").await;
    });
}

async fn nada_escrito_tras_choque(base: &db::Db, vuelta: usize) {
    assert_eq!(filas(base, "venta").await, 0, "vuelta {vuelta}: venta");
    assert_eq!(filas(base, "cargo").await, 0, "vuelta {vuelta}: cargo");
    assert_eq!(
        numero(base, "SELECT VALUE stock FROM ONLY producto:uno").await,
        90,
        "vuelta {vuelta}: solo debía quedar la escritura que confirmó"
    );
}

// --- 2. Sumar a la misma fila sin candado ----------------------------------

struct Suma {
    confirmadas: i64,
    total: i64,
    choques: usize,
}

/// `TAREAS` tareas suman 1 a la misma fila. La que choca reintenta, así que cada
/// tarea termina con todas sus sumas confirmadas y el total debería calzar.
fn sumar_a_la_vez(sql: &'static str) -> Suma {
    let dir = carpeta();
    let (confirmadas, choques) = con_la_base(&dir, |base| async move {
        preparar(&base, "CREATE cuenta:una SET n = 0").await;
        let salida = Arc::new(Barrier::new(TAREAS));
        let tareas: Vec<_> = (0..TAREAS)
            .map(|_| {
                let (base, salida) = (base.clone(), salida.clone());
                tokio::spawn(async move {
                    let (mut confirmadas, mut choques) = (0i64, 0usize);
                    salida.wait().await;
                    while confirmadas < SUMAS_POR_TAREA as i64 {
                        match correr(&base, sql).await {
                            Ok(()) => confirmadas += 1,
                            Err(e) if es_choque(&e) => {
                                choques += 1;
                                tokio::task::yield_now().await;
                            }
                            Err(e) => panic!("falló por otra causa: {e}"),
                        }
                    }
                    (confirmadas, choques)
                })
            })
            .collect();
        let mut suma = (0, 0);
        for tarea in tareas {
            let (confirmadas, choques) = tarea.await.expect("tarea");
            suma = (suma.0 + confirmadas, suma.1 + choques);
        }
        suma
    });
    let total = con_la_base(&dir, |base| async move {
        numero(&base, "SELECT VALUE n FROM ONLY cuenta:una").await
    });
    Suma {
        confirmadas,
        total,
        choques,
    }
}

fn exigir_suma_exacta(nombre: &str, sql: &'static str) {
    let corridas = corridas();
    let (mut malas, mut perdidas) = (0, 0);
    for corrida in 1..=corridas {
        let inicio = Instant::now();
        let s = sumar_a_la_vez(sql);
        let faltan = s.confirmadas - s.total;
        println!(
            "SUMA {nombre} ({}) corrida {corrida}: confirmadas={} total={} perdidas={faltan} choques vistos={} en {} ms",
            modo(),
            s.confirmadas,
            s.total,
            s.choques,
            inicio.elapsed().as_millis()
        );
        if faltan != 0 {
            malas += 1;
            perdidas += faltan;
        }
    }
    println!(
        "SUMA {nombre} ({}) RESUMEN: {malas} de {corridas} corridas con pérdida, {perdidas} sumas perdidas de {}",
        modo(),
        corridas * TAREAS * SUMAS_POR_TAREA
    );
    assert_eq!(perdidas, 0, "sumas confirmadas que no quedaron");
}

#[test]
#[ignore = "surrealkv 0.9.3 pierde cerca del 15 % de las sumas confirmadas (40 % esperando al disco), medido el 2026-12-23; por eso el servidor usa candados"]
fn ocho_tareas_suman_a_la_misma_fila_y_el_total_calza() {
    exigir_suma_exacta("sola", "UPDATE cuenta:una SET n += 1");
}

/// La misma suma dentro de una transacción con varias filas, como una venta:
/// confirmar más filas toma más tiempo.
#[test]
#[ignore = "surrealkv 0.9.3 pierde cerca del 15 % de las sumas confirmadas (40 % esperando al disco), medido el 2026-12-23; por eso el servidor usa candados"]
fn ocho_ventas_a_la_vez_descuentan_todas() {
    exigir_suma_exacta(
        "con filas",
        "BEGIN;
         UPDATE cuenta:una SET n += 1;
         CREATE venta SET total = 1000;
         CREATE linea SET cantidad = 1;
         CREATE linea SET cantidad = 2;
         CREATE linea SET cantidad = 3;
         CREATE movimiento SET delta = -1;
         COMMIT;",
    );
}

// --- 3. Dos altas a la vez con la misma clave -------------------------------

struct Altas {
    /// Rondas en que las dos altas respondieron bien.
    dos_ganadoras: usize,
    /// Rondas que dejaron más de una fila con la misma clave.
    filas_repetidas: usize,
    /// Rondas en que ninguna quedó.
    ninguna: usize,
    choques: usize,
    rechazos: usize,
}

fn altas_a_la_vez(sql: fn(ronda: usize, lado: usize) -> String) -> Altas {
    let dir = carpeta();
    let (dos_ganadoras, choques, rechazos) = con_la_base(&dir, |base| async move {
        preparar(
            &base,
            "DEFINE TABLE alta SCHEMALESS;
             DEFINE INDEX alta_clave ON alta FIELDS clave UNIQUE;",
        )
        .await;
        let (mut dos_ganadoras, mut choques, mut rechazos) = (0, 0, 0);
        for ronda in 0..RONDAS_DE_CLAVES {
            let salida = Arc::new(Barrier::new(2));
            let lados: Vec<_> = (0..2)
                .map(|lado| {
                    let (base, salida) = (base.clone(), salida.clone());
                    let sql = sql(ronda, lado);
                    tokio::spawn(async move {
                        salida.wait().await;
                        correr(&base, &sql).await
                    })
                })
                .collect();
            let mut ganadoras = 0;
            for lado in lados {
                match lado.await.expect("tarea") {
                    Ok(()) => ganadoras += 1,
                    Err(e) if es_choque(&e) => choques += 1,
                    Err(e) if e.contains("already") => rechazos += 1,
                    Err(e) => panic!("falló por otra causa: {e}"),
                }
            }
            if ganadoras > 1 {
                dos_ganadoras += 1;
            }
        }
        (dos_ganadoras, choques, rechazos)
    });
    let por_clave = con_la_base(&dir, |base| async move {
        let mut respuesta = base
            .query("SELECT VALUE clave FROM alta")
            .await
            .expect("consulta");
        let claves: Vec<String> = respuesta.take(0).expect("claves");
        let mut por_clave = BTreeMap::<String, usize>::new();
        for clave in claves {
            *por_clave.entry(clave).or_default() += 1;
        }
        por_clave
    });
    Altas {
        dos_ganadoras,
        filas_repetidas: por_clave.values().filter(|n| **n > 1).count(),
        ninguna: RONDAS_DE_CLAVES - por_clave.len(),
        choques,
        rechazos,
    }
}

fn exigir_una_sola(nombre: &str, sql: fn(usize, usize) -> String) {
    let a = altas_a_la_vez(sql);
    println!(
        "ALTAS {nombre} ({}): {RONDAS_DE_CLAVES} rondas, dos ganadoras={} claves con más de una fila={} sin fila={} choques vistos={} rechazos={}",
        modo(),
        a.dos_ganadoras,
        a.filas_repetidas,
        a.ninguna,
        a.choques,
        a.rechazos
    );
    assert_eq!(a.ninguna, 0, "rondas sin ninguna fila");
    assert_eq!(a.filas_repetidas, 0, "claves con más de una fila");
    assert_eq!(
        a.dos_ganadoras, 0,
        "rondas en que las dos respondieron bien"
    );
}

/// Con la máquina tranquila salió bien en 400 rondas; con otra prueba al lado,
/// no. Por eso la clave sola no basta: quien la use necesita además un candado.
#[test]
#[ignore = "surrealkv 0.9.3 a veces no ve el choque: con la máquina cargada aceptó las dos en 2 de 200 rondas, medido el 2026-12-23"]
fn dos_altas_a_la_vez_con_la_misma_clave_unica_dejan_una_fila() {
    exigir_una_sola("clave única", |ronda, lado| {
        format!("CREATE alta SET clave = 'k{ronda}', lado = {lado}")
    });
}

/// Lo mismo con la clave como id de la fila. Aquí nunca hay dos
/// filas: si la base no ve el choque, la segunda pisa a la primera y las dos
/// responden bien.
#[test]
#[ignore = "surrealkv 0.9.3 a veces no ve el choque: con la máquina cargada aceptó las dos en 2 de 200 rondas, medido el 2026-12-23"]
fn dos_altas_a_la_vez_con_el_mismo_id_dejan_una_ganadora() {
    exigir_una_sola("mismo id", |ronda, lado| {
        format!("CREATE alta:k{ronda} SET clave = 'k{ronda}', lado = {lado}")
    });
}
