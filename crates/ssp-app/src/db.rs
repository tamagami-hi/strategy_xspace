pub mod adjustments;
pub mod admin_rows;
pub mod analyses;
pub mod analysis_delete;
pub mod analysis_list;
pub mod analysis_rows;
pub mod attempts;
pub mod audit;
pub mod caller;
pub mod cost_rows;
pub mod feed_role;
pub mod freeze_import;
pub mod freeze_rows;
pub mod holdings;
pub mod holdouts;
pub mod job_list;
pub mod jobs;
pub mod key_page;
pub mod lot_days;
pub mod lot_import;
pub mod lot_lists;
pub mod lot_refresh;
pub mod lot_rises;
pub mod market_event_spans;
pub mod market_events;
pub mod mcp_clients;
pub mod mcp_refusals;
pub mod notifications;
pub mod page;
pub mod rate_rows;
pub mod run_delete;
pub mod run_list;
pub mod runs;
pub mod serving;
pub mod sessions;
pub mod settings;
pub mod share_events;
pub mod share_lists;
pub mod shares;
pub mod source_days;
pub mod special_sessions;
pub mod stock_splits;
pub mod strategies;
pub mod strategy_delete;
pub mod sweep_best;
pub mod sweep_delete;
pub mod sweeps;
pub mod tables;
pub mod tick_sizes;
pub mod trials;
pub mod usage;
pub mod users;

use anyhow::Context;
use sqlx::PgPool;
use sqlx::migrate::Migrator;
use sqlx::postgres::PgPoolOptions;

fn migrator() -> Migrator {
    let mut migrator = sqlx::migrate!("../../migrations");
    migrator.set_ignore_missing(true);
    migrator
}

pub async fn connect_and_migrate(url: &str) -> anyhow::Result<PgPool> {
    let pool = PgPoolOptions::new()
        .connect(url)
        .await
        .context("connecting to SSP_DATABASE_URL")?;
    migrator()
        .run(&pool)
        .await
        .context("migrating the database")?;
    Ok(pool)
}

pub async fn migrated_version(pool: &PgPool) -> anyhow::Result<i64> {
    sqlx::query_scalar("select coalesce(max(version), 0) from _sqlx_migrations where success")
        .fetch_one(pool)
        .await
        .context("reading the migrated version")
}
