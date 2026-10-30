pub mod admin;
pub mod auth;
pub mod check;
pub mod cli;
pub mod clock;
pub mod config;
pub mod db;
pub mod http;
pub mod register;

use auth::gate::AccessGate;
use auth::seed::{Seeded, seed_admin};
use clock::{Clock, SystemClock};
use config::{AccessMode, AppConfig};
use http::AppState;
use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;

pub async fn run(
    config: AppConfig,
    listener: TcpListener,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<()> {
    run_with_clock(config, listener, shutdown, Arc::new(SystemClock)).await
}

pub async fn run_with_clock(
    config: AppConfig,
    listener: TcpListener,
    shutdown: impl Future<Output = ()> + Send + 'static,
    clock: Arc<dyn Clock>,
) -> anyhow::Result<()> {
    if !config.is_complete() {
        tracing::warn!(
            missing = %config.missing.join(", "),
            "configuration incomplete"
        );
    }
    log_access(&config);
    let pool = match &config.database_url {
        Some(url) => {
            let pool = db::connect_and_migrate(url).await?;
            let version = db::migrated_version(&pool).await?;
            tracing::info!("database migrated to version {version}");
            match seed_admin(&pool, &config.admin, clock.now()).await? {
                Seeded::Created => tracing::info!("admin account seeded"),
                Seeded::Existing {
                    variables_ignored: true,
                } => tracing::info!("admin exists; SSP_ADMIN_* ignored"),
                Seeded::Existing { .. } => {}
            }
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
        gate: Arc::new(AccessGate::from_mode(&config.access)?),
        clock,
        session_days: config.session_days,
    };
    let app = http::router(state, &config.ui_dir);
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown)
    .await?;
    Ok(())
}

fn log_access(config: &AppConfig) {
    if config.dev_access_email_ignored {
        tracing::warn!("SSP_DEV_ACCESS_EMAIL is ignored: Cloudflare Access is required");
    }
    match &config.access {
        AccessMode::Development(Some(email)) => {
            tracing::info!("development sign-in as {email}");
        }
        AccessMode::Development(None) => {
            tracing::warn!(
                "Access is off and SSP_DEV_ACCESS_EMAIL is unset: every request is refused"
            );
        }
        AccessMode::Required(_) => {}
    }
}
