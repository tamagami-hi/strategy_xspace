use crate::live::hours::{Hours, Today};
use crate::live::settings::{LiveSettings, LiveSetup, Unusable};
use crate::live::standing::{For, From, Line, Standing, State, for_everybody};
use serde_json::{Value, json};
use ssp_core::archive::chain::header::IST;
use ssp_core::archive::layout::Underlying;
use ssp_core::exchange::{Exchange, INDIA_VIX, UnderlyingKind, exchange_of};
use ssp_core::live::day::{DayOf, RunningDay};
use ssp_core::live::minute::Minute;
use ssp_core::live::quotes::Quotes;
use ssp_core::live::rows::Newest;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use time::OffsetDateTime;

const MILLIS: i64 = 1_000;
const COMES_WITHIN: u64 = 40;
const MOST_OF_A_NAME: usize = 10;
const THE_LINE_WINS_FOR: u64 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotTurnedOn {
    #[error("the running day is not open: {}", .0.name())]
    NotOpen(State),
    #[error("live prices are kept for indices only")]
    NotAnIndex,
}

pub const LINE_ERROR: &str = "line_error";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reader {
    Admin,
    Others,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Warning {
    pub name: &'static str,
    pub of: String,
}

pub(super) type Handed = (DayOf, Vec<Minute>);

struct Held {
    today: Option<Today>,
    standing: Standing,
    line: Line,
    days: BTreeMap<Underlying, Option<Arc<RunningDay>>>,
    handed: BTreeMap<Underlying, Handed>,
    gives: BTreeSet<Underlying>,
    newest: BTreeMap<Underlying, Newest>,
    quotes: BTreeMap<(Underlying, From), Arc<Quotes>>,
    warnings: BTreeSet<Warning>,
}

pub struct Live {
    running: Option<PathBuf>,
    missing: Vec<&'static str>,
    unusable: Vec<Unusable>,
    settings: Option<Box<LiveSettings>>,
    held: Mutex<Held>,
}

fn before_the_line(is_set_up: bool) -> Line {
    match is_set_up {
        true => Line::Waiting {
            what: For::Token,
            expected: None,
            reason: None,
        },
        false => Line::NotSetUp,
    }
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
        let (missing, unusable, settings) = match setup {
            LiveSetup::Off { missing, unusable } => (missing.clone(), unusable.clone(), None),
            LiveSetup::On(settings) => (Vec::new(), Vec::new(), Some(settings.clone())),
        };
        Self {
            running,
            missing,
            unusable,
            held: Mutex::new(Held {
                today: None,
                standing: Standing::UNKNOWN,
                line: before_the_line(settings.is_some()),
                days: BTreeMap::new(),
                handed: BTreeMap::new(),
                gives: BTreeSet::new(),
                newest: BTreeMap::new(),
                quotes: BTreeMap::new(),
                warnings: BTreeSet::new(),
            }),
            settings,
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn running(&self) -> Option<&PathBuf> {
        self.running.as_ref()
    }

    pub fn settings(&self) -> Option<&LiveSettings> {
        self.settings.as_deref()
    }

    pub fn line(&self) -> Line {
        self.held().line
    }

    pub(super) fn say(&self, line: Line) {
        self.held().line = line;
    }

    pub(super) fn warn(&self, name: &'static str, of: impl Into<String>) -> bool {
        let of = of.into();
        let mut held = self.held();
        let alike = held.warnings.iter().filter(|held| held.name == name);
        alike.count() < MOST_OF_A_NAME && held.warnings.insert(Warning { name, of })
    }

    pub(super) fn line_gives(&self, underlying: Underlying) -> bool {
        let held = self.held();
        matches!(held.line, Line::Delivers { .. }) && held.gives.contains(&underlying)
    }

    pub(super) fn give(&self, underlying: Underlying, gives: bool) {
        let mut held = self.held();
        match gives {
            true => held.gives.insert(underlying),
            false => held.gives.remove(&underlying),
        };
    }

    pub(super) fn hand(&self, of: DayOf, minutes: Vec<Minute>) {
        let mut held = self.held();
        let (_, waiting) = held
            .handed
            .entry(of.underlying)
            .or_insert_with(|| (of, Vec::new()));
        waiting.extend(minutes);
    }

    pub(super) fn handed(&self, underlying: Underlying) -> Option<Handed> {
        self.held().handed.remove(&underlying)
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

    pub fn newest(&self, underlying: Underlying) -> Option<Newest> {
        self.held().newest.get(&underlying).copied()
    }

    pub(crate) fn reach(&self, underlying: Underlying, newest: Option<Newest>) {
        let mut held = self.held();
        let had = held.newest.get(&underlying).map(|newest| newest.second);
        let is_known = |newest: &Newest| newest.closes.index.is_some();
        let is_farther = |newest: &Newest| had.is_none_or(|had| newest.second > had);
        if let Some(newest) = newest.filter(is_known).filter(is_farther) {
            held.newest.insert(underlying, newest);
        }
    }

    pub fn quotes(&self, underlying: Underlying) -> Option<(From, Arc<Quotes>)> {
        let held = self.held();
        let of = |from: From| Some((from, Arc::clone(held.quotes.get(&(underlying, from))?)));
        match (of(From::Line), of(From::File)) {
            (Some(line), Some(file)) if line.1.second + THE_LINE_WINS_FOR < file.1.second => {
                Some(file)
            }
            (line, file) => line.or(file),
        }
    }

    pub(super) fn quote(&self, underlying: Underlying, from: From, quotes: Option<Quotes>) {
        if let Some(quotes) = quotes {
            let mut held = self.held();
            held.quotes.insert((underlying, from), Arc::new(quotes));
        }
    }

    pub(super) fn turned_on(&self) -> Vec<Underlying> {
        self.held().days.keys().copied().collect()
    }

    pub(crate) fn begin(&self, today: Today) {
        let mut held = self.held();
        if held
            .today
            .as_ref()
            .is_some_and(|held| held.date() != today.date())
        {
            held.days.clear();
            held.handed.clear();
            held.gives.clear();
            held.newest.clear();
            held.quotes.clear();
            held.warnings.clear();
            held.line = before_the_line(self.settings.is_some());
            held.standing = Standing::UNKNOWN;
        }
        held.today = Some(today);
    }

    pub(crate) fn stand(&self, standing: Standing) {
        self.held().standing = standing;
    }

    pub(crate) fn show(&self, underlying: Underlying, day: RunningDay) {
        if let Some(held) = self.held().days.get_mut(&underlying) {
            *held = Some(Arc::new(day));
        }
    }

    pub fn view(&self, reader: Reader, now: OffsetDateTime) -> Value {
        let held = self.held();
        let is_admin = reader == Reader::Admin;
        let names = |is_shown: bool| {
            if is_shown {
                self.missing.as_slice()
            } else {
                &[]
            }
        };
        let hours = held.today.as_ref().and_then(Today::hours);
        let ts = |pick: fn(&Hours) -> OffsetDateTime| hours.map(|hours| millis(pick(hours)));
        let standing = &held.standing;
        let price = standing.last_price.map(|price| {
            json!({
                "ts": millis(price.at),
                "from": price.from.name(),
            })
        });
        let days = held.days.iter();
        let unusable = self.unusable.iter().filter(|_| is_admin);
        json!({
            "now_ts": millis(now),
            "date": now.to_offset(IST).date().to_string(),
            "state": standing.state.name(),
            "opens_ts": ts(|hours| hours.open),
            "closes_ts": ts(|hours| hours.close),
            "missing_settings": names(is_admin),
            "unusable_settings": unusable
                .map(|held| json!({"name": held.name, "why": held.why}))
                .collect::<Vec<_>>(),
            "waiting_for": standing.waiting_for.map(|what| what.name()),
            "expected_ts": standing.expected.map(millis),
            "reason": standing.reason.map(|reason| if is_admin { reason } else { for_everybody(reason) }),
            "since_ts": standing.since.map(millis),
            "last_price": price,
            "underlyings": days
                .map(|(underlying, day)| day_view(*underlying, day.as_deref(), unix(now)))
                .collect::<Vec<_>>(),
            "snapshots": [],
            "warnings": held.warnings.iter()
                .filter(|warning| is_admin || warning.name != LINE_ERROR)
                .map(|warning| json!({"name": warning.name, "of": warning.of}))
                .collect::<Vec<_>>(),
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
