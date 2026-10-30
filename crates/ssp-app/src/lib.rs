pub mod admin;
pub mod auth;
pub mod check;
pub mod cli;
pub mod clock;
pub mod config;
pub mod db;
pub mod http;
pub mod jobs;
pub mod register;

use auth::gate::AccessGate;
use auth::seed::{Seeded, seed_admin};
use clock::{Clock, SystemClock};
use config::{AccessMode, AppConfig};
use http::AppState;
use jobs::queue::{self, Kind};
use jobs::registry;
use jobs::runner::Runner;
use serde_json::json;
use sqlx::PgPool;
use std::collections::HashMap;
use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

pub const JOB_TICK: Duration = Duration::from_secs(1);

#[derive(Clone)]
pub struct Runtime {
    pub clock: Arc<dyn Clock>,
    pub job_tick: Duration,
}

impl Default for Runtime {
    fn default() -> Self {
        Self {
            clock: Arc::new(SystemClock),
            job_tick: JOB_TICK,
        }
    }
}

pub async fn run(
    config: AppConfig,
    listener: TcpListener,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<()> {
    run_with(config, listener, shutdown, Runtime::default()).await
}

pub async fn run_with(
    config: AppConfig,
    listener: TcpListener,
    shutdown: impl Future<Output = ()> + Send + 'static,
    runtime: Runtime,
) -> anyhow::Result<()> {
    if !config.is_complete() {
        tracing::warn!(
            missing = %config.missing.join(", "),
            "configuration incomplete"
        );
    }
    log_access(&config);
    let clock = runtime.clock.clone();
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
            db::settings::seed_limits(&pool, &config.limits).await?;
            match &config.feed_login {
                Some(login) => {
                    let made = db::feed_role::ensure(&pool, login).await?;
                    tracing::info!("the feed's role {} is {made:?}", login.role);
                }
                None => {
                    tracing::warn!("SSP_FEED_DATABASE_URL is unset: the feed's role is not made")
                }
            }
            Some(pool)
        }
        None => None,
    };
    let jobs = match &pool {
        Some(pool) => start_jobs(&config, pool, &runtime).await?,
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
    let served = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown)
    .await;
    if let Some(jobs) = jobs {
        jobs.abort();
    }
    Ok(served?)
}

async fn start_jobs(
    config: &AppConfig,
    pool: &PgPool,
    runtime: &Runtime,
) -> anyhow::Result<Option<JoinHandle<()>>> {
    let (Some(archive), Some(app_data)) = (&config.archive_dir, &config.app_data_dir) else {
        tracing::warn!("jobs: no runner, since SSP_ARCHIVE_DIR or SSP_APP_DATA_DIR is unset");
        return Ok(None);
    };
    if !queue::has_queued(pool, Kind::RegistryCheck).await? {
        let mut connection = pool.acquire().await?;
        let now = runtime.clock.now();
        queue::enqueue(&mut connection, None, Kind::RegistryCheck, &json!({}), now).await?;
        tracing::info!("jobs: registry_check queued at start");
    }
    let handlers = HashMap::from([(
        Kind::RegistryCheck,
        registry::handler(archive.clone(), registry::folder(app_data)),
    )]);
    let runner = Runner {
        pool: pool.clone(),
        clock: runtime.clock.clone(),
        worker: format!("ssp-app:{}", uuid::Uuid::now_v7()),
        handlers,
        tick: runtime.job_tick,
        archive: Some(archive.clone()),
    };
    Ok(Some(tokio::spawn(runner.run())))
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
