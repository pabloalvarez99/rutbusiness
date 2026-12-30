//! `load_for_service()`: sin secreto propio crea uno y lo reutiliza, el de la
//! persona gana y una configuración mal escrita es un error. Una sola prueba en
//! su propio archivo, porque cambia el entorno y el directorio del proceso.

#[test]
fn el_servicio_resuelve_su_secreto() {
    let dir = tempfile::tempdir().unwrap();
    std::env::set_current_dir(dir.path()).unwrap();
    std::env::set_var("ProgramData", dir.path());
    std::env::remove_var("PHARMA__JWT__SECRET");
    // El permiso de desarrollo no aplica al servicio.
    std::env::set_var("PHARMA_ALLOW_INSECURE_JWT", "1");

    let creado = api::load_for_service().unwrap().jwt.secret;
    assert_eq!(creado.len(), 64);
    assert_eq!(api::load_for_service().unwrap().jwt.secret, creado);

    std::env::set_var("PHARMA__JWT__SECRET", "propio-de-la-persona");
    let propio = api::load_for_service().unwrap().jwt.secret;
    assert_eq!(propio, "propio-de-la-persona");

    std::fs::create_dir("config").unwrap();
    std::fs::write("config/local.toml", "[jwt]\nsecret = MARCADOR-9f3\n").unwrap();
    let error = format!("{:#}", api::load_for_service().unwrap_err());
    assert!(error.contains("config/"), "{error}");
    assert!(!error.contains("MARCADOR-9f3"), "{error}");
}
