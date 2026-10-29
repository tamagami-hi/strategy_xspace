pub mod config;
pub mod http;

use config::FeedConfig;
use http::FeedState;
use std::future::Future;
use tokio::net::TcpListener;

pub async fn run(
    config: FeedConfig,
    listener: TcpListener,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<()> {
    if !config.is_complete() {
        tracing::warn!(
            missing = %config.missing.join(", "),
            "feed configuration incomplete"
        );
    }
    tracing::info!("serving the market data API on {}", listener.local_addr()?);
    let state = FeedState {
        configured: config.is_complete(),
    };
    axum::serve(listener, http::router(state))
        .with_graceful_shutdown(shutdown)
        .await?;
    Ok(())
}
