use crate::jobs::queue::{self, Kind};
use serde_json::json;
use sqlx::PgPool;
use ssp_core::archive::chain::header::IST;
use std::path::Path;
use std::time::SystemTime;
use time::OffsetDateTime;

pub const CHANGED_FILE: &str = "candles.changed.json";

#[derive(Debug, Default)]
pub struct CandleWatch {
    seen: Option<Option<SystemTime>>,
    pending: bool,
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
}

pub async fn after_change(
    pool: &PgPool,
    root: &Path,
    watch: &mut CandleWatch,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    if !watch.look(root) {
        return Ok(());
    }
    if !queue::has_queued(pool, Kind::RegistryCheck).await? {
        let mut connection = pool.acquire().await?;
        let date = now.to_offset(IST).date();
        let target = json!({ "after_candles": date.to_string() });
        queue::enqueue(&mut connection, None, Kind::RegistryCheck, &target, now).await?;
        tracing::info!("jobs: registry_check queued after the candle root changed on {date}");
    }
    watch.pending = false;
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/candle_watch.rs"]
mod tests;
