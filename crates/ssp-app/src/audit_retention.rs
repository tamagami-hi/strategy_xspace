use crate::clock::Clock;
use crate::db::audit;
use sqlx::PgPool;
use std::sync::Arc;
use time::{Duration, OffsetDateTime};
use tokio::time::MissedTickBehavior;

pub async fn prune(pool: &PgPool, days: i64, now: OffsetDateTime) -> sqlx::Result<()> {
    let Some(before) = now.checked_sub(Duration::days(days)) else {
        return Ok(());
    };
    let removed = audit::prune(pool, before).await?;
    if removed > 0 {
        tracing::info!(removed, "audit events pruned");
    }
    Ok(())
}

pub async fn run(
    pool: PgPool,
    clock: Arc<dyn Clock>,
    days: i64,
    mut last_attempt: OffsetDateTime,
    tick: std::time::Duration,
) {
    let mut interval = tokio::time::interval(tick);
    interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        interval.tick().await;
        let now = clock.now();
        if now - last_attempt < Duration::hours(1) {
            continue;
        }
        if prune(&pool, days, now).await.is_err() {
            tracing::error!("audit retention pruning failed; retrying next hour");
        }
        last_attempt = now;
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/audit_retention.rs"]
mod tests;
