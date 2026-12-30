//! `pharma-api` a mano, con la configuración ausente, incompleta o mal escrita y
//! sin permiso de desarrollo, tiene que terminar con error y decir la causa, sin
//! mostrar ningún valor.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Corre el binario en `cwd` sin ninguna variable `PHARMA*` heredada. Devuelve
/// el código de salida y el stderr; si sigue vivo a los 60 s, falla.
fn correr(cwd: &Path, env: &[(&str, &str)]) -> (Option<i32>, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_pharma-api"));
    cmd.current_dir(cwd)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_uppercase().starts_with("PHARMA") {
            cmd.env_remove(k);
        }
    }
    // En Windows la carpeta de datos cuelga de ProgramData.
    cmd.env("ProgramData", cwd);
    cmd.envs(env.iter().copied());

    let mut child = cmd.spawn().expect("lanzar pharma-api");
    let limite = Instant::now() + Duration::from_secs(60);
    let estado = loop {
        if let Some(estado) = child.try_wait().expect("estado de pharma-api") {
            break estado;
        }
        if Instant::now() > limite {
            child.kill().ok();
            child.wait().ok();
            panic!("pharma-api siguió corriendo con una configuración que no sirve");
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    (estado.code(), stderr)
}

#[test]
fn sin_configuracion_termina_con_error_y_no_crea_nada() {
    let dir = tempfile::tempdir().unwrap();
    let (codigo, stderr) = correr(dir.path(), &[]);

    assert_ne!(codigo, Some(0));
    assert!(stderr.contains("PHARMA__JWT__SECRET"), "{stderr}");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn configuracion_incompleta_nombra_lo_que_falta_y_no_crea_nada() {
    let dir = tempfile::tempdir().unwrap();
    let (codigo, stderr) = correr(
        dir.path(),
        &[
            ("PHARMA__JWT__SECRET", "propio-de-la-persona"),
            ("PHARMA__BIND", "127.0.0.1:0"),
        ],
    );

    assert_ne!(codigo, Some(0));
    assert!(stderr.contains("missing field"), "{stderr}");
    assert!(!stderr.contains("propio-de-la-persona"), "{stderr}");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn archivo_mal_escrito_apunta_a_config_sin_citarlo() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("config")).unwrap();
    std::fs::write(
        dir.path().join("config/local.toml"),
        "[jwt]\nsecret = MARCADOR-9f3\n",
    )
    .unwrap();
    let (codigo, stderr) = correr(
        dir.path(),
        &[("PHARMA__JWT__SECRET", "propio-de-la-persona")],
    );

    assert_ne!(codigo, Some(0));
    assert!(stderr.contains("config/"), "{stderr}");
    assert!(!stderr.contains("MARCADOR-9f3"), "{stderr}");
}

#[test]
fn un_valor_en_el_campo_equivocado_no_sale_en_el_error() {
    for (variable, pista) in [
        ("PHARMA__JWT", "JwtConfig"),
        ("PHARMA__JWT__TTL_SECONDS", "jwt.ttl_seconds"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (codigo, stderr) = correr(dir.path(), &[(variable, "MARCADOR-9f3")]);

        assert_ne!(codigo, Some(0));
        assert!(stderr.contains(pista), "{variable}: {stderr}");
        assert!(!stderr.contains("MARCADOR-9f3"), "{variable}: {stderr}");
    }
}
