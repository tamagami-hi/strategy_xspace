use ssp_feed::check;
use ssp_feed::config::FeedConfig;
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let filter = std::env::var("SSP_LOG")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "info".to_string());
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new(filter))
        .with_ansi(false)
        .with_writer(std::io::stderr)
        .init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|word| word == "check") {
        let parsed = check::parse(&args[1..]).map_err(anyhow::Error::msg)?;
        let mut out = std::io::stdout();
        return check::run_check(&parsed, &mut out)
            .await
            .map_err(anyhow::Error::msg);
    }
    let config = FeedConfig::from_lookup(|name| std::env::var(name).ok())?;
    let listener = TcpListener::bind(config.bind).await?;
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let shutdown = async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = interrupt.recv() => {}
        }
    };
    ssp_feed::run(config, listener, shutdown).await
}
