use crate::Runtime;
use crate::clock::Clock;
use crate::config::AppConfig;
use crate::db::tables::{self, TablesError};
use crate::live::desk::{Live, index_exchange};
use crate::live::hours::{Hours, Today, today};
use crate::live::line::INDICES;
use crate::live::morning::Morning;
use crate::live::standing::{Facts, For, From, LINE_LOST, Line};
use sqlx::PgPool;
use ssp_core::archive::layout::{Underlying, running_files};
use ssp_core::exchange::Exchange;
use ssp_core::live::followed::Followed;
use ssp_core::live::recorder::{Asked, Recorder, RecorderError};
use ssp_core::tables::{HolidayRow, SessionRow};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use time::{Date, Duration, OffsetDateTime};
use tokio::task::JoinSet;

const LAST_MINUTE_WITHIN: Duration = Duration::minutes(2);
const NO_HOLIDAYS: &str = "no_holidays";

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

    fn hours_of(&self, underlying: Underlying, now: OffsetDateTime) -> Option<Hours> {
        let exchange = index_exchange(underlying)?;
        self.today(now, &[exchange]).hours().copied()
    }

    fn knows_the_holidays_of(&self, year: i32) -> bool {
        self.holidays.iter().any(|row| row.date.year() == year)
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

struct Following {
    clock: Arc<dyn Clock>,
    pause: std::time::Duration,
    date: Option<Date>,
    days: BTreeMap<Underlying, (Followed, Option<&'static str>)>,
    morning: Option<JoinSet<()>>,
}

fn held(followed: &Followed) -> usize {
    followed.day().map_or(0, |day| day.minutes().count())
}

impl Following {
    fn of(clock: Arc<dyn Clock>, pause: std::time::Duration) -> Self {
        Self {
            clock,
            pause,
            date: None,
            days: BTreeMap::new(),
            morning: None,
        }
    }

    fn followed(&mut self, live: &Live, calendar: &Calendar, now: OffsetDateTime) {
        for underlying in live.turned_on() {
            let Some(hours) = calendar.hours_of(underlying, now) else {
                continue;
            };
            let asked = Asked {
                underlying,
                date: hours.date,
                open: unix(hours.open),
                close: unix(hours.close),
            };
            let new = || (Followed::of(live.running().cloned(), asked), None);
            self.days.entry(underlying).or_insert_with(new);
        }
    }

    async fn take_in(&mut self, live: &Live, now: OffsetDateTime) {
        for (underlying, (mut followed, told)) in std::mem::take(&mut self.days) {
            let had = held(&followed);
            let handed = live.handed(underlying);
            let line_stands = live.line_gives(underlying);
            let read = tokio::task::spawn_blocking(move || {
                let ours = handed.map(|(of, minutes)| followed.take_line(&of, minutes));
                let theirs = followed.take_in(unix(now), line_stands);
                let trouble = ours.and_then(Result::err).or(theirs.err());
                (followed, trouble)
            });
            let (followed, trouble) = match read.await {
                Ok(read) => read,
                Err(error) => {
                    tracing::warn!("live: {}'s reading ended: {error}", underlying.name());
                    continue;
                }
            };
            live.reach(underlying, followed.recorder().and_then(Recorder::newest));
            let quotes = followed.recorder().and_then(Recorder::quotes);
            live.quote(underlying, From::File, quotes);
            if held(&followed) != had
                && let Some(day) = followed.day()
            {
                live.show(underlying, day.clone());
            }
            let name = trouble.as_ref().map(RecorderError::name);
            if let Some(error) = trouble.filter(|_| name != told) {
                tracing::warn!("live: {}: {error}", underlying.name());
            }
            self.days.insert(underlying, (followed, name));
        }
    }

    fn warn_of_holidays(&self, live: &Live, calendar: &Calendar) {
        let days = self
            .days
            .values()
            .filter_map(|(followed, _)| followed.day());
        for year in days.map(|day| day.of().expiry.year()) {
            if !calendar.knows_the_holidays_of(year) && live.warn(NO_HOLIDAYS, year.to_string()) {
                tracing::warn!("live: no holiday of {year} is known, the year of an expiry");
            }
        }
    }

    fn open_the_line(&mut self, live: &Arc<Live>, calendar: &Calendar, today: &Today) {
        let (Some(settings), Some(hours)) = (live.settings(), today.hours()) else {
            return;
        };
        let now = self.clock.now();
        if let Some(morning) = &mut self.morning {
            if let Some(Err(error)) = morning.try_join_next() {
                tracing::warn!("live: the line ended: {error}");
                live.say(Line::Stopped { reason: LINE_LOST });
            }
            return;
        }
        if now < hours.token_from() {
            return live.say(Line::Waiting {
                what: For::Token,
                expected: Some(hours.token_from()),
                reason: None,
            });
        }
        if now >= hours.close {
            return;
        }
        let indices = INDICES.into_iter().filter_map(Underlying::from_name);
        let each = indices.filter_map(|index| Some((index, calendar.hours_of(index, now)?)));
        let morning = Morning {
            live: live.clone(),
            settings: settings.clone(),
            clock: self.clock.clone(),
            hours: *hours,
            each: each.collect(),
            pause: self.pause,
        };
        self.morning
            .get_or_insert_with(JoinSet::new)
            .spawn(morning.run());
    }

    async fn step(&mut self, live: &Arc<Live>, calendar: &Calendar) {
        let now = self.clock.now();
        let today = calendar.today(now, &Exchange::ALL);
        if self.date.replace(today.date()) != Some(today.date()) {
            self.days.clear();
            self.morning = None;
        }
        live.begin(today);
        self.open_the_line(live, calendar, &today);
        let running = live
            .running()
            .filter(|running| running.join("INDICES").is_dir());
        let file = running.and_then(|running| last_written(running, today.date()));
        let facts = Facts {
            now,
            today,
            has_a_source: live.settings().is_some() || running.is_some(),
            line: live.line(),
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
            self.warn_of_holidays(live, calendar);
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
        let mut following = Following::of(self.clock, self.tick);
        let mut calendar = None;
        loop {
            match Calendar::read(&self.pool).await {
                Ok(read) => calendar = Some(read),
                Err(error) => tracing::warn!("live: the calendar was not read: {error}"),
            }
            if let Some(calendar) = &calendar {
                following.step(&self.live, calendar).await;
            }
            tokio::time::sleep(self.tick).await;
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/live/run.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/app/live/whole_morning.rs"]
mod whole_morning;
