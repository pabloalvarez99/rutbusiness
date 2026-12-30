// pharma-service: Windows service host that runs the api crate.
// On non-Windows (CI lint, dev), falls back to running the api binary path placeholder.

#[cfg(windows)]
fn main() -> anyhow::Result<()> {
    win::run()
}

#[cfg(not(windows))]
fn main() -> anyhow::Result<()> {
    eprintln!("pharma-service is only supported on Windows. Run `cargo run -p api` instead.");
    Ok(())
}

/// Espera a que pidan detener el servicio o a que la API termine sola. Que la
/// API termine sin que se lo pidan siempre es un error: el servicio no puede
/// quedar en Running sin nadie atendiendo.
#[cfg(any(windows, test))]
async fn atender<A, D>(api: A, detener: D) -> anyhow::Result<()>
where
    A: std::future::Future<Output = anyhow::Result<()>> + Send + 'static,
    D: std::future::Future<Output = ()>,
{
    // En su propia tarea para poder abortarla. Un panic llega como error solo en
    // desarrollo: el binario instalado usa panic = "abort" y el proceso muere.
    let mut api = tokio::spawn(api);
    tokio::select! {
        fin = &mut api => {
            fin??;
            anyhow::bail!("la API terminó sin que se pidiera detenerla")
        }
        () = detener => {
            api.abort();
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::atender;
    use std::future::{pending, ready};

    async fn revienta() -> anyhow::Result<()> {
        panic!("api")
    }

    #[tokio::test]
    async fn detener_a_pedido_no_es_error() {
        assert!(atender(pending(), ready(())).await.is_ok());
    }

    #[tokio::test]
    async fn si_la_api_falla_devuelve_su_error() {
        let api = async { Err(anyhow::anyhow!("puerto ocupado")) };
        let error = atender(api, pending()).await.unwrap_err();
        assert_eq!(error.to_string(), "puerto ocupado");
    }

    #[tokio::test]
    async fn si_la_api_termina_sola_o_entra_en_panic_es_error() {
        assert!(atender(async { Ok(()) }, pending()).await.is_err());
        assert!(atender(revienta(), pending()).await.is_err());
    }
}

#[cfg(windows)]
mod win {
    use std::ffi::OsString;
    use std::time::Duration;

    use windows_service::{
        define_windows_service,
        service::{
            ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus,
            ServiceType,
        },
        service_control_handler::{self, ServiceControlHandlerResult},
        service_dispatcher,
    };

    const SERVICE_NAME: &str = "PharmaServer";
    const SERVICE_TYPE: ServiceType = ServiceType::OWN_PROCESS;

    // Códigos propios del servicio; se ven con `sc query PharmaServer`.
    /// La API terminó con error.
    const SALIDA_API: u32 = 1;
    /// No hay configuración o secreto de sesión utilizable.
    const SALIDA_CONFIG: u32 = 2;

    pub fn run() -> anyhow::Result<()> {
        service_dispatcher::start(SERVICE_NAME, ffi_service_main)?;
        Ok(())
    }

    define_windows_service!(ffi_service_main, service_main);

    fn service_main(_args: Vec<OsString>) {
        if let Err(e) = run_service() {
            tracing::error!(error = %e, "service exited with error");
        }
    }

    fn estado(
        current_state: ServiceState,
        controls_accepted: ServiceControlAccept,
        exit_code: ServiceExitCode,
    ) -> ServiceStatus {
        ServiceStatus {
            service_type: SERVICE_TYPE,
            current_state,
            controls_accepted,
            exit_code,
            checkpoint: 0,
            wait_hint: Duration::default(),
            process_id: None,
        }
    }

    fn run_service() -> windows_service::Result<()> {
        let (shutdown_tx, mut shutdown_rx) = tokio::sync::mpsc::unbounded_channel();

        let event_handler = move |control_event| -> ServiceControlHandlerResult {
            match control_event {
                ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
                ServiceControl::Stop => {
                    let _ = shutdown_tx.send(());
                    ServiceControlHandlerResult::NoError
                }
                _ => ServiceControlHandlerResult::NotImplemented,
            }
        };

        let status_handle = service_control_handler::register(SERVICE_NAME, event_handler)?;

        let cfg = match api::load_for_service() {
            Ok(cfg) => cfg,
            Err(e) => {
                let _ = platform::telemetry::init_with_otlp(
                    "pharma-service",
                    &api::default_config().otlp,
                );
                tracing::error!(error = %format!("{e:#}"), "el servicio no puede arrancar");
                platform::telemetry::shutdown();
                return status_handle.set_service_status(estado(
                    ServiceState::Stopped,
                    ServiceControlAccept::empty(),
                    ServiceExitCode::ServiceSpecific(SALIDA_CONFIG),
                ));
            }
        };
        let _ = platform::telemetry::init_with_otlp("pharma-service", &cfg.otlp);

        status_handle.set_service_status(estado(
            ServiceState::Running,
            ServiceControlAccept::STOP,
            ServiceExitCode::NO_ERROR,
        ))?;

        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        tracing::info!("pharma-service starting api");
        let resultado = rt.block_on(super::atender(api::run(cfg), async move {
            shutdown_rx.recv().await;
        }));
        let exit_code = match resultado {
            Ok(()) => ServiceExitCode::NO_ERROR,
            Err(e) => {
                tracing::error!(error = %format!("{e:#}"), "api exited with error");
                ServiceExitCode::ServiceSpecific(SALIDA_API)
            }
        };

        platform::telemetry::shutdown();

        status_handle.set_service_status(estado(
            ServiceState::Stopped,
            ServiceControlAccept::empty(),
            exit_code,
        ))
    }
}
