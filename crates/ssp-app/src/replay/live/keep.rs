use crate::clock::Clock;
use crate::live::desk::Live;
use crate::replay::live::board::StartError;
use crate::replay::live::boards::Boards;
use crate::replay::live::record::Record;
use crate::replay::whatif::installed::{Installed, WhatIf};
use sqlx::PgPool;
use ssp_core::archive::layout::{Underlying, chain_day_files};
use ssp_core::live::archived::archived_day;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::{Duration, OffsetDateTime};

const AGAIN_AFTER: Duration = Duration::minutes(5);
const LOOKS_EVERY: Duration = Duration::minutes(1);

pub struct Keeper {
    pub what_if: WhatIf,
    pub live: Arc<Live>,
    pub boards: Arc<Boards>,
    pub archive: Option<PathBuf>,
    pub pool: PgPool,
    pub clock: Arc<dyn Clock>,
    pub tick: std::time::Duration,
}

impl Keeper {
    pub async fn run(self) {
        let mut failed: Option<OffsetDateTime> = None;
        let mut looked: Option<OffsetDateTime> = None;
        while self.what_if.is_set_up() {
            let Some(desk) = self.what_if.desk().await else {
                tokio::time::sleep(self.tick).await;
                continue;
            };
            let installed = &desk.installed;
            let Some(underlying) = Underlying::from_name(installed.ground.index().name()) else {
                return;
            };
            let now = self.clock.now();
            let is_due = failed.is_none_or(|at| now - at >= AGAIN_AFTER);
            if self.live.turn_on(underlying).is_ok() && is_due {
                let made = self.make_ready(installed, underlying).await;
                failed = made.is_err().then_some(now);
                if let Err(why) = made {
                    tracing::warn!("what if: no start for the running day: {why}");
                }
            }
            if looked.is_none_or(|at| now - at >= LOOKS_EVERY) {
                looked = Some(now);
                self.compare().await;
            }
            tokio::time::sleep(self.tick).await;
        }
    }

    async fn compare(&self) {
        let Some(archive) = &self.archive else {
            return;
        };
        for record in self.boards.not_compared() {
            let (archive, boards) = (archive.clone(), Arc::clone(&self.boards));
            let running = (self.live.running().cloned(), unix(self.clock.now()));
            let done = tokio::task::spawn_blocking(move || {
                compare(&archive, (&boards, running), &record);
            });
            if let Err(error) = done.await {
                tracing::warn!("a live day was not compared: {error}");
            }
        }
    }

    async fn make_ready(
        &self,
        installed: &Arc<Installed>,
        underlying: Underlying,
    ) -> Result<(), StartError> {
        let Some(day) = self.live.day(underlying) else {
            return Ok(());
        };
        let (date, expiry) = (day.of().date, day.of().expiry);
        let on = self.boards.on((&self.pool, &self.live), (underlying, date));
        let Some(board) = on.await? else {
            return Ok(());
        };
        board.start(&self.pool, installed, expiry).await?;
        Ok(())
    }
}

fn unix(at: OffsetDateTime) -> u64 {
    at.unix_timestamp().try_into().unwrap_or_default()
}

fn compare(
    archive: &Path,
    (boards, (running, now)): (&Boards, (Option<PathBuf>, u64)),
    record: &Record,
) {
    let its = (record.underlying, record.date);
    if !matches!(chain_day_files(archive, its.0, its.1), Ok(Some(_))) {
        return;
    }
    match archived_day(archive, its, record.hours()) {
        Ok(day) => {
            let used = boards.day_used(record, running, now);
            boards.compared(record, record.compared_with(&day, used.as_deref()));
        }
        Err(error) => tracing::warn!("{} on {} is not compared yet: {error}", its.0.name(), its.1),
    }
}
