use super::address::Origin;
use super::{Feed, FeedError};
use crate::archive::chain::axes::scan_day_axes;
use crate::archive::layout::{Underlying, chain_day_files, parse_date};
use crate::calendar::days::IndexDay;
use crate::exchange::{INDIA_VIX, UnderlyingKind, exchange_of};
use crate::instrument::{DayKeys, InstrumentKey, Kind, OptionSide};
use crate::registry::register::source_of;
use crate::scan::{Holding, ScanIndex};
use crate::store::source_grid::chain_day_keys;
use std::collections::BTreeMap;
use time::Date;

const PAISE_PER_RUPEE: i64 = 100;
const INDIA_VIX_CHAIN: &str = "NIFTY";

pub type Spans = BTreeMap<InstrumentKey, (Date, Date)>;

pub fn kind_named(text: &str) -> Result<Kind, FeedError> {
    Kind::from_prefix(text).ok_or_else(|| FeedError::BadRequest(format!("{text} is not a kind")))
}

pub const UNDERLYING_NEEDED: &str = "underlying";
pub const DAY_NEEDED: &str = "date";

pub fn missing(
    underlying: Option<&str>,
    date: Option<Date>,
    expiry: Option<Date>,
) -> Vec<&'static str> {
    let mut missing = Vec::new();
    if underlying.is_none_or(str::is_empty) {
        missing.push(UNDERLYING_NEEDED);
    }
    if date.is_none() && expiry.is_none() {
        missing.push(DAY_NEEDED);
    }
    missing
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstrumentQuery {
    pub underlying: String,
    pub date: Option<Date>,
    pub expiry: Option<Date>,
    pub kind: Option<Kind>,
    pub q: Option<String>,
    pub limit: usize,
    pub after: Option<InstrumentKey>,
}

#[derive(Debug, Clone, Copy)]
pub struct Listed<'a> {
    pub days: &'a [IndexDay],
    pub scans: &'a ScanIndex,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstrumentRow {
    pub key: InstrumentKey,
    pub first_date: Option<Date>,
    pub last_date: Option<Date>,
    pub broker_token: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InstrumentPage {
    pub rows: Vec<InstrumentRow>,
    pub next_after: Option<InstrumentKey>,
}

fn word_fits(key: &InstrumentKey, word: &str) -> bool {
    let upper = word.to_ascii_uppercase();
    let side = key.side();
    if key.name().starts_with(&upper) || (side != OptionSide::None && side.name() == upper) {
        return true;
    }
    if let Some(date) = parse_date(word) {
        return key.expiry() == Some(date);
    }
    word.parse::<i64>()
        .ok()
        .and_then(|rupees| rupees.checked_mul(PAISE_PER_RUPEE))
        .is_some_and(|paise| i64::from(key.strike_paise()) == paise)
}

fn chain_named(name: &str) -> Option<Underlying> {
    let chain = if name == INDIA_VIX {
        INDIA_VIX_CHAIN
    } else {
        name
    };
    exchange_of(UnderlyingKind::Index, chain)?;
    Underlying::from_name(chain)
}

fn joined(left: Option<(Date, Date)>, right: Option<(Date, Date)>) -> Option<(Date, Date)> {
    match (left, right) {
        (Some((first, last)), Some((other_first, other_last))) => {
            Some((first.min(other_first), last.max(other_last)))
        }
        (one, None) | (None, one) => one,
    }
}

impl InstrumentQuery {
    fn fits(&self, key: &InstrumentKey) -> bool {
        key.name() == self.underlying
            && self.kind.is_none_or(|kind| key.kind() == kind)
            && self
                .expiry
                .is_none_or(|expiry| key.expiry() == Some(expiry))
            && self.after.is_none_or(|after| *key > after)
            && self
                .q
                .as_deref()
                .is_none_or(|q| q.split_whitespace().all(|word| word_fits(key, word)))
    }

    pub fn matrix_date(&self, latest_future: impl Fn(&str, Date) -> Option<Date>) -> Option<Date> {
        self.date
            .or_else(|| latest_future(&self.underlying, self.expiry?))
    }
}

impl Listed<'_> {
    pub fn chain_days(&self, name: &str, expiry: Option<Date>) -> Vec<Date> {
        let Some(underlying) = chain_named(name) else {
            return Vec::new();
        };
        let source = source_of(underlying);
        self.days
            .iter()
            .filter(|day| day.files.underlying == underlying)
            .filter(|day| expiry.is_none_or(|expiry| day.expiry_date() == Some(expiry)))
            .map(|day| day.files.date)
            .filter(|date| self.scans.accepted(*date, &source))
            .collect()
    }

    fn chain_span(&self, key: &InstrumentKey) -> Option<(Date, Date)> {
        let days = match key.kind() {
            Kind::Opt => self.chain_days(key.name(), Some(key.expiry()?)),
            Kind::Idx => self.chain_days(key.name(), None),
            _ => return None,
        };
        Some((*days.iter().min()?, *days.iter().max()?))
    }

    pub fn dated(&self, rows: &mut [InstrumentRow], spans: &Spans) {
        for row in rows {
            let span = joined(self.chain_span(&row.key), spans.get(&row.key).copied());
            row.first_date = span.map(|(first, _)| first);
            row.last_date = span.map(|(_, last)| last);
        }
    }
}

impl Feed {
    fn chain_keys(&self, underlying: Underlying, date: Date) -> Result<Option<DayKeys>, FeedError> {
        if let Some(stored) = self.stored_source(Origin::Chain(underlying), date) {
            return Ok(Some(stored.grid().keys().clone()));
        }
        let listed = chain_day_files(&self.archive, underlying, date)
            .map_err(|error| FeedError::Internal(error.to_string()))?;
        Ok(listed.and_then(|files| chain_day_keys(&scan_day_axes(&files)).ok()))
    }

    pub fn instruments(
        &self,
        query: &InstrumentQuery,
        listed: Listed<'_>,
        held: &[Holding],
    ) -> Result<InstrumentPage, FeedError> {
        let mut found: BTreeMap<InstrumentKey, Option<u64>> = BTreeMap::new();
        let days = match (query.date, query.expiry) {
            (Some(date), _) => vec![date],
            (None, Some(expiry)) => listed.chain_days(&query.underlying, Some(expiry)),
            (None, None) => Vec::new(),
        };
        if let Some(underlying) = chain_named(&query.underlying) {
            for date in days {
                let Some(keys) = self.chain_keys(underlying, date)? else {
                    continue;
                };
                let fitting = keys.keys().iter().filter(|key| query.fits(key));
                found.extend(fitting.map(|key| (*key, None)));
            }
        }
        for holding in held.iter().filter(|holding| query.fits(&holding.key)) {
            found.insert(holding.key, holding.kite_token);
        }
        let mut rows: Vec<InstrumentRow> = found
            .into_iter()
            .take(query.limit.saturating_add(1))
            .map(|(key, broker_token)| InstrumentRow {
                key,
                first_date: None,
                last_date: None,
                broker_token,
            })
            .collect();
        let more = rows.len() > query.limit;
        rows.truncate(query.limit);
        let next_after = rows.last().filter(|_| more).map(|row| row.key);
        Ok(InstrumentPage { rows, next_after })
    }

    pub fn holds(&self, key: &InstrumentKey, listed: Listed<'_>) -> Result<bool, FeedError> {
        let Some(underlying) = chain_named(key.name()) else {
            return Ok(false);
        };
        let days = match key.kind() {
            Kind::Idx => return Ok(!listed.chain_days(key.name(), None).is_empty()),
            Kind::Opt => listed.chain_days(key.name(), key.expiry()),
            _ => return Ok(false),
        };
        for date in days.into_iter().rev() {
            if let Some(keys) = self.chain_keys(underlying, date)?
                && keys.slot(key).is_some()
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/instruments.rs"]
mod tests;
