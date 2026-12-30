#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cfg = api::load_for_api()?;
    platform::telemetry::init_with_otlp("pharma-api", &cfg.otlp)?;
    let result = api::run(cfg).await;
    platform::telemetry::shutdown();
    result
}
