use crate::clock::Clock;
use crate::live::desk::Live;
use crate::replay::live::board::{Boards, StartError};
use crate::replay::whatif::installed::{Installed, WhatIf};
use sqlx::PgPool;
use ssp_core::archive::layout::Underlying;
use std::sync::Arc;
use time::{Duration, OffsetDateTime};

const AGAIN_AFTER: Duration = Duration::minutes(5);

pub struct Keeper {
    pub what_if: WhatIf,
    pub live: Arc<Live>,
    pub boards: Arc<Boards>,
    pub pool: PgPool,
    pub clock: Arc<dyn Clock>,
    pub tick: std::time::Duration,
}

impl Keeper {
    pub async fn run(self) {
        let Some(desk) = self.what_if.desk().await else {
            return;
        };
        let installed = &desk.installed;
        let Some(underlying) = Underlying::from_name(installed.ground.index().name()) else {
            return;
        };
        let mut failed: Option<OffsetDateTime> = None;
        loop {
            let now = self.clock.now();
            let is_due = failed.is_none_or(|at| now - at >= AGAIN_AFTER);
            if self.live.turn_on(underlying).is_ok() && is_due {
                let made = self.make_ready(installed, underlying).await;
                failed = made.is_err().then_some(now);
                if let Err(why) = made {
                    tracing::warn!("what if: no start for the running day: {why}");
                }
            }
            tokio::time::sleep(self.tick).await;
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
