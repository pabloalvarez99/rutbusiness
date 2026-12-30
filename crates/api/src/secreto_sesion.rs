//! Secreto con que se firman las sesiones (JWT HS256): qué valores no sirven y
//! de dónde lo saca el servicio de Windows cuando nadie puso uno.
//!
//! Ningún error de este módulo incluye el secreto ni el contenido del archivo.

use std::io::{ErrorKind, Write};
use std::path::Path;

use anyhow::Context;
use rand::RngCore;

/// Archivo del secreto generado, dentro de la carpeta de datos.
const ARCHIVO: &str = "jwt.secret";

/// Valores publicados en este repo. Cualquiera puede leerlos y firmar una
/// sesión, así que ninguno sirve como secreto.
const VALORES_DE_EJEMPLO: &[&str] = &[
    "change-me",                            // api::default_config()
    "change-me-in-production",              // config/default.toml
    "REPLACE_VIA_ENV_PHARMA__JWT__SECRET",  // config/production.toml.example
    "REPLACE_ME_openssl_rand_hex_32",       // .env.example
    "<GENERAR>",                            // plantilla de la nube
    "CAMBIAME",                             // deploy/nube/api.env.ejemplo
    "demo-secret-do-not-use-in-production", // docs/ops/production-checklist.md
    "<base64-secret>",                      // docs/ops/coquimbo-golive-playbook.md
];

/// `true` si el secreto está vacío o es uno de los valores publicados.
pub(crate) fn es_inseguro(secreto: &str) -> bool {
    let secreto = secreto.trim();
    secreto.is_empty() || VALORES_DE_EJEMPLO.contains(&secreto)
}

/// Secreto para el servicio de Windows. El que puso la persona gana siempre; si
/// no hay uno propio, reutiliza el guardado en `dir` o crea uno al azar.
///
/// Un archivo ilegible o dañado es un error y no se reemplaza: cambiar el
/// secreto cierra todas las sesiones, y eso lo decide la persona.
pub(crate) fn resolver(propio: Option<&str>, dir: &Path) -> anyhow::Result<String> {
    if let Some(propio) = propio.filter(|s| !es_inseguro(s)) {
        return Ok(propio.to_owned());
    }
    let archivo = dir.join(ARCHIVO);
    match std::fs::read_to_string(&archivo) {
        Ok(texto) => {
            let secreto = texto.trim();
            anyhow::ensure!(
                secreto.len() == 64 && secreto.bytes().all(|b| b.is_ascii_hexdigit()),
                "el secreto de sesión guardado en {} está dañado. Bórralo para crear \
                 otro (se cerrarán las sesiones abiertas) o define PHARMA__JWT__SECRET.",
                archivo.display()
            );
            Ok(secreto.to_owned())
        }
        Err(e) if e.kind() == ErrorKind::NotFound => crear(dir, &archivo)
            .with_context(|| format!("no se pudo guardar el secreto en {}", archivo.display())),
        Err(e) => {
            Err(e).with_context(|| format!("no se pudo leer el secreto en {}", archivo.display()))
        }
    }
}

/// Escribe en un temporal y renombra: un corte de luz a medio escribir no deja
/// un archivo dañado que impida el próximo arranque.
fn crear(dir: &Path, archivo: &Path) -> anyhow::Result<String> {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.try_fill_bytes(&mut bytes)?;
    let secreto = hex::encode(bytes);

    std::fs::create_dir_all(dir)?;
    let temporal = archivo.with_extension("tmp");
    let mut opciones = std::fs::OpenOptions::new();
    opciones.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opciones.mode(0o600);
    }
    let mut f = opciones.open(&temporal)?;
    f.write_all(secreto.as_bytes())?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&temporal, archivo)?;
    Ok(secreto)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rechaza_vacio_y_los_valores_publicados() {
        assert!(es_inseguro(""));
        assert!(es_inseguro("  \n"));
        // Los que no están en un archivo de configuración de ejemplo.
        assert!(es_inseguro("<GENERAR>"));
        assert!(es_inseguro("<base64-secret>"));
        assert!(es_inseguro("demo-secret-do-not-use-in-production"));
        assert!(!es_inseguro("un-secreto-propio"));
    }

    /// Si alguien cambia un ejemplo publicado, la lista tiene que seguirlo.
    #[test]
    fn la_lista_cubre_los_archivos_de_ejemplo() {
        let toml = [
            include_str!("../../../config/default.toml"),
            include_str!("../../../config/production.toml.example"),
        ];
        let env = [
            include_str!("../../../.env.example"),
            include_str!("../../../deploy/nube/api.env.ejemplo"),
        ];
        let valores = toml
            .iter()
            .map(|t| (t, "secret = "))
            .chain(env.iter().map(|t| (t, "PHARMA__JWT__SECRET=")))
            .map(|(texto, clave)| {
                texto
                    .lines()
                    .find_map(|l| l.strip_prefix(clave))
                    .expect("el ejemplo trae un secreto")
                    .trim_matches('"')
            });
        for valor in valores {
            assert!(es_inseguro(valor), "falta en la lista: {valor}");
        }
    }

    #[test]
    fn crea_uno_al_azar_y_lo_reutiliza() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("PharmaServer");

        let primero = resolver(None, &dir).unwrap();
        assert_eq!(primero.len(), 64);
        assert_eq!(resolver(None, &dir).unwrap(), primero);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);

        let otra_maquina = tempfile::tempdir().unwrap();
        assert_ne!(resolver(None, otra_maquina.path()).unwrap(), primero);
    }

    #[cfg(unix)]
    #[test]
    fn el_archivo_creado_solo_lo_lee_su_duenio() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        resolver(None, tmp.path()).unwrap();
        let modo = std::fs::metadata(tmp.path().join(ARCHIVO))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(modo & 0o777, 0o600);
    }

    #[test]
    fn un_valor_de_ejemplo_no_cuenta_como_propio() {
        let tmp = tempfile::tempdir().unwrap();
        let secreto = resolver(Some("change-me-in-production"), tmp.path()).unwrap();
        assert!(!es_inseguro(&secreto));
    }

    #[test]
    fn el_secreto_propio_gana_y_no_toca_el_archivo() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(resolver(Some("propio"), tmp.path()).unwrap(), "propio");
        assert!(!tmp.path().join(ARCHIVO).exists());

        let guardado = resolver(None, tmp.path()).unwrap();
        assert_eq!(resolver(Some("propio"), tmp.path()).unwrap(), "propio");
        assert_eq!(resolver(None, tmp.path()).unwrap(), guardado);
    }

    #[test]
    fn archivo_daniado_es_error_sin_reemplazo_ni_filtrar_contenido() {
        for contenido in ["", "contenido-roto", &"\0".repeat(64)] {
            let tmp = tempfile::tempdir().unwrap();
            let archivo = tmp.path().join(ARCHIVO);
            std::fs::write(&archivo, contenido).unwrap();

            let error = format!("{:#}", resolver(None, tmp.path()).unwrap_err());
            assert!(error.contains("dañado"), "{error}");
            assert!(!error.contains("contenido-roto"), "{error}");
            assert_eq!(std::fs::read_to_string(&archivo).unwrap(), contenido);
        }
    }

    #[test]
    fn si_no_puede_leer_o_guardar_es_error() {
        // Un directorio donde va el archivo: existe, pero no se puede leer.
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir(tmp.path().join(ARCHIVO)).unwrap();
        assert!(resolver(None, tmp.path()).is_err());

        // Un directorio donde va el temporal: no se puede escribir el secreto.
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir(tmp.path().join("jwt.tmp")).unwrap();
        let error = format!("{:#}", resolver(None, tmp.path()).unwrap_err());
        assert!(error.contains("guardar"), "{error}");
    }
}
