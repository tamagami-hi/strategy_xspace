use crate::Runtime;
use crate::clock::Clock;
use crate::config::AppConfig;
use crate::db::tables::{self, TablesError};
use crate::live::desk::{Live, index_exchange};
use crate::live::hours::{Today, today};
use crate::live::standing::{Facts, Line};
use sqlx::PgPool;
use ssp_core::archive::layout::{Underlying, running_files};
use ssp_core::exchange::Exchange;
use ssp_core::live::followed::Followed;
use ssp_core::live::recorder::{Asked, RecorderError};
use ssp_core::tables::{HolidayRow, SessionRow};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use time::{Date, Duration, OffsetDateTime};
use tokio::task::JoinSet;

const LAST_MINUTE_WITHIN: Duration = Duration::minutes(2);
const INDICES: [&str; 6] = [
    "NIFTY",
    "BANKNIFTY",
    "FINNIFTY",
    "MIDCPNIFTY",
    "SENSEX",
    "BANKEX",
];

struct Runner {
    live: Arc<Live>,
    pool: PgPool,
    clock: Arc<dyn Clock>,
    tick: std::time::Duration,
}

struct Calendar {
    sessions: Vec<SessionRow>,
    holidays: Vec<HolidayRow>,
}

impl Calendar {
    async fn read(pool: &PgPool) -> Result<Self, TablesError> {
        Ok(Self {
            sessions: tables::sessions(pool).await?,
            holidays: tables::holidays(pool).await?,
        })
    }

    fn today(&self, now: OffsetDateTime, exchanges: &[Exchange]) -> Today {
        today(now, &self.sessions, &self.holidays, exchanges)
    }
}

fn unix(at: OffsetDateTime) -> u64 {
    at.unix_timestamp().try_into().unwrap_or(0)
}

fn last_written(running: &Path, date: Date) -> Option<OffsetDateTime> {
    let names = INDICES.into_iter().filter_map(Underlying::from_name);
    let files = names.filter_map(|underlying| running_files(running, underlying, date).ok());
    let written = files.flatten().filter_map(|file| {
        let held = std::fs::metadata(&file.path).ok()?;
        held.modified().ok().map(OffsetDateTime::from)
    });
    written.max()
}

#[derive(Default)]
struct Following {
    date: Option<Date>,
    days: BTreeMap<Underlying, (Followed, Option<&'static str>)>,
}

impl Following {
    fn followed(&mut self, live: &Live, calendar: &Calendar, now: OffsetDateTime) {
        let Some(running) = live.running() else {
            return;
        };
        for underlying in live.turned_on() {
            let exchange = index_exchange(underlying);
            let today = calendar.today(now, exchange.as_slice());
            let Some(hours) = today.hours() else {
                continue;
            };
            let asked = Asked {
                underlying,
                date: hours.date,
                open: unix(hours.open),
                close: unix(hours.close),
            };
            let new = || (Followed::of(running.clone(), asked), None);
            self.days.entry(underlying).or_insert_with(new);
        }
    }

    async fn take_in(&mut self, live: &Live, now: OffsetDateTime) {
        for (underlying, (mut followed, told)) in std::mem::take(&mut self.days) {
            let read = tokio::task::spawn_blocking(move || {
                let taken = followed.take_in(unix(now));
                (followed, taken)
            });
            let (followed, taken) = match read.await {
                Ok(read) => read,
                Err(error) => {
                    tracing::warn!("live: {}'s reading ended: {error}", underlying.name());
                    continue;
                }
            };
            if taken != Ok(0)
                && let Some(day) = followed.day()
            {
                live.show(underlying, day.clone());
            }
            let trouble = taken.as_ref().err().map(RecorderError::name);
            if let Err(error) = &taken
                && trouble != told
            {
                tracing::warn!("live: {}: {error}", underlying.name());
            }
            self.days.insert(underlying, (followed, trouble));
        }
    }

    async fn step(&mut self, live: &Live, calendar: &Calendar, now: OffsetDateTime) {
        let today = calendar.today(now, &Exchange::ALL);
        if self.date.replace(today.date()) != Some(today.date()) {
            self.days.clear();
        }
        live.begin(today);
        let running = live
            .running()
            .filter(|running| running.join("INDICES").is_dir());
        let file = running.and_then(|running| last_written(running, today.date()));
        let facts = Facts {
            now,
            today,
            has_a_source: live.is_set_up() || running.is_some(),
            line: Line::NotSetUp,
            file,
            before: live.standing(),
        };
        live.stand(facts.standing());
        let is_over = |close| now > close + LAST_MINUTE_WITHIN;
        let hours = today
            .hours()
            .filter(|hours| now >= hours.open && !is_over(hours.close));
        if hours.is_some() {
            self.followed(live, calendar, now);
            self.take_in(live, now).await;
        }
    }
}

pub fn begin(
    config: &AppConfig,
    pool: Option<&PgPool>,
    runtime: &Runtime,
    tasks: &mut JoinSet<()>,
) -> Arc<Live> {
    let live = Arc::new(Live::of(&config.live, config.running_dir.clone()));
    if let Some(pool) = pool {
        let runner = Runner {
            live: live.clone(),
            pool: pool.clone(),
            clock: runtime.clock.clone(),
            tick: runtime.job_tick,
        };
        tasks.spawn(runner.run());
    }
    live
}

impl Runner {
    async fn run(self) {
        let mut following = Following::default();
        let mut calendar = None;
        loop {
            match Calendar::read(&self.pool).await {
                Ok(read) => calendar = Some(read),
                Err(error) => tracing::warn!("live: the calendar was not read: {error}"),
            }
            if let Some(calendar) = &calendar {
                following.step(&self.live, calendar, self.clock.now()).await;
            }
            tokio::time::sleep(self.tick).await;
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/live/run.rs"]
mod tests;
