use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use csv::{ReaderBuilder, StringRecord};
use std::collections::BTreeMap;
use time::Date;
use time::macros::format_description;

const COLUMNS: [&str; 7] = [
    "instrument_token",
    "tradingsymbol",
    "name",
    "expiry",
    "strike",
    "instrument_type",
    "segment",
];
const TOKEN: usize = 0;
const SYMBOL: usize = 1;
const NAME: usize = 2;
const EXPIRY: usize = 3;
const STRIKE: usize = 4;
const KIND: usize = 5;
const SEGMENT: usize = 6;
const INDICES: &str = "INDICES";
const VIX: &str = "INDIA VIX";
const PAISE: f64 = 100.0;
const HIGHEST_STRIKE: f64 = 1e9;

#[derive(Debug, Clone, Copy)]
enum IndexAt {
    Symbol(&'static str),
    Token(u32),
}

const INDEX_ROWS: [(&str, IndexAt); 6] = [
    ("NIFTY", IndexAt::Symbol("NIFTY 50")),
    ("BANKNIFTY", IndexAt::Symbol("NIFTY BANK")),
    ("FINNIFTY", IndexAt::Symbol("NIFTY FIN SERVICE")),
    ("MIDCPNIFTY", IndexAt::Symbol("NIFTY MID SELECT")),
    ("SENSEX", IndexAt::Token(265)),
    ("BANKEX", IndexAt::Token(274_441)),
];

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ListError {
    #[error("the {0} list cannot be read: {1}")]
    Unread(&'static str, String),
    #[error("the {0} list has no {1} column")]
    NoColumn(&'static str, &'static str),
    #[error("the {0} list names nothing that is asked for ({1} rows cannot be used)")]
    Nothing(&'static str, u64),
    #[error("the lists name no index {0}")]
    NoIndex(String),
    #[error("the lists name no option of {0} that has not expired")]
    NoOptions(String),
}

pub type Tokens = [Option<u32>; 2];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub index: u32,
    pub expiry: Date,
    pub strikes: BTreeMap<i64, Tokens>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Lists {
    skipped: u64,
    indices: BTreeMap<String, u32>,
    options: BTreeMap<(String, Date), BTreeMap<i64, Tokens>>,
}

struct Line<'a> {
    at: [usize; COLUMNS.len()],
    record: &'a StringRecord,
}

impl Line<'_> {
    fn text(&self, column: usize) -> &str {
        let cell = self.record.get(self.at[column]);
        cell.unwrap_or_default().trim()
    }

    fn token(&self) -> Option<u32> {
        self.text(TOKEN).parse().ok()
    }
}

fn paise(text: &str) -> Option<i64> {
    let rupees: f64 = text.parse().ok()?;
    let is_a_strike = rupees > 0.0 && rupees < HIGHEST_STRIKE;
    is_a_strike.then(|| (rupees * PAISE).round() as i64)
}

fn date(text: &str) -> Option<Date> {
    Date::parse(text, format_description!("[year]-[month]-[day]")).ok()
}

pub fn lists_wanted() -> Vec<&'static str> {
    let segments = Exchange::ALL.map(Exchange::derivatives_segment);
    std::iter::once(Exchange::Nse.name())
        .chain(segments)
        .collect()
}

pub fn list_of(underlying: &str) -> Option<&'static str> {
    exchange_of(UnderlyingKind::Index, underlying).map(Exchange::derivatives_segment)
}

impl Lists {
    pub fn read(list: &'static str, bytes: &[u8]) -> Result<Self, ListError> {
        let unread = |error: csv::Error| ListError::Unread(list, error.to_string());
        let mut reader = ReaderBuilder::new().flexible(true).from_reader(bytes);
        let header = reader.headers().map_err(unread)?.clone();
        let mut at = [0; COLUMNS.len()];
        for (place, name) in at.iter_mut().zip(COLUMNS) {
            let found = header.iter().position(|cell| cell.trim() == name);
            *place = found.ok_or(ListError::NoColumn(list, name))?;
        }
        let mut lists = Self::default();
        let mut record = StringRecord::new();
        loop {
            let is_usable = match reader.read_record(&mut record) {
                Ok(true) => lists.hold(&Line {
                    at,
                    record: &record,
                }),
                Ok(false) => break,
                Err(error) if error.is_io_error() => return Err(unread(error)),
                Err(_) => None,
            };
            lists.skipped += u64::from(is_usable.is_none());
        }
        match lists.indices.is_empty() && lists.options.is_empty() {
            true => Err(ListError::Nothing(list, lists.skipped)),
            false => Ok(lists),
        }
    }

    pub fn with(mut self, other: Self) -> Self {
        self.skipped += other.skipped;
        self.indices.extend(other.indices);
        self.options.extend(other.options);
        self
    }

    pub fn skipped(&self) -> u64 {
        self.skipped
    }

    fn hold(&mut self, line: &Line<'_>) -> Option<()> {
        if line.text(SEGMENT) == INDICES {
            let symbol = line.text(SYMBOL).to_string();
            self.indices.insert(symbol, line.token()?);
            return Some(());
        }
        let side = match line.text(KIND) {
            "CE" => 0,
            "PE" => 1,
            _ => return Some(()),
        };
        let name = line.text(NAME);
        if !INDEX_ROWS.iter().any(|(index, _)| *index == name) {
            return Some(());
        }
        let key = (name.to_string(), date(line.text(EXPIRY))?);
        let strike = paise(line.text(STRIKE))?;
        let token = line.token()?;
        let strikes = self.options.entry(key).or_default();
        strikes.entry(strike).or_default()[side] = Some(token);
        Some(())
    }

    pub fn vix(&self) -> Result<u32, ListError> {
        let vix = self.indices.get(VIX).copied();
        vix.ok_or_else(|| ListError::NoIndex(VIX.to_string()))
    }

    pub fn index(&self, underlying: &str) -> Result<u32, ListError> {
        let row = INDEX_ROWS.iter().find(|(name, _)| *name == underlying);
        let token = row.and_then(|(_, at)| match at {
            IndexAt::Token(token) => Some(*token),
            IndexAt::Symbol(symbol) => self.indices.get(*symbol).copied(),
        });
        token.ok_or_else(|| ListError::NoIndex(underlying.to_string()))
    }

    pub fn of(&self, underlying: &str, today: Date) -> Result<Listed, ListError> {
        let index = self.index(underlying)?;
        let from = (underlying.to_string(), today);
        let nearest = self.options.range(from..).next();
        let ((_, expiry), strikes) = nearest
            .filter(|((name, _), _)| name == underlying)
            .ok_or_else(|| ListError::NoOptions(underlying.to_string()))?;
        Ok(Listed {
            index,
            expiry: *expiry,
            strikes: strikes.clone(),
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/live/lists.rs"]
mod tests;
