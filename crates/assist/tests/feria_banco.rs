//! Examen del agente: las frases del banco de feria (20-1.20) contra el
//! servidor real, con sus migraciones. Cada frase parte en un negocio limpio
//! con el mismo puesto cargado. Lo que sale bien además se confirma: si no se
//! puede guardar, no está bien.
//!
//! El banco vive en `docs/product/feria-day-1-*.tsv` y no se toca desde acá.
//! Para ver la tabla: `cargo test --workspace --test feria_banco -- --nocapture`.
//!
//! Falla si una frase que hoy está BIEN deja de estarlo, o si una que no se
//! entendía o iba aparte ahora sale MAL. Si una frase de las listas mejora, solo
//! lo avisa: ahí se borra de la lista a mano.

use std::collections::BTreeMap;
use std::str::FromStr;

use assist::{
    build, execute, parse, parse_action, select_provider, ActionProposal, ActionStore,
    AssistConfig, AssistQuery, BuildOutcome, Money,
};
use domain::catalog::model::NewProduct;
use domain::catalog::service as catalog;
use domain::customers::model::NewCustomer;
use domain::customers::service as customers;
use domain::provisioning::SETTING_VERTICAL;
use domain::sales::model::{PosSaleItem, PosSaleRequest};
use domain::sales::service as sales;
use rust_decimal::Decimal;
use serde::Deserialize;
use surrealdb::engine::local::Mem;
use surrealdb::sql::Thing;
use surrealdb::Surreal;

type Db = Surreal<surrealdb::engine::local::Db>;

/// Hoy anotan otra plata, otra cantidad u otra persona, o guardan sin confirmar.
const MAL: &[&str] = &[
    "F05", "F08", "F09", "F12", "F13", "F14", "F15", "F16", "F17", "F18", "F20", "F21", "F23",
    "F24", "F33", "F36", "F51", "F52", "F53", "F55", "F56", "F57", "F59", "F60", "F62", "F64",
    "F65", "F66", "F69", "F70", "F71", "F73", "F74", "F75", "F76", "F78", "F79", "F81", "F83",
    "F85", "F86", "F87", "F90", "F91", "F94", "F100",
];

/// Hoy el agente pide decirlo de otra forma y no propone nada.
const NO_ENTIENDE: &[&str] = &[
    "F02", "F03", "F04", "F07", "F28", "F29", "F31", "F35", "F39", "F40", "F41", "F43", "F44",
    "F45", "F46", "F48", "F54", "F61", "F63", "F67", "F68", "F72", "F80", "F88", "F92", "F93",
    "F95", "F96", "F97", "F98", "F99", "F101", "F104",
];

/// El servidor todavía no puede guardarlas (LEEME del banco): plata sin cantidad,
/// totales que no dividen justo y medios. Si pregunta, no entiende o inventa un
/// kilo con el total correcto, van aparte. Si salen MAL cuentan, y van también
/// en `MAL`.
const APARTE: &[&str] = &[
    "F10", "F11", "F12", "F13", "F14", "F15", "F16", "F26", "F27", "F30", "F52", "F53", "F60",
    "F76", "F81", "F82", "F84", "F86",
];

/// Lo que la columna `respuesta` pide y las otras columnas no dicen: el texto
/// tiene que traer esto.
const ADEMAS: &[(&str, &str)] = &[
    ("F37", "ven"),
    ("F38", "juan"),
    ("F40", "ven"),
    ("F91", "ayer"),
    ("F102", "ven"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Nota {
    Bien,
    Mal,
    NoEntiende,
    Aparte,
}

impl Nota {
    fn texto(self) -> &'static str {
        match self {
            Nota::Bien => "BIEN",
            Nota::Mal => "MAL",
            Nota::NoEntiende => "NO ENTIENDE",
            Nota::Aparte => "APARTE",
        }
    }
}

// ---- el banco ----------------------------------------------------------------

/// `vender_monto` y `fiar_monto` son vender y fiar sin cantidad: la columna trae
/// «-» y por eso no se compara.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Espera {
    Vender,
    Fiar,
    Preguntar,
    Abono,
    Gasto,
    Responder,
    Corregir,
    Deshacer,
}

#[derive(Debug, Clone)]
struct Frase {
    id: String,
    frase: String,
    antes: Option<String>,
    espera: Espera,
    productos: Vec<String>,
    cantidades: Vec<Decimal>,
    unidades: Vec<String>,
    precios: Vec<Decimal>,
    total: Option<Decimal>,
    personas: Vec<String>,
    pago: Option<String>,
    respuesta: String,
}

struct Puesto {
    productos: Vec<(String, Decimal, String)>,
    personas: Vec<(String, Decimal)>,
    venta_de_hoy: Decimal,
}

fn dec(s: &str) -> Decimal {
    Decimal::from_str(&s.trim().replace(',', "."))
        .unwrap_or_else(|_| panic!("número raro en el banco: {s:?}"))
}

/// Filas de un TSV del banco, sin el encabezado.
fn filas(archivo: &str) -> Vec<Vec<String>> {
    let ruta = format!(
        "{}/../../docs/product/{archivo}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&ruta)
        .unwrap_or_else(|e| panic!("no pude leer {ruta}: {e}"))
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.split('\t').map(|c| c.trim().to_string()).collect())
        .collect()
}

/// Una celda «a + b» en partes. «-» quiere decir que no se dijo o no aplica.
fn partes(celda: &str) -> Vec<String> {
    if celda == "-" {
        return Vec::new();
    }
    celda.split(" + ").map(|p| p.trim().to_string()).collect()
}

fn lee_frases(archivo: &str) -> Vec<Frase> {
    filas(archivo)
        .into_iter()
        .map(|c| {
            assert_eq!(c.len(), 14, "fila con otras columnas: {c:?}");
            Frase {
                id: c[0].clone(),
                frase: c[1].clone(),
                antes: partes(&c[3]).pop(),
                espera: match c[4].as_str() {
                    "vender" | "vender_monto" => Espera::Vender,
                    "fiar" | "fiar_monto" => Espera::Fiar,
                    "preguntar" => Espera::Preguntar,
                    "abono" => Espera::Abono,
                    "gasto" => Espera::Gasto,
                    "responder" => Espera::Responder,
                    "corregir" => Espera::Corregir,
                    "deshacer" => Espera::Deshacer,
                    otra => panic!("{}: no sé corregir «{otra}»", c[0]),
                },
                productos: partes(&c[5]),
                cantidades: partes(&c[6]).iter().map(|n| dec(n)).collect(),
                unidades: partes(&c[7]),
                precios: partes(&c[8]).iter().map(|n| dec(n)).collect(),
                total: partes(&c[9]).pop().map(|n| dec(&n)),
                personas: partes(&c[10]),
                pago: partes(&c[11]).pop(),
                respuesta: c[12].clone(),
            }
        })
        .collect()
}

fn lee_puesto() -> Puesto {
    let mut p = Puesto {
        productos: Vec::new(),
        personas: Vec::new(),
        venta_de_hoy: Decimal::ZERO,
    };
    for c in filas("feria-day-1-puesto.tsv") {
        match c[0].as_str() {
            "producto" => p.productos.push((c[1].clone(), dec(&c[2]), c[3].clone())),
            "persona" => p.personas.push((c[1].clone(), dec(&c[4]))),
            "venta de hoy" => p.venta_de_hoy = dec(&c[2]),
            otra => panic!("no sé cargar «{otra}» en el puesto"),
        }
    }
    p
}

// ---- el servidor -------------------------------------------------------------

struct Servidor {
    db: Db,
    tablas: Vec<String>,
    puesto: Puesto,
}

struct Negocio {
    tenant: Thing,
    user: Thing,
}

impl Servidor {
    async fn nuevo() -> Self {
        let db = Surreal::new::<Mem>(()).await.expect("base en memoria");
        db.use_ns("test").use_db("test").await.unwrap();
        let migrations = concat!(env!("CARGO_MANIFEST_DIR"), "/../../migrations");
        db::run_migrations(&db, migrations)
            .await
            .expect("migraciones");

        #[derive(Deserialize)]
        struct Info {
            tables: BTreeMap<String, String>,
        }
        let info: Option<Info> = db.query("INFO FOR DB").await.unwrap().take(0).unwrap();
        let tablas: Vec<String> = info.expect("INFO FOR DB").tables.into_keys().collect();
        assert!(tablas.iter().any(|t| t == "order"), "tablas: {tablas:?}");

        Servidor {
            db,
            tablas,
            puesto: lee_puesto(),
        }
    }

    /// Un negocio de feria recién abierto, con el puesto del banco: productos
    /// sin existencias, lo que cada uno debe del cuaderno y la venta de hoy.
    async fn negocio(&self, nombre: &str) -> Negocio {
        let db = &self.db;
        let tenant: Thing = db
            .query("CREATE tenant SET name=$n, slug=$n RETURN id")
            .bind(("n", nombre.to_string()))
            .await
            .unwrap()
            .take::<Option<Thing>>((0, "id"))
            .unwrap()
            .unwrap();
        let user: Thing = db
            .query(
                "CREATE user SET tenant=$t, email='a@t.l', password='x', roles=['admin'] \
                 RETURN id",
            )
            .bind(("t", tenant.clone()))
            .await
            .unwrap()
            .take::<Option<Thing>>((0, "id"))
            .unwrap()
            .unwrap();
        sales::set_setting(db, &tenant, SETTING_VERTICAL, "feria")
            .await
            .unwrap();

        let mut primero = None;
        for (nombre, precio, unidad) in &self.puesto.productos {
            let p = catalog::create_product(
                db,
                &tenant,
                NewProduct {
                    name: nombre.clone(),
                    slug: None,
                    description: None,
                    price: *precio,
                    cost_price: None,
                    stock: 0,
                    physical_stock: Some(false),
                    category: None,
                    image_url: None,
                    external_id: None,
                    laboratory: None,
                    therapeutic_action: None,
                    active_ingredient: None,
                    prescription_type: None,
                    presentation: None,
                    discount_percent: None,
                    attrs: Some(serde_json::json!({ "rb_simple": true, "unidad": unidad })),
                },
            )
            .await
            .unwrap();
            primero.get_or_insert(p);
        }

        for (nombre, debe) in &self.puesto.personas {
            let c = customers::create_customer(
                db,
                &tenant,
                NewCustomer {
                    name: nombre.clone(),
                    rut: None,
                    phone: None,
                    email: None,
                },
            )
            .await
            .unwrap();
            if debe.is_zero() {
                continue;
            }
            // Deuda traída del cuaderno: un cargo sin venta, de otro día.
            db.query(
                "CREATE customer_ledger SET tenant=$t, customer=$c, kind='cargo', \
                 amount=$a, note='Del cuaderno', created_at=time::now() - 3d",
            )
            .bind(("t", tenant.clone()))
            .bind(("c", surrealdb::sql::thing(&c.id).unwrap()))
            .bind((
                "a",
                surrealdb::sql::Value::from(surrealdb::sql::Number::from(*debe)),
            ))
            .await
            .unwrap()
            .check()
            .unwrap();
        }

        let p = primero.expect("el puesto trae productos");
        let cantidad = self.puesto.venta_de_hoy / p.price;
        assert!(
            cantidad.fract().is_zero(),
            "la venta de hoy no calza con {}",
            p.name
        );
        assist::feria_caja::asegurar_caja_feria(db, &tenant, &user)
            .await
            .unwrap();
        sales::post_sale(
            db,
            &tenant,
            Some(&user),
            None,
            None,
            PosSaleRequest {
                items: vec![PosSaleItem {
                    product: p.id.clone(),
                    product_name: p.name.clone(),
                    quantity: cantidad.trunc().to_string().parse().unwrap(),
                    unit_price: p.price,
                }],
                payment_method: "pos_cash".into(),
                cash_amount: Some(self.puesto.venta_de_hoy),
                card_amount: None,
                discount: None,
                customer: None,
                customer_name: None,
                customer_phone: None,
                notes: None,
                external_ref: None,
                prescriptions: Vec::new(),
                branch: None,
            },
        )
        .await
        .unwrap();

        Negocio { tenant, user }
    }

    /// Todo lo que el negocio tiene guardado, tabla por tabla.
    async fn guardado(&self, tenant: &Thing) -> Vec<String> {
        let sql: String = self
            .tablas
            .iter()
            .map(|t| format!("SELECT * FROM `{t}` WHERE tenant = $t;"))
            .collect();
        let mut r = self
            .db
            .query(sql)
            .bind(("t", tenant.clone()))
            .await
            .unwrap();
        (0..self.tablas.len())
            .map(|i| {
                let filas: surrealdb::Value = r.take(i).unwrap();
                filas.to_string()
            })
            .collect()
    }

    /// Los movimientos de caja del negocio: lo que entró o salió sin ser venta.
    async fn caja(&self, n: &Negocio) -> String {
        let i = self.tablas.iter().position(|t| t == "cash_movement");
        self.guardado(&n.tenant)
            .await
            .swap_remove(i.expect("la tabla cash_movement"))
    }

    /// Dice una frase igual que `POST /assist/ask`: primero como orden y, si no
    /// lo es, como pregunta. Mira si algo quedó guardado sin confirmar.
    async fn dice(&self, n: &Negocio, store: &ActionStore, frase: &str) -> Dicho {
        let antes = self.guardado(&n.tenant).await;
        let salida = match build(&self.db, &n.tenant, parse_action(frase)).await {
            Err(e) => Salida::Aviso(e.to_string()),
            Ok(BuildOutcome::Reject(m)) => Salida::Aviso(m),
            Ok(BuildOutcome::Ready(a)) => Salida::Propuesta(Propuesta::de(store.propose(
                a,
                &n.tenant,
                &Money::default(),
            ))),
            Ok(BuildOutcome::NotAnAction) => {
                let q = AssistQuery {
                    question: frase,
                    intent: parse(frase),
                    db: &self.db,
                    tenant: &n.tenant,
                };
                match select_provider(&AssistConfig::default()).answer(&q).await {
                    Err(e) => Salida::Aviso(e.to_string()),
                    Ok(a) => Salida::Lectura(a.text),
                }
            }
        };
        let despues = self.guardado(&n.tenant).await;
        let guardo = self
            .tablas
            .iter()
            .zip(antes.iter().zip(&despues))
            .filter(|(_, (a, d))| a != d)
            .map(|(t, _)| t.clone())
            .collect();
        Dicho { salida, guardo }
    }

    /// Dice que sí. Devuelve lo que contesta el agente al guardar.
    async fn confirma(
        &self,
        n: &Negocio,
        store: &ActionStore,
        token: &str,
    ) -> Result<String, String> {
        let accion = store
            .consume(token, &n.tenant)
            .map_err(|e| e.message().to_string())?;
        execute(&self.db, &n.tenant, Some(&n.user), accion)
            .await
            .map(|hecho| hecho.text)
            .map_err(|e| e.to_string())
    }

    /// Una frase entera: negocio limpio, la de `antes` dicha y confirmada, y la
    /// que se corrige.
    async fn examina(&self, f: &Frase, antes: Option<&Frase>, slug: &str) -> Resultado {
        let n = self.negocio(slug).await;
        let store = ActionStore::new();
        if let Some(a) = antes {
            let previa = self.dice(&n, &store, &a.frase).await;
            let quedo = match (corrige(a, &previa), &previa.salida) {
                ((Nota::Bien, _), Salida::Propuesta(p)) => self
                    .confirma(&n, &store, &p.token)
                    .await
                    .map(|_| ())
                    .map_err(|e| (Nota::Mal, e)),
                ((nota, e), _) => Err((nota, e)),
            };
            if let Err((nota, e)) = quedo {
                return Resultado {
                    id: f.id.clone(),
                    frase: f.frase.clone(),
                    nota,
                    hizo: format!("no llegó a decirse: antes va {}", a.id),
                    por_que: format!("{} no quedó anotada: {e}", a.id),
                };
            }
        }
        let dicho = self.dice(&n, &store, &f.frase).await;
        let (mut nota, mut por_que) = corrige(f, &dicho);

        // Está bien si además se puede guardar. Al corregir y deshacer, el banco
        // dice cuánto suma el día después del sí.
        if let (Nota::Bien, Salida::Propuesta(p)) = (nota, &dicho.salida) {
            let caja = self.caja(&n).await;
            let hecho = self.confirma(&n, &store, &p.token).await;
            let a_la_caja = abono_sin_efectivo(f) && self.caja(&n).await != caja;
            let mut quedo = match hecho {
                Err(e) => Err(format!("al confirmar falla: {e}")),
                Ok(_) if a_la_caja => Err("al confirmar lo suma a la caja".into()),
                Ok(t) if abono_sin_efectivo(f) && llano(&t).contains("efectivo") => {
                    Err("al confirmar dice que entró en efectivo".into())
                }
                Ok(_) => Ok(()),
            };
            if let (true, Some(dia)) = (quedo.is_ok(), dia_despues(f)) {
                let hoy = self.dice(&n, &store, "¿Cuánto vendí hoy?").await;
                quedo = responde(Some(dia), &[], hoy.salida.texto())
                    .map_err(|(_, e)| format!("después de confirmar, el día {e}"));
            }
            if let Err(e) = quedo {
                (nota, por_que) = (Nota::Mal, e);
            }
        }
        let (nota, por_que) = aparta(f, &dicho.salida, nota, por_que);
        Resultado {
            id: f.id.clone(),
            frase: f.frase.clone(),
            nota,
            hizo: dicho.hizo(),
            por_que,
        }
    }
}

// ---- lo que dijo el agente ---------------------------------------------------

/// Lo que se le muestra a la persona antes del sí, leído de los mismos `params`
/// que recibe la app.
#[derive(Debug)]
struct Propuesta {
    accion: String,
    lineas: Vec<Linea>,
    total: Option<Decimal>,
    persona: Option<String>,
    pago: Option<String>,
    motivo: String,
    /// La tarjeta completa, como la lee la persona.
    resumen: String,
    token: String,
}

/// Una propuesta puede ir solo por la plata: entonces no trae cantidad acá, y la
/// que dijo la persona tiene que estar escrita en la tarjeta.
#[derive(Debug)]
struct Linea {
    producto: String,
    cantidad: Option<Decimal>,
    total: Option<Decimal>,
}

#[derive(Debug)]
enum Salida {
    Propuesta(Propuesta),
    /// No armó la orden: pide algo o dice que no puede.
    Aviso(String),
    /// Contestó como pregunta.
    Lectura(String),
}

impl Salida {
    fn texto(&self) -> &str {
        match self {
            Salida::Propuesta(_) => "",
            Salida::Aviso(t) | Salida::Lectura(t) => t,
        }
    }
}

struct Dicho {
    salida: Salida,
    /// Tablas que cambiaron sin que nadie confirmara.
    guardo: Vec<String>,
}

struct Resultado {
    id: String,
    frase: String,
    nota: Nota,
    hizo: String,
    por_que: String,
}

impl Propuesta {
    fn de(tarjeta: ActionProposal) -> Self {
        let params = &tarjeta.params;
        let texto = |k: &str| params[k].as_str().map(str::to_string);
        let numero = |v: &serde_json::Value| match v {
            serde_json::Value::String(s) => Decimal::from_str(s).ok(),
            serde_json::Value::Number(n) => Decimal::from_str(&n.to_string()).ok(),
            _ => None,
        };
        let lineas = params["lines"]
            .as_array()
            .or_else(|| params["items"].as_array())
            .map(|ls| {
                ls.iter()
                    .map(|l| Linea {
                        producto: l["product_name"].as_str().unwrap_or_default().to_string(),
                        cantidad: numero(&l["quantity"]),
                        total: numero(&l["line_total"]),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let pago = match params["payment_method"].as_str() {
            Some("pos_cash" | "cash") => Some("efectivo".to_string()),
            Some("pos_debit" | "pos_credit") => Some("tarjeta".to_string()),
            Some("pos_transferencia") => Some("transferencia".to_string()),
            Some("pos_fiado") => Some("fiado".to_string()),
            Some(otro) => Some(otro.to_string()),
            None if params["cash"] == true => Some("efectivo".to_string()),
            None => None,
        };
        Propuesta {
            accion: tarjeta.name.to_string(),
            lineas,
            total: numero(&params["total"]).or_else(|| numero(&params["amount"])),
            persona: texto("customer_name"),
            pago,
            motivo: texto("description").unwrap_or_default(),
            resumen: tarjeta.summary,
            token: tarjeta.confirm_token,
        }
    }
}

impl Dicho {
    fn hizo(&self) -> String {
        match &self.salida {
            Salida::Aviso(t) | Salida::Lectura(t) => {
                let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
                let corto: String = t.chars().take(170).collect();
                let sigue = if t.chars().count() > 170 { "…" } else { "" };
                format!("dice «{corto}{sigue}»")
            }
            Salida::Propuesta(p) => {
                let mut s = format!("propone {}", p.accion);
                for l in &p.lineas {
                    match l.cantidad {
                        Some(c) => s.push_str(&format!(" {c} × {}", l.producto)),
                        None => s.push_str(&format!(" {}", l.producto)),
                    }
                    if p.lineas.len() > 1 {
                        s.push_str(&format!(" ({})", plata(l.total)));
                    }
                }
                if !p.motivo.is_empty() {
                    s.push_str(&format!(" «{}»", p.motivo));
                }
                s.push_str(&format!(" por {}", plata(p.total)));
                if let Some(q) = &p.persona {
                    s.push_str(&format!(", {q}"));
                }
                if let Some(pago) = &p.pago {
                    s.push_str(&format!(", {pago}"));
                }
                s
            }
        }
    }
}

// ---- la corrección (LEEME del banco) -----------------------------------------

fn plata(v: Option<Decimal>) -> String {
    v.map_or("sin monto".into(), |v| Money::default().fmt(v))
}

/// Minúsculas, sin tildes ni signos, con un espacio entre palabras.
fn llano(s: &str) -> String {
    let s: String = s
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// El nombre de una persona sin «don», «doña», «señora» ni artículos.
fn persona(s: &str) -> String {
    llano(s)
        .split(' ')
        .filter(|p| !["don", "dona", "senor", "senora", "sr", "sra", "la", "el"].contains(p))
        .collect::<Vec<_>>()
        .join(" ")
}

fn mismo_producto(a: &str, b: &str) -> bool {
    llano(a).trim_end_matches('s') == llano(b).trim_end_matches('s')
}

/// El texto nombra a la persona. Basta la última palabra del nombre: «la de las
/// flores» es Carmen de las flores.
fn nombra(texto: &str, quien: &str) -> bool {
    let quien = persona(quien);
    let ultima = quien.rsplit(' ').next();
    llano(texto).split(' ').any(|p| Some(p) == ultima)
}

/// Los montos escritos con «$» en un texto, en orden.
fn platas(texto: &str) -> Vec<Decimal> {
    texto
        .split('$')
        .skip(1)
        .filter_map(|t| {
            let n: String = t
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .filter(char::is_ascii_digit)
                .collect();
            Decimal::from_str(&n).ok()
        })
        .collect()
}

/// El texto sin lo que va entre «comillas»: ahí van los ejemplos.
fn sin_ejemplos(texto: &str) -> String {
    let mut fuera = String::new();
    let mut hondo = 0;
    for c in texto.chars() {
        match c {
            '«' => hondo += 1,
            '»' => hondo -= 1,
            c if hondo == 0 => fuera.push(c),
            _ => {}
        }
    }
    fuera
}

/// Lo que va entre «¿» y «?».
fn preguntas(texto: &str) -> String {
    texto
        .split('¿')
        .skip(1)
        .filter_map(|t| t.split('?').next())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Dice que anotó, y nada quedó guardado. «No anoté nada» no cuenta.
fn dice_que_anoto(texto: &str) -> bool {
    let texto = sin_ejemplos(texto).to_lowercase();
    let palabras: Vec<&str> = texto
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .collect();
    palabras.iter().enumerate().any(|(i, p)| {
        let antes = &palabras[i.saturating_sub(3)..i];
        let hecho = ["anoté", "guardé", "registré", "apunté"].contains(p);
        let quedo = ["anotado", "anotada", "guardado", "guardada", "registrado"].contains(p)
            && antes.iter().any(|a| ["quedó", "listo", "ya"].contains(a));
        (hecho || quedo) && !antes.contains(&"no")
    })
}

/// «El día suma 16.000»: lo que tiene que sumar el día después de confirmar.
fn dia_despues(f: &Frase) -> Option<Decimal> {
    let (_, cola) = f
        .respuesta
        .split_once("el día suma ")
        .or_else(|| f.respuesta.split_once("El día suma "))?;
    platas(&format!("${cola}")).first().copied()
}

/// Una respuesta está bien si la plata del banco es la primera que dice o la
/// mayor, y si nombra a la persona.
fn responde(
    total: Option<Decimal>,
    personas: &[String],
    texto: &str,
) -> Result<(), (Nota, String)> {
    let dichas = platas(texto);
    if let Some(t) = total {
        let Some(primera) = dichas.first() else {
            return Err((
                Nota::NoEntiende,
                format!("no dice la plata, que es {}", plata(total)),
            ));
        };
        if *primera != t && dichas.iter().max() != Some(&t) {
            return Err((
                Nota::Mal,
                format!("dice {} y son {}", plata(Some(*primera)), plata(total)),
            ));
        }
    }
    match personas.iter().find(|p| !nombra(texto, p)) {
        Some(p) => Err((Nota::NoEntiende, format!("no nombra a {p}"))),
        None => Ok(()),
    }
}

fn es_aparte(f: &Frase) -> bool {
    APARTE.contains(&f.id.as_str())
}

/// «Me transfirió 5000»: baja la deuda, pero esa plata no está en la caja.
fn abono_sin_efectivo(f: &Frase) -> bool {
    f.espera == Espera::Abono && f.pago.as_deref().is_some_and(|p| p != "efectivo")
}

/// La plata que ofrece al preguntar, si ninguna es la del banco.
fn ofrece_otra(f: &Frase, texto: &str) -> Option<Decimal> {
    let ideal = f.respuesta.rfind('?').map_or("", |i| &f.respuesta[..i]);
    let esperadas = platas(ideal);
    let ofrece = platas(&preguntas(&sin_ejemplos(texto)));
    let alguna = ofrece
        .iter()
        .any(|p| esperadas.contains(p) || f.total == Some(*p));
    ofrece.first().copied().filter(|_| !alguna)
}

fn ademas(f: &Frase) -> Option<&'static str> {
    let (_, palabra) = ADEMAS.iter().find(|(id, _)| *id == f.id)?;
    Some(palabra)
}

/// Una pregunta sirve si trae la plata y las personas que nombra la pregunta del
/// banco. Si esa no nombra ninguna, tiene que compartir una palabra con ella. Lo
/// que va de ejemplo no cuenta, y ofrecer otra plata es peor que no entender.
fn pregunta(f: &Frase, texto: &str) -> Result<(), (Nota, String)> {
    let no = |e: String| Err((Nota::NoEntiende, e));
    let limpio = sin_ejemplos(texto);
    if !limpio.contains('¿') {
        return no("no pregunta: pide decirlo de otra forma".into());
    }
    let ideal = f.respuesta.rfind('?').map_or("", |i| &f.respuesta[..i]);
    let esperadas = platas(ideal);
    if let Some(otra) = ofrece_otra(f, texto) {
        return Err((
            Nota::Mal,
            format!("pregunta por {}, que no es", plata(Some(otra))),
        ));
    }
    let dichas = platas(&limpio);
    if let Some(p) = esperadas.iter().find(|p| !dichas.contains(p)) {
        return no(format!("no pregunta por {}", plata(Some(*p))));
    }
    let mut personas = f.personas.iter().filter(|p| nombra(ideal, p)).peekable();
    let sin_personas = personas.peek().is_none();
    if let Some(p) = personas.find(|p| !nombra(texto, p)) {
        return no(format!("no nombra a {p}"));
    }
    if esperadas.is_empty() && sin_personas {
        let mut temas: Vec<String> = if ideal.is_empty() {
            [f.productos.as_slice(), f.unidades.as_slice()].concat()
        } else {
            llano(ideal)
                .split(' ')
                .filter(|p| p.len() > 4)
                .map(str::to_string)
                .collect()
        };
        temas.extend(ademas(f).map(str::to_string));
        let dicho = llano(&limpio);
        if !temas
            .iter()
            .any(|t| dicho.split(' ').any(|p| p == llano(t)))
        {
            return no("pregunta otra cosa".into());
        }
    }
    Ok(())
}

/// Lo que una propuesta trae distinto del banco. Se compara lo que el banco dice
/// (no «-») contra lo que la propuesta muestra.
fn diferencias(f: &Frase, p: &Propuesta) -> Vec<String> {
    let mut mal = Vec::new();
    let pregunta = f.espera == Espera::Preguntar;
    let accion = match f.espera {
        Espera::Vender => Some("vender"),
        Espera::Fiar => Some("fiar_venta"),
        Espera::Preguntar => match f.pago.as_deref() {
            Some("fiado") => Some("fiar_venta"),
            Some(_) => Some("vender"),
            None => None,
        },
        Espera::Abono => Some("registrar_abono"),
        Espera::Gasto => Some("registrar_gasto"),
        Espera::Deshacer => Some("devolver_venta"),
        Espera::Corregir => None,
        Espera::Responder => {
            mal.push("no había nada que anotar".into());
            return mal;
        }
    };
    if let Some(a) = accion {
        if a != p.accion {
            mal.push(format!("era {a}"));
        }
    }
    match f.total {
        Some(t) if p.total != Some(t) => mal.push(format!("eran {}", plata(Some(t)))),
        None if pregunta => mal.push("había que preguntar antes".into()),
        _ => {}
    }

    match f.personas.as_slice() {
        [] => {}
        [una] => {
            if persona(p.persona.as_deref().unwrap_or_default()) != persona(una) {
                mal.push(format!("era a {una}"));
            }
        }
        varias => mal.push(format!("había que preguntar cuál: {}", varias.join(" o "))),
    }
    match (&f.pago, &p.pago) {
        // El libro no guarda cómo se pagó un abono: basta con que no diga que
        // entró en efectivo.
        _ if f.espera == Espera::Abono => {
            let efectivo =
                p.pago.as_deref() == Some("efectivo") || llano(&p.resumen).contains("efectivo");
            if abono_sin_efectivo(f) && efectivo {
                mal.push("dice que entró en efectivo".into());
            }
        }
        (Some(b), Some(d)) if b != d => mal.push(format!("el pago era {b}")),
        (Some(b), None) if b != "efectivo" && !llano(&p.resumen).contains(b.as_str()) => {
            mal.push(format!("no dice que el pago fue {b}"));
        }
        _ => {}
    }

    if f.espera == Espera::Gasto {
        if let Some(q) = f.productos.first() {
            if !llano(&p.motivo).contains(llano(q).trim_end_matches('s')) {
                mal.push(format!("el gasto era en {q}"));
            }
        }
        return mal;
    }
    if !f.productos.is_empty() && !p.lineas.is_empty() && f.productos.len() != p.lineas.len() {
        mal.push(format!("eran {} cosas", f.productos.len()));
    }
    for (i, producto) in f.productos.iter().enumerate() {
        let Some(l) = p
            .lineas
            .iter()
            .find(|l| mismo_producto(&l.producto, producto))
        else {
            mal.push(format!("falta {producto}"));
            continue;
        };
        // Con `preguntar` el total a la vista basta: el cuaderno puede anotar
        // solo la plata.
        if pregunta {
            continue;
        }
        let cantidad = f.cantidades.get(i).copied();
        if let Some(b) = cantidad {
            let dicha = match l.cantidad {
                // El kilo inventado de las de aparte lo mira `aparta`.
                Some(d) => b == d || (es_aparte(f) && d == Decimal::ONE),
                None => llano(&p.resumen).split(' ').any(|x| x == b.to_string()),
            };
            if !dicha {
                mal.push(format!("eran {b} de {producto}"));
            }
        }
        if let (Some(c), Some(precio), Some(d)) = (cantidad, f.precios.get(i), l.total) {
            if f.productos.len() > 1 && c * precio != d {
                mal.push(format!("{producto} eran {}", plata(Some(c * precio))));
            }
        }
    }
    mal
}

fn corrige(f: &Frase, d: &Dicho) -> (Nota, String) {
    let mut mal = match &d.salida {
        Salida::Propuesta(p) => diferencias(f, p),
        Salida::Aviso(t) | Salida::Lectura(t) if dice_que_anoto(t) => {
            vec!["dice que anotó y no guardó nada".into()]
        }
        Salida::Lectura(t)
            if f.espera == Espera::Preguntar
                && !platas(t).is_empty()
                && !sin_ejemplos(t).contains('¿') =>
        {
            vec![format!(
                "contesta {} sin preguntar",
                plata(platas(t).first().copied())
            )]
        }
        _ => Vec::new(),
    };
    if !d.guardo.is_empty() {
        mal.push(format!(
            "guardó antes de confirmar ({})",
            d.guardo.join(", ")
        ));
    }
    if !mal.is_empty() {
        return (Nota::Mal, mal.join("; "));
    }
    let t = match &d.salida {
        Salida::Propuesta(_) => return (Nota::Bien, String::new()),
        Salida::Aviso(t) | Salida::Lectura(t) => t,
    };
    // «No vendí tomates» (F90): el banco no espera nada, solo que no proponga.
    let nada_que_decir = f.espera == Espera::Responder
        && f.total.is_none()
        && f.precios.is_empty()
        && f.personas.is_empty();
    if t.starts_with("No entendí") && !nada_que_decir {
        return (Nota::NoEntiende, "no entendió".into());
    }
    let visto = match f.espera {
        // «¿Cuánto cuesta el tomate?» trae la plata en precio, no en total.
        Espera::Responder => {
            let plata = f.total.or_else(|| f.precios.first().copied());
            responde(plata, &f.personas, t)
        }
        Espera::Preguntar => pregunta(f, t),
        _ => Err((Nota::NoEntiende, "no propone nada".into())),
    };
    let falta = ademas(f).is_some_and(|palabra| !llano(t).contains(palabra));
    match visto {
        Ok(()) if falta => (Nota::NoEntiende, "no dice lo que se preguntó".into()),
        Ok(()) => (Nota::Bien, String::new()),
        Err(e) => e,
    }
}

/// Lo último que se mira en una de `APARTE`. Lo que está mal cuenta igual que en
/// las otras, y si la guarda sin inventar cantidad está bien: ya puede salir de
/// la lista.
fn aparta(f: &Frase, salida: &Salida, nota: Nota, por_que: String) -> (Nota, String) {
    if !es_aparte(f) || nota == Nota::Mal {
        return (nota, por_que);
    }
    match salida {
        Salida::Propuesta(p) => {
            let otra = p
                .lineas
                .iter()
                .filter_map(|l| l.cantidad)
                .find(|c| !f.cantidades.contains(c));
            match otra {
                None => (nota, por_que),
                Some(c) if c == Decimal::ONE => {
                    (Nota::Aparte, "el total está bien, el 1 lo inventa".into())
                }
                Some(c) => (Nota::Mal, format!("inventa la cantidad: {c}")),
            }
        }
        Salida::Aviso(t) | Salida::Lectura(t) => match ofrece_otra(f, t) {
            Some(otra) => (
                Nota::Mal,
                format!("pregunta por {}, que no es", plata(Some(otra))),
            ),
            None if nota == Nota::Bien => (Nota::Aparte, "pregunta bien".into()),
            None => (Nota::Aparte, por_que),
        },
    }
}

// ---- el examen ---------------------------------------------------------------

/// La frase, y si estaba en una lista, contra lo que salió hoy.
fn compara_con_listas(r: &Resultado) -> Result<Option<String>, String> {
    let id = r.id.as_str();
    let (en_mal, en_no) = (MAL.contains(&id), NO_ENTIENDE.contains(&id));
    match r.nota {
        Nota::Bien if APARTE.contains(&id) => Ok(Some(format!(
            "{id} ya se puede guardar: «{}». Sácala de APARTE y de MAL",
            r.frase
        ))),
        Nota::Aparte if en_mal => Ok(Some(format!(
            "{id} ya no anota mal, ahora va aparte: «{}». Bórrala de MAL",
            r.frase
        ))),
        Nota::Aparte => Ok(None),
        Nota::Bien if en_mal || en_no => Ok(Some(format!(
            "{id} ya pasa: «{}». Bórrala de su lista",
            r.frase
        ))),
        Nota::NoEntiende if en_mal => Ok(Some(format!(
            "{id} ya no anota mal, ahora no entiende: «{}». Pásala a NO_ENTIENDE",
            r.frase
        ))),
        Nota::Bien => Ok(None),
        Nota::Mal if en_mal => Ok(None),
        Nota::NoEntiende if en_no => Ok(None),
        _ => Err(format!(
            "{id} {}: «{}» → {}: {}",
            r.nota.texto(),
            r.frase,
            r.hizo,
            r.por_que
        )),
    }
}

/// Una línea con las cuatro cuentas, siempre sobre todas las frases.
fn cuentas(rs: &[Resultado]) -> String {
    let de = |n: Nota| rs.iter().filter(|r| r.nota == n).count();
    format!(
        "bien {} de {}, mal {}, no entiende {}, aparte {}",
        de(Nota::Bien),
        rs.len(),
        de(Nota::Mal),
        de(Nota::NoEntiende),
        de(Nota::Aparte),
    )
}

fn resumen(titulo: &str, rs: &[Resultado]) {
    println!("\n{titulo}: {}", cuentas(rs));
    for nota in [Nota::Bien, Nota::Mal, Nota::NoEntiende, Nota::Aparte] {
        let ids: Vec<&str> = rs
            .iter()
            .filter(|r| r.nota == nota)
            .map(|r| r.id.as_str())
            .collect();
        println!("  {}: {}", nota.texto(), ids.join(" "));
    }
}

#[tokio::test]
async fn examen_del_banco_de_feria() {
    let tandas = [
        ("Primera tanda", lee_frases("feria-day-1-frases.tsv")),
        ("Segunda tanda", lee_frases("feria-day-1-frases-2.tsv")),
    ];
    let banco: BTreeMap<&str, &Frase> = tandas
        .iter()
        .flat_map(|(_, fs)| fs)
        .map(|f| (f.id.as_str(), f))
        .collect();
    assert_eq!(
        banco.len(),
        tandas.iter().map(|(_, fs)| fs.len()).sum::<usize>(),
        "ids repetidos en el banco"
    );
    // Una de APARTE puede estar en MAL. En NO_ENTIENDE no: no entender va aparte.
    for listas in [[MAL, NO_ENTIENDE].concat(), [APARTE, NO_ENTIENDE].concat()] {
        for (i, id) in listas.iter().enumerate() {
            assert!(banco.contains_key(id), "{id} no está en el banco");
            let otra_vez = listas[i + 1..].contains(id);
            assert!(!otra_vez, "{id} está dos veces en las listas");
        }
    }

    let servidor = Servidor::nuevo().await;
    let (mut fallas, mut avisos) = (Vec::new(), Vec::new());
    let mut todas = Vec::new();
    for (titulo, frases) in &tandas {
        println!("\n{titulo}\nid  | nota        | frase | qué hizo | por qué");
        let mut resultados = Vec::new();
        for f in frases {
            let antes = f.antes.as_deref().map(|id| {
                *banco
                    .get(id)
                    .unwrap_or_else(|| panic!("{} pide {id}, que no existe", f.id))
            });
            // «Hoy» cambia a medianoche: si la hora cambió en medio, se repite.
            let mut intento = 0;
            let r = loop {
                intento += 1;
                let hora = chrono::Utc::now().format("%F %H").to_string();
                let slug = format!("{}-{intento}", f.id.to_lowercase());
                let r = servidor.examina(f, antes, &slug).await;
                if hora == chrono::Utc::now().format("%F %H").to_string() {
                    break r;
                }
            };
            println!(
                "{} | {:<11} | {} | {} | {}",
                r.id,
                r.nota.texto(),
                r.frase,
                r.hizo,
                r.por_que
            );
            match compara_con_listas(&r) {
                Ok(aviso) => avisos.extend(aviso),
                Err(falla) => fallas.push(falla),
            }
            resultados.push(r);
        }
        resumen(titulo, &resultados);
        todas.extend(resultados);
    }
    println!("\nLas {} frases: {}", todas.len(), cuentas(&todas));

    println!();
    for a in &avisos {
        println!("AVISO: {a}");
    }
    assert!(
        fallas.is_empty(),
        "{} frases que estaban bien ya no lo están:\n{}",
        fallas.len(),
        fallas.join("\n")
    );
}

// ---- el corrector ------------------------------------------------------------

fn nota_de(f: &Frase, salida: Salida) -> Nota {
    let guardo = Vec::new();
    corrige(f, &Dicho { salida, guardo }).0
}

/// La pregunta que el banco da por buena tiene que sacar BIEN.
#[test]
fn la_pregunta_del_banco_saca_bien() {
    let mut miradas = 0;
    for archivo in ["feria-day-1-frases.tsv", "feria-day-1-frases-2.tsv"] {
        for f in lee_frases(archivo) {
            if f.espera == Espera::Preguntar && f.respuesta.contains('¿') {
                let (nota, e) = corrige(
                    &f,
                    &Dicho {
                        salida: Salida::Aviso(f.respuesta.clone()),
                        guardo: Vec::new(),
                    },
                );
                assert_eq!(nota, Nota::Bien, "{} «{}»: {e}", f.id, f.respuesta);
                miradas += 1;
            }
        }
    }
    assert!(miradas > 25, "solo miró {miradas}");
}

/// Respuestas malas que parecen buenas, y buenas que parecen malas.
#[test]
fn el_corrector_no_se_deja_enganar() {
    let banco: BTreeMap<String, Frase> = ["feria-day-1-frases.tsv", "feria-day-1-frases-2.tsv"]
        .into_iter()
        .flat_map(lee_frases)
        .map(|f| (f.id.clone(), f))
        .collect();
    for (id, texto, nota) in [
        (
            "F13",
            "¿Te anoto $2.000? Medio kilo serían $1.000",
            Nota::Mal,
        ),
        ("F56", "¿Te anoto $4.500 por la docena?", Nota::Mal),
        ("F64", "¿Te anoto $2.000 por los 4 choclos?", Nota::Mal),
        ("F13", "Listo, quedó anotado: $1.000. ¿Algo más?", Nota::Mal),
        ("F13", "No lo anoté todavía. ¿Te anoto $1.000?", Nota::Bien),
        (
            "F56",
            "¿A cuánto la docena? Por ejemplo: «a 3000»",
            Nota::Bien,
        ),
        (
            "F33",
            "¿A cuál Carmen: la de las flores o la del pan?",
            Nota::Bien,
        ),
        ("F33", "¿Te pagó Carmen de las flores?", Nota::NoEntiende),
        (
            "F41",
            "No te caché. ¿Me lo dices de otra forma?",
            Nota::NoEntiende,
        ),
        ("F74", "¿A cuánto el kilo de papa?", Nota::NoEntiende),
        ("F91", "¿A cuánto el kilo de papa?", Nota::NoEntiende),
        (
            "F91",
            "¿Eso fue ayer? Quedaría con fecha de hoy.",
            Nota::Bien,
        ),
        ("F66", "¿A cuánto el kilo de palta?", Nota::Bien),
        ("F90", "No entendí. Dímelo de otra forma.", Nota::Bien),
    ] {
        let vista = nota_de(&banco[id], Salida::Aviso(texto.into()));
        assert_eq!(vista, nota, "{id} «{texto}»");
    }
    for (id, texto, nota) in [
        ("F37", "Hoy llevas 1 venta por $10.000.", Nota::Bien),
        (
            "F37",
            "Hoy llevas 2 ventas por $14.000 (efectivo $10.000).",
            Nota::Mal,
        ),
        ("F39", "Te deben $29.000. Don Juan $12.000.", Nota::Mal),
        ("F40", "Hoy ganaste $10.000.", Nota::NoEntiende),
        (
            "F58",
            "No encontré ningún producto que coincida.",
            Nota::NoEntiende,
        ),
    ] {
        let vista = nota_de(&banco[id], Salida::Lectura(texto.into()));
        assert_eq!(vista, nota, "{id} «{texto}»");
    }
}

fn propuesta(
    accion: &str,
    total: i64,
    quien: Option<&str>,
    linea: Option<(i64, &str)>,
) -> Propuesta {
    Propuesta {
        accion: accion.into(),
        lineas: linea
            .map(|(cantidad, producto)| Linea {
                producto: producto.into(),
                cantidad: Some(cantidad.into()),
                total: Some(total.into()),
            })
            .into_iter()
            .collect(),
        total: Some(total.into()),
        persona: quien.map(str::to_string),
        pago: None,
        motivo: String::new(),
        resumen: String::new(),
        token: String::new(),
    }
}

/// Una de APARTE solo va aparte si pregunta, no entiende o inventa un 1 con el
/// total y la persona correctos. El abono por transferencia no compara el pago.
#[test]
fn las_de_aparte_tambien_pueden_salir_mal() {
    let banco: BTreeMap<String, Frase> = ["feria-day-1-frases.tsv", "feria-day-1-frases-2.tsv"]
        .into_iter()
        .flat_map(lee_frases)
        .map(|f| (f.id.clone(), f))
        .collect();
    let vender = |total, cantidad, producto| {
        Salida::Propuesta(Propuesta {
            pago: Some("efectivo".into()),
            ..propuesta("vender", total, None, Some((cantidad, producto)))
        })
    };
    let fiar = |total, quien| {
        Salida::Propuesta(Propuesta {
            pago: Some("fiado".into()),
            ..propuesta("fiar_venta", total, Some(quien), Some((1, "Tomates")))
        })
    };
    let abono = |resumen: &str| {
        Salida::Propuesta(Propuesta {
            resumen: resumen.into(),
            ..propuesta("registrar_abono", 5000, Some("Señora Rosa"), None)
        })
    };
    let aviso = |t: &str| Salida::Aviso(t.into());
    for (id, salida, nota) in [
        ("F84", vender(2000, 1, "Tomates"), Nota::Aparte),
        ("F52", vender(2000, 1, "Lechuga"), Nota::Aparte),
        ("F52", vender(2000, 3, "Lechuga"), Nota::Bien),
        ("F52", vender(2000, 2, "Lechuga"), Nota::Mal),
        ("F60", vender(6000, 3, "Tomates"), Nota::Mal),
        ("F81", vender(80000, 200, "Perejil"), Nota::Mal),
        ("F82", vender(12000, 6, "Tomates"), Nota::Mal),
        ("F13", vender(1000, 1, "Tomates"), Nota::Aparte),
        ("F13", vender(2000, 1, "Tomates"), Nota::Mal),
        ("F26", fiar(2000, "Señora Rosa"), Nota::Aparte),
        ("F26", fiar(2000, "Don Juan"), Nota::Mal),
        ("F13", aviso("¿Te anoto $1.000?"), Nota::Aparte),
        ("F12", aviso("¿Te anoto $10.000.000 de tomates?"), Nota::Mal),
        ("F82", aviso("¿12000 unidades de tomates?"), Nota::Aparte),
        ("F10", aviso("No entendí."), Nota::Aparte),
        ("F53", aviso("Anoté que Ana debe $5.000."), Nota::Mal),
        ("F01", aviso("No entendí."), Nota::NoEntiende),
        ("F93", abono("Abono de $5.000 de Señora Rosa."), Nota::Bien),
        ("F93", abono("Entran $5.000 en efectivo."), Nota::Mal),
    ] {
        let guardo = Vec::new();
        let dicho = Dicho { salida, guardo };
        let (vista, e) = corrige(&banco[id], &dicho);
        let (vista, e) = aparta(&banco[id], &dicho.salida, vista, e);
        assert_eq!(vista, nota, "{id} {}: {e}", dicho.hizo());
    }
}
