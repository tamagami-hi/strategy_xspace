use crate::jobs::hold::Hold;
use crate::jobs::queue::{self, Kind};
use serde_json::json;
use sqlx::PgPool;
use ssp_core::archive::chain::header::IST;
use ssp_core::registry::candles::list_candle_sources;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use time::{Date, OffsetDateTime};

pub const CHANGED_FILE: &str = "candles.changed.json";

#[derive(Debug, Default)]
pub struct CandleWatch {
    seen: Option<Option<SystemTime>>,
    pending: bool,
    scanned: Option<Date>,
    queued: Option<Date>,
}

pub fn newest_day_file(root: &Path) -> Option<SystemTime> {
    let listing = list_candle_sources(root);
    let places = listing.by_date.values().flatten();
    places
        .filter_map(|place| std::fs::metadata(root.join(place.relative())).ok())
        .filter_map(|found| found.modified().ok())
        .max()
}

pub fn newer_than(newest: Option<SystemTime>, registered: Option<OffsetDateTime>) -> bool {
    match (newest, registered) {
        (None, _) => false,
        (Some(_), None) => true,
        (Some(newest), Some(registered)) => OffsetDateTime::from(newest) > registered,
    }
}

impl CandleWatch {
    pub fn look(&mut self, root: &Path) -> bool {
        let stamp = std::fs::metadata(root.join(CHANGED_FILE))
            .and_then(|found| found.modified())
            .ok();
        if stamp.is_some() && self.seen.is_some_and(|before| before != stamp) {
            self.pending = true;
        }
        self.seen = Some(stamp);
        self.pending
    }

    pub fn scan_due(&mut self, date: Date) -> bool {
        let due = self.scanned != Some(date);
        self.scanned = Some(date);
        due
    }

    pub fn take(&mut self, today: Date) -> bool {
        if !self.pending || self.queued == Some(today) {
            return false;
        }
        self.pending = false;
        self.queued = Some(today);
        true
    }
}

async fn last_registration(pool: &PgPool) -> sqlx::Result<Option<OffsetDateTime>> {
    sqlx::query_scalar(
        "select max(started_at) from jobs where kind = $1 \
         and status in ('claimed', 'running', 'done')",
    )
    .bind(Kind::RegistryCheck.name())
    .fetch_one(pool)
    .await
}

async fn scanned_newer(pool: &PgPool, root: &Path) -> sqlx::Result<bool> {
    let root = PathBuf::from(root);
    let newest = tokio::task::spawn_blocking(move || newest_day_file(&root))
        .await
        .unwrap_or(None);
    Ok(newer_than(newest, last_registration(pool).await?))
}

pub async fn after_change(
    pool: &PgPool,
    root: &Path,
    hold: &Hold,
    watch: &mut CandleWatch,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    watch.look(root);
    if let Some(date) = hold.closed_after_session(now)
        && watch.scan_due(date)
        && scanned_newer(pool, root).await?
    {
        tracing::info!("jobs: the candle root holds day files newer than the last registration");
        watch.pending = true;
    }
    let today = now.to_offset(IST).date();
    if !watch.take(today) {
        return Ok(());
    }
    if !queue::has_queued(pool, Kind::RegistryCheck).await? {
        let mut connection = pool.acquire().await?;
        let target = json!({ "after_candles": today.to_string() });
        queue::enqueue(&mut connection, None, Kind::RegistryCheck, &target, now).await?;
        tracing::info!("jobs: registry_check queued after the candle root changed on {today}");
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/candle_watch.rs"]
mod tests;
