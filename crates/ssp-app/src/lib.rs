pub mod check;
pub mod cli;
pub mod config;
pub mod db;
pub mod http;
pub mod register;

use config::AppConfig;
use http::AppState;
use std::future::Future;
use tokio::net::TcpListener;

pub async fn run(
    config: AppConfig,
    listener: TcpListener,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<()> {
    if !config.is_complete() {
        tracing::warn!(
            missing = %config.missing.join(", "),
            "configuration incomplete"
        );
    }
    let pool = match &config.database_url {
        Some(url) => {
            let pool = db::connect_and_migrate(url).await?;
            let version = db::migrated_version(&pool).await?;
            tracing::info!("database migrated to version {version}");
            Some(pool)
        }
        None => None,
    };
    if !config.ui_dir.join("index.html").is_file() {
        tracing::warn!(
            ui_dir = %config.ui_dir.display(),
            "the dashboard is not built: index.html is missing"
        );
    }
    tracing::info!("serving the dashboard from {}", config.ui_dir.display());
    let state = AppState {
        configured: config.is_complete(),
        db: pool,
    };
    axum::serve(listener, http::router(state, &config.ui_dir))
        .with_graceful_shutdown(shutdown)
        .await?;
    Ok(())
}
