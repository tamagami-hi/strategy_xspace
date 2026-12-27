use crate::live::hours::{Hours, Today};
use crate::live::settings::{LiveSetup, Unusable};
use crate::live::standing::{From, Standing, State};
use serde_json::{Value, json};
use ssp_core::archive::chain::header::IST;
use ssp_core::archive::layout::Underlying;
use ssp_core::exchange::{Exchange, INDIA_VIX, UnderlyingKind, exchange_of};
use ssp_core::live::day::RunningDay;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use time::OffsetDateTime;

const MILLIS: i64 = 1_000;
const COMES_WITHIN: u64 = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotTurnedOn {
    #[error("the running day is not open: {}", .0.name())]
    NotOpen(State),
    #[error("live prices are kept for indices only")]
    NotAnIndex,
}

struct Held {
    today: Option<Today>,
    standing: Standing,
    days: BTreeMap<Underlying, Option<Arc<RunningDay>>>,
}

pub struct Live {
    running: Option<PathBuf>,
    missing: Vec<&'static str>,
    unusable: Vec<Unusable>,
    held: Mutex<Held>,
}

fn millis(at: OffsetDateTime) -> i64 {
    at.unix_timestamp() * MILLIS
}

fn unix(now: OffsetDateTime) -> u64 {
    now.unix_timestamp().try_into().unwrap_or(0)
}

pub fn index_exchange(underlying: Underlying) -> Option<Exchange> {
    let name = underlying.name();
    exchange_of(UnderlyingKind::Index, name).filter(|_| name != INDIA_VIX)
}

impl Live {
    pub fn of(setup: &LiveSetup, running: Option<PathBuf>) -> Self {
        let (missing, unusable) = match setup {
            LiveSetup::Off { missing, unusable } => (missing.clone(), unusable.clone()),
            LiveSetup::On(_) => (Vec::new(), Vec::new()),
        };
        Self {
            running,
            missing,
            unusable,
            held: Mutex::new(Held {
                today: None,
                standing: Standing::UNKNOWN,
                days: BTreeMap::new(),
            }),
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn running(&self) -> Option<&PathBuf> {
        self.running.as_ref()
    }

    pub fn is_set_up(&self) -> bool {
        self.missing.is_empty() && self.unusable.is_empty()
    }

    pub fn standing(&self) -> Standing {
        self.held().standing
    }

    pub fn turn_on(&self, underlying: Underlying) -> Result<(), NotTurnedOn> {
        index_exchange(underlying).ok_or(NotTurnedOn::NotAnIndex)?;
        let mut held = self.held();
        match held.standing.state {
            State::Live | State::Waiting if held.today.is_some() => {
                held.days.entry(underlying).or_default();
                Ok(())
            }
            state => Err(NotTurnedOn::NotOpen(state)),
        }
    }

    pub fn day(&self, underlying: Underlying) -> Option<Arc<RunningDay>> {
        self.held().days.get(&underlying)?.clone()
    }

    pub(super) fn turned_on(&self) -> Vec<Underlying> {
        self.held().days.keys().copied().collect()
    }

    pub(super) fn begin(&self, today: Today) {
        let mut held = self.held();
        if held
            .today
            .as_ref()
            .is_some_and(|held| held.date() != today.date())
        {
            held.days.clear();
            held.standing = Standing::UNKNOWN;
        }
        held.today = Some(today);
    }

    pub(super) fn stand(&self, standing: Standing) {
        self.held().standing = standing;
    }

    pub(super) fn show(&self, underlying: Underlying, day: RunningDay) {
        if let Some(held) = self.held().days.get_mut(&underlying) {
            *held = Some(Arc::new(day));
        }
    }

    pub fn view(&self, now: OffsetDateTime) -> Value {
        let held = self.held();
        let hours = held.today.as_ref().and_then(Today::hours);
        let ts = |pick: fn(&Hours) -> OffsetDateTime| hours.map(|hours| millis(pick(hours)));
        let standing = &held.standing;
        let price = standing.last_price.map(|price| {
            json!({
                "ts": millis(price.at),
                "from": match price.from { From::Line => "line", From::File => "file" },
            })
        });
        let days = held.days.iter();
        let unusable = self.unusable.iter();
        json!({
            "now_ts": millis(now),
            "date": now.to_offset(IST).date().to_string(),
            "state": standing.state.name(),
            "opens_ts": ts(|hours| hours.open),
            "closes_ts": ts(|hours| hours.close),
            "missing_settings": self.missing,
            "unusable_settings": unusable
                .map(|held| json!({"name": held.name, "why": held.why}))
                .collect::<Vec<_>>(),
            "waiting_for": standing.waiting_for.map(|what| what.name()),
            "expected_ts": standing.expected.map(millis),
            "reason": standing.reason,
            "since_ts": standing.since.map(millis),
            "last_price": price,
            "underlyings": days
                .map(|(underlying, day)| day_view(*underlying, day.as_deref(), unix(now)))
                .collect::<Vec<_>>(),
            "snapshots": [],
        })
    }
}

fn day_view(underlying: Underlying, day: Option<&RunningDay>, now: u64) -> Value {
    let due = now.saturating_sub(COMES_WITHIN);
    let missing = day.map(|day| day.missing(due)).unwrap_or_default();
    json!({
        "underlying": underlying.name(),
        "expiry": day.map(|day| day.of().expiry.to_string()),
        "minutes": day.map_or(0, |day| day.minutes().count()),
        "missing_minutes": missing.iter().map(|ends| ends * MILLIS as u64).collect::<Vec<_>>(),
        "refused": null,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/live/desk.rs"]
mod tests;
