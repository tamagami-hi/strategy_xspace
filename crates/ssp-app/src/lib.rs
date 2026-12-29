pub mod admin;
pub mod admin_rows;
mod audit_retention;
pub mod auth;
pub mod catalogue;
pub mod check;
pub mod check_attribution;
pub mod check_candles;
pub mod check_rates;
pub mod check_run;
mod check_run_files;
pub mod check_run_report;
mod check_run_source;
pub mod check_scan;
pub mod check_signature;
pub mod check_span;
mod check_span_book;
pub mod check_store;
pub mod check_whatif;
mod check_whatif_bend;
mod check_whatif_bent;
mod check_whatif_events;
mod check_whatif_exam;
mod check_whatif_follow;
mod check_whatif_laid;
mod check_whatif_past;
mod check_whatif_paths;
mod check_whatif_paths_exam;
mod check_whatif_peak;
mod check_whatif_redraw;
mod check_whatif_shares;
mod check_whatif_spreads;
mod check_whatif_time;
pub mod cli;
mod cli_candles;
mod cli_rates;
mod cli_run;
mod cli_signature;
mod cli_span;
mod cli_whatif;
mod cli_whatif_drawn;
pub mod clock;
pub mod config;
pub mod db;
pub mod http;
pub mod jobs;
pub mod live;
pub mod logs;
pub mod mcp;
pub mod memory;
pub mod peak;
pub mod replay;
pub mod run_candles;
pub mod scan_summary;
mod signature;
mod uncommitted;

use crate::http::chain_expiries::ChainExpiries;
use auth::gate::AccessGate;
use auth::mcp::McpGate;
use auth::seed::{Seeded, seed_admin};
use catalogue::{Catalogues, Sources};
use clock::{Clock, SystemClock};
use config::{AccessMode, AppConfig};
use http::AppState;
use jobs::builder::{self, Builder};
use jobs::lot_days::LotDays;
use jobs::lot_refresh::{self, LotRefresh};
use jobs::lot_rises::LotRises;
use jobs::market_read::{self, MarketRead};
use jobs::market_scan::{self, MarketScan};
use jobs::queue::{self, Kind};
use jobs::rate_import::{self, RateImport};
use jobs::room::Machine;
use jobs::runner::Runner;
use jobs::sweep::{self, Sweeper};
use jobs::transcode::{self, Transcoder};
use replay::live::boards::Boards;
use replay::live::keep::Keeper;
use replay::whatif::installed::WhatIf;
use serde_json::json;
use sqlx::{Connection, PgPool};
use std::collections::HashMap;
use std::future::Future;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::task::{JoinHandle, JoinSet};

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
    config::told::access(&config);
    let clock = runtime.clock.clone();
    let mut tasks = JoinSet::new();
    let (pool, serving) = match &config.database_url {
        Some(url) => {
            let pool = db::connect_and_migrate(url).await?;
            let serving = db::serving::serve(&pool).await?;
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
            if let Some(gib) = config.cache_budget_gib {
                db::settings::seed_cache_budget(&pool, gib).await?;
            }
            db::settings::seed_admin_settings(
                &pool,
                config.replays_per_user,
                config.trials_per_sweep,
            )
            .await?;
            match &config.feed_login {
                Some(login) => {
                    let made = db::feed_role::ensure(&pool, login).await?;
                    tracing::info!("the feed's role {} is {made:?}", login.role);
                }
                None => {
                    tracing::warn!("SSP_FEED_DATABASE_URL is unset: the feed's role is not made")
                }
            }
            let now = clock.now();
            audit_retention::prune(&pool, config.audit_days, now).await?;
            tasks.spawn(audit_retention::run(
                pool.clone(),
                clock.clone(),
                config.audit_days,
                now,
                runtime.job_tick,
            ));
            (Some(pool), Some(serving))
        }
        None => (None, None),
    };
    let catalogues = Arc::new(Catalogues::default());
    let chain_expiries = Arc::new(ChainExpiries::kept_in(config.app_data_dir.as_deref()));
    let lot_rises = Arc::new(LotRises::default());
    let sources = match (&config.archive_dir, &config.app_data_dir) {
        (Some(archive), Some(_)) => Some(Sources {
            archive: archive.clone(),
            candles: config.candles_dir.clone(),
        }),
        _ => None,
    };
    let what_if = WhatIf::start(&config, pool.as_ref()).await?;
    let jobs = match (&pool, &sources, &config.app_data_dir) {
        (Some(pool), Some(sources), Some(app_data)) => {
            let optional = Optional {
                lot_master_url: config.lot_master_url.clone(),
                cache: config.cache_dir.clone(),
                span: config.span_dir.clone(),
                rates: config.rates_dir.clone(),
                what_if: what_if.clone(),
                chain_expiries: chain_expiries.clone(),
                lot_rises: lot_rises.clone(),
            };
            let started = start_jobs(pool, &runtime, &catalogues, sources, app_data, optional);
            Some(started.await?)
        }
        (Some(_), _, _) => {
            tracing::warn!("jobs: no runner, since SSP_ARCHIVE_DIR or SSP_APP_DATA_DIR is unset");
            None
        }
        (None, _, _) => None,
    };
    let live = live::run::begin(&config, pool.as_ref(), &runtime, &mut tasks);
    if !config.ui_dir.join("index.html").is_file() {
        tracing::warn!(
            ui_dir = %config.ui_dir.display(),
            "the dashboard is not built: index.html is missing"
        );
    }
    tracing::info!("serving the dashboard from {}", config.ui_dir.display());
    if matches!(config.access, AccessMode::Required(_)) && config.mcp_access.is_none() {
        tracing::info!("MCP: SSP_MCP_ACCESS_AUD is unset, so /api/mcp refuses everyone");
    }
    let boards = Arc::new(Boards::reading(config.app_data_dir.as_deref()));
    if let Some(pool) = &pool {
        let keeper = Keeper {
            what_if: what_if.clone(),
            live: live.clone(),
            boards: boards.clone(),
            archive: sources.as_ref().map(|sources| sources.archive.clone()),
            pool: pool.clone(),
            clock: runtime.clock.clone(),
            tick: runtime.job_tick,
        };
        tasks.spawn(keeper.run());
    }
    let state = AppState {
        configured: config.is_complete(),
        db: pool,
        gate: Arc::new(AccessGate::from_mode(&config.access)?),
        mcp_gate: Arc::new(McpGate::from_config(
            &config.access,
            config.mcp_access.as_ref(),
        )?),
        clock,
        session_days: config.session_days,
        catalogues,
        sources,
        app_data: config.app_data_dir.clone(),
        lot_refresh_configured: config.lot_master_url.is_some(),
        span_dir: config.span_dir.clone(),
        rates_dir: config.rates_dir.clone(),
        candles_dir: config.candles_dir.clone(),
        cache_dir: config.cache_dir.clone(),
        replays: Arc::new(replay::Replays::default()),
        limits: Arc::new(http::limits::Limits::default()),
        stock_lists: Arc::default(),
        chain_expiries,
        lot_rises,
        undated_rates: Arc::default(),
        what_if,
        live,
        boards,
    };
    state.stock_lists.fill(state.db.clone());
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
    tasks.shutdown().await;
    if let Some(serving) = serving {
        serving.close().await?;
    }
    Ok(served?)
}

struct Optional {
    lot_master_url: Option<String>,
    cache: Option<PathBuf>,
    span: Option<PathBuf>,
    rates: Option<PathBuf>,
    what_if: WhatIf,
    chain_expiries: Arc<ChainExpiries>,
    lot_rises: Arc<LotRises>,
}

async fn start_jobs(
    pool: &PgPool,
    runtime: &Runtime,
    catalogues: &Arc<Catalogues>,
    sources: &Sources,
    app_data: &Path,
    optional: Optional,
) -> anyhow::Result<JoinHandle<()>> {
    let Optional {
        lot_master_url,
        cache: cache_dir,
        span,
        rates,
        what_if,
        chain_expiries,
        lot_rises,
    } = optional;
    if !queue::has_queued(pool, Kind::MarketScan).await? {
        let mut connection = pool.acquire().await?;
        let now = runtime.clock.now();
        queue::enqueue(&mut connection, None, Kind::MarketScan, &json!({}), now).await?;
        tracing::info!("jobs: market_scan queued at start");
    }
    if let Err(error) = catalogues.rebuild(pool, sources, runtime.clock.now()).await {
        tracing::warn!("the catalogue was not built at start: {error}");
    }
    let market_scan = MarketScan {
        sources: sources.clone(),
        app_data: app_data.to_path_buf(),
        catalogues: catalogues.clone(),
        pool: pool.clone(),
        clock: runtime.clock.clone(),
        cache: cache_dir.clone(),
        chain_expiries: chain_expiries.clone(),
        what_if,
    };
    let builder = Arc::new(Builder {
        pool: pool.clone(),
        archive: sources.archive.clone(),
        app_data: app_data.to_path_buf(),
        cache: cache_dir.clone(),
        candles: sources.candles.clone(),
        catalogues: catalogues.clone(),
        clock: runtime.clock.clone(),
        chain_expiries,
    });
    let sweeper = Arc::new(Sweeper {
        builder: builder.clone(),
    });
    let market_read = Arc::new(MarketRead {
        pool: pool.clone(),
        archive: sources.archive.clone(),
        app_data: app_data.to_path_buf(),
        cache: cache_dir.clone(),
        span: span.clone(),
        candles: sources.candles.clone(),
    });
    let mut handlers = HashMap::from([
        (
            Kind::MarketScan,
            market_scan::handler(Arc::new(market_scan)),
        ),
        (Kind::BuilderRun, builder::handler(builder.clone())),
        (Kind::Sweep, sweep::handler(sweeper.clone())),
        (Kind::WalkForward, sweep::handler(sweeper)),
        (Kind::MarketRead, market_read::handler(market_read)),
    ]);
    if let Some(cache) = cache_dir {
        let transcoder = Transcoder {
            pool: pool.clone(),
            cache,
            archive: sources.archive.clone(),
            catalogues: catalogues.clone(),
            clock: runtime.clock.clone(),
        };
        handlers.insert(Kind::Transcode, transcode::handler(Arc::new(transcoder)));
    }
    match lot_master_url {
        Some(url) => {
            let refresh = LotRefresh {
                pool: pool.clone(),
                url,
                app_data: app_data.to_path_buf(),
                catalogues: catalogues.clone(),
                sources: sources.clone(),
                clock: runtime.clock.clone(),
            };
            handlers.insert(Kind::LotRefresh, lot_refresh::handler(Arc::new(refresh)));
        }
        None => tracing::warn!("jobs: no lot refresh, since SSP_LOT_MASTER_URL is unset"),
    }
    match &rates {
        Some(dir) => {
            let import = RateImport {
                pool: pool.clone(),
                dir: dir.clone(),
                clock: runtime.clock.clone(),
            };
            handlers.insert(Kind::RateImport, rate_import::handler(Arc::new(import)));
        }
        None => tracing::warn!("jobs: no repo-rate import, since SSP_RATES_DIR is unset"),
    }
    let runner = Runner {
        pool: pool.clone(),
        clock: runtime.clock.clone(),
        worker: format!("ssp-app:{}", uuid::Uuid::now_v7()),
        handlers,
        tick: runtime.job_tick,
        archive: Some(sources.archive.clone()),
        data: Some(app_data.to_path_buf()),
        span_configured: span.is_some(),
        rates,
        candles: sources.candles.clone(),
        gauge: Arc::new(Machine::this_container()),
    };
    if span.is_none() {
        tracing::warn!("jobs: NSE's day lots are not read, since SSP_SPAN_DIR is unset");
    }
    let reader = Arc::new(LotDays {
        pool: pool.clone(),
        span,
        catalogues: catalogues.clone(),
        sources: sources.clone(),
        clock: runtime.clock.clone(),
        rises: lot_rises,
    });
    let tick = runtime.job_tick;
    Ok(tokio::spawn(async move {
        tokio::join!(runner.run(), reader.watch(tick));
    }))
}
