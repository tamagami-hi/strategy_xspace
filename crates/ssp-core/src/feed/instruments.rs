use super::address::Instrument;
use super::{Feed, FeedError};
use crate::archive::chain::columns::Side;
use crate::archive::layout::parse_date;
use crate::registry::attributes::KITE_TOKEN;
use crate::registry::key::{Key, SecurityKind};
use time::Date;

const PAISE_PER_RUPEE: i64 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KindFilter {
    Index,
    Equity,
    Future,
    Option,
}

impl KindFilter {
    pub fn parse(text: &str) -> Result<Self, FeedError> {
        match text {
            "IDX" => Ok(Self::Index),
            "EQ" => Ok(Self::Equity),
            "FUT" => Ok(Self::Future),
            "OPT" => Ok(Self::Option),
            _ => Err(FeedError::BadRequest(format!("{text} is not a kind"))),
        }
    }

    fn holds(self, kind: SecurityKind) -> bool {
        matches!(
            (self, kind),
            (
                Self::Index,
                SecurityKind::IndexSpot | SecurityKind::IndiaVix
            ) | (Self::Equity, SecurityKind::Stock)
                | (
                    Self::Future,
                    SecurityKind::IndexFuture | SecurityKind::StockFuture
                )
                | (
                    Self::Option,
                    SecurityKind::IndexOption | SecurityKind::StockOption
                )
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InstrumentQuery {
    pub q: Option<String>,
    pub kind: Option<KindFilter>,
    pub underlying: Option<String>,
    pub expiry: Option<Date>,
    pub date: Option<Date>,
    pub limit: usize,
    pub after: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstrumentRow {
    pub instrument: Instrument,
    pub first_date: Option<Date>,
    pub last_date: Option<Date>,
    pub has_seconds: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InstrumentPage {
    pub rows: Vec<InstrumentRow>,
    pub next_after: Option<u32>,
}

fn side_word(side: Side) -> &'static str {
    match side {
        Side::Call => "CE",
        Side::Put => "PE",
    }
}

fn word_fits(key: &Key, word: &str) -> bool {
    let upper = word.to_ascii_uppercase();
    if key.symbol().starts_with(&upper) || key.side().is_some_and(|side| side_word(side) == upper) {
        return true;
    }
    if let Some(date) = parse_date(word) {
        return key.expiry() == Some(date);
    }
    word.parse::<i64>()
        .ok()
        .and_then(|rupees| rupees.checked_mul(PAISE_PER_RUPEE))
        .is_some_and(|paise| key.strike_paise() == paise)
}

impl InstrumentQuery {
    fn fits(&self, key: &Key, seen: Option<(Date, Date)>) -> bool {
        self.kind.is_none_or(|kind| kind.holds(key.kind()))
            && self
                .underlying
                .as_deref()
                .is_none_or(|name| key.symbol() == name)
            && self
                .expiry
                .is_none_or(|expiry| key.expiry() == Some(expiry))
            && self
                .date
                .is_none_or(|date| seen.is_some_and(|(first, last)| (first..=last).contains(&date)))
            && self
                .q
                .as_deref()
                .is_none_or(|q| q.split_whitespace().all(|word| word_fits(key, word)))
    }
}

impl Feed {
    pub fn instruments(&self, query: &InstrumentQuery) -> InstrumentPage {
        let mut keys: Vec<(u32, &Key)> = self
            .registry
            .keys()
            .filter(|(id, _)| query.after.is_none_or(|after| *id > after))
            .collect();
        keys.sort_unstable_by_key(|(id, _)| *id);
        let mut page = InstrumentPage::default();
        for (id, key) in keys {
            let seen = self.registry.days_seen(id);
            if !query.fits(key, seen) {
                continue;
            }
            if page.rows.len() == query.limit {
                page.next_after = page.rows.last().and_then(|row| row.instrument.security_id);
                break;
            }
            page.rows.push(InstrumentRow {
                instrument: Instrument {
                    key: key.clone(),
                    security_id: Some(id),
                },
                first_date: seen.map(|(first, _)| first),
                last_date: seen.map(|(_, last)| last),
                has_seconds: seen.is_some(),
            });
        }
        page
    }

    pub fn instrument(&self, address: &str) -> Result<(InstrumentRow, Option<String>), FeedError> {
        let instrument = Instrument::resolve(&self.registry, address)?;
        let seen = instrument
            .security_id
            .and_then(|id| self.registry.days_seen(id));
        let token = instrument
            .security_id
            .and_then(|id| self.registry.attribute(id, KITE_TOKEN))
            .map(str::to_string);
        let has_seconds = instrument.security_id.is_none() || seen.is_some();
        Ok((
            InstrumentRow {
                instrument,
                first_date: seen.map(|(first, _)| first),
                last_date: seen.map(|(_, last)| last),
                has_seconds,
            },
            token,
        ))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/instruments.rs"]
mod tests;
