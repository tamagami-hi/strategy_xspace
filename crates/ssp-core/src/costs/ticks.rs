use crate::candles::share_scale::ShareScale;
use crate::candles::stock_price::StockPrices;
use crate::exchange::Exchange;
use crate::results::trades::OptionType;
use crate::sim::quote::Instrument;
use crate::tables::{InstrumentKind, in_force};
use csv::{ByteRecord, ReaderBuilder};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::ErrorKind;
use std::path::Path;
use std::str::from_utf8;
use time::Date;
use time::macros::format_description;

pub const OPTION_TICK_PAISE: i64 = 5;
pub const NSE_FINE_TICK_PAISE: i64 = 1;
pub const NSE_FINE_BELOW_PAISE: i64 = 25_000;
const COLUMNS: [&str; 8] = [
    "EXCH_ID",
    "SEGMENT",
    "INSTRUMENT",
    "UNDERLYING_SYMBOL",
    "SM_EXPIRY_DATE",
    "STRIKE_PRICE",
    "OPTION_TYPE",
    "TICK_SIZE",
];
const DERIVATIVES: &str = "D";
const OPTIONS: [&str; 2] = ["OPTIDX", "OPTSTK"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TickSource {
    Dhan,
    Nse,
    NseRule,
    Unknown,
}

impl TickSource {
    pub fn name(self) -> &'static str {
        match self {
            Self::Dhan => "dhan",
            Self::Nse => "nse",
            Self::NseRule => "nse_rule",
            Self::Unknown => "unknown",
        }
    }

    pub fn note(self) -> Option<&'static str> {
        match self {
            Self::Dhan | Self::Nse => None,
            Self::NseRule => Some("NSE's rule, its start date not known"),
            Self::Unknown => Some("tick unknown: floored at 1 paisa"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaleFloor {
    pub tick_paise: i64,
    pub source: TickSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TickRow {
    pub id: i64,
    pub underlying: String,
    pub instrument_kind: InstrumentKind,
    pub tick_paise: i64,
    pub effective_from: Date,
}

type Listed = (OptionType, i64, Date);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaleTicks {
    days: BTreeMap<Date, HashMap<Listed, i64>>,
    prices: Option<StockPrices>,
    nse: Vec<TickRow>,
}

#[derive(Debug, thiserror::Error)]
pub enum TickError {
    #[error("{path}: {problem}")]
    Unread { path: String, problem: String },
    #[error("{path}: no {column} column")]
    NoColumn { path: String, column: &'static str },
}

pub fn kept_name(date: Date) -> String {
    format!("{date}.csv.zst")
}

pub fn nse_rule(
    kind: InstrumentKind,
    exchange: Exchange,
    underlying_paise: Option<i64>,
) -> Option<i64> {
    match (kind, exchange) {
        (InstrumentKind::IndexOption, _) | (InstrumentKind::StockOption, Exchange::Bse) => {
            Some(OPTION_TICK_PAISE)
        }
        (InstrumentKind::StockOption, Exchange::Nse) => Some(match underlying_paise? {
            paise if paise < NSE_FINE_BELOW_PAISE => NSE_FINE_TICK_PAISE,
            _ => OPTION_TICK_PAISE,
        }),
        _ => None,
    }
}

fn paise_of(text: &str) -> Option<i64> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let (cents, rest) = fraction.split_at(fraction.len().min(2));
    if rest.bytes().any(|digit| digit != b'0') || !cents.bytes().all(|d| d.is_ascii_digit()) {
        return None;
    }
    let cents = format!("{cents:0<2}");
    whole
        .parse::<i64>()
        .ok()?
        .checked_mul(100)?
        .checked_add(cents.parse().ok()?)
}

fn whole_paise(text: &str) -> Option<i64> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    fraction
        .bytes()
        .all(|digit| digit == b'0')
        .then(|| whole.parse().ok())?
        .filter(|tick| *tick >= 1)
}

fn listed_row(cells: [&str; 8], exchange: Exchange, underlying: &str) -> Option<(Listed, i64)> {
    let [
        listed,
        segment,
        instrument,
        name,
        expiry,
        strike,
        side,
        tick,
    ] = cells;
    if listed != exchange.name()
        || segment != DERIVATIVES
        || !OPTIONS.contains(&instrument)
        || name != underlying
    {
        return None;
    }
    let expiry = Date::parse(expiry, format_description!("[year]-[month]-[day]")).ok()?;
    let side = match side {
        "CE" => OptionType::Ce,
        "PE" => OptionType::Pe,
        _ => return None,
    };
    Some(((side, paise_of(strike)?, expiry), whole_paise(tick)?))
}

fn read_day(
    path: &Path,
    exchange: Exchange,
    underlying: &str,
) -> Result<Option<HashMap<Listed, i64>>, TickError> {
    let shown = path.display().to_string();
    let unread = |problem: String| TickError::Unread {
        path: shown.clone(),
        problem,
    };
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(unread(error.to_string())),
    };
    let decoder = zstd::Decoder::new(file).map_err(|error| unread(error.to_string()))?;
    let mut reader = ReaderBuilder::new().from_reader(decoder);
    let header = reader
        .byte_headers()
        .map_err(|error| unread(error.to_string()))?
        .clone();
    let mut at = [0; COLUMNS.len()];
    for (place, column) in at.iter_mut().zip(COLUMNS) {
        *place = header
            .iter()
            .position(|cell| cell.trim_ascii() == column.as_bytes())
            .ok_or(TickError::NoColumn {
                path: shown.clone(),
                column,
            })?;
    }
    let mut held = HashMap::new();
    let mut record = ByteRecord::new();
    while reader
        .read_byte_record(&mut record)
        .map_err(|error| unread(error.to_string()))?
    {
        let cells = at
            .map(|column| from_utf8(record.get(column).unwrap_or_default()).map_or("", str::trim));
        if let Some((listed, tick)) = listed_row(cells, exchange, underlying) {
            held.insert(listed, tick);
        }
    }
    Ok(Some(held))
}

impl SaleTicks {
    pub const EMPTY: Self = Self {
        days: BTreeMap::new(),
        prices: None,
        nse: Vec::new(),
    };

    pub fn with_prices(self, prices: Option<StockPrices>) -> Self {
        Self { prices, ..self }
    }

    pub fn with_share(self, share: Option<ShareScale>) -> Self {
        let prices = self.prices;
        Self {
            prices: prices.map(|prices| prices.with_share(share)),
            ..self
        }
    }

    pub fn with_nse(self, rows: &[TickRow], underlying: &str) -> Self {
        let nse = rows
            .iter()
            .filter(|row| row.underlying == underlying)
            .cloned()
            .collect();
        Self { nse, ..self }
    }

    pub fn price_of(&self, date: Date, second: u64, spot: Option<i64>) -> Option<i64> {
        spot.or_else(|| self.prices.as_ref()?.last_before(date, second))
    }

    pub fn unpriced(&self, date: Date, second: u64) -> Option<String> {
        self.prices.as_ref()?.known_before(date, second).err()
    }

    pub fn read(
        folder: &Path,
        dates: &[Date],
        exchange: Exchange,
        underlying: &str,
    ) -> Result<Self, TickError> {
        let (read, mut unread) = Self::read_each(folder, dates, exchange, underlying);
        match unread.drain(..).next() {
            Some((_, error)) => Err(error),
            None => Ok(read),
        }
    }

    pub fn read_each(
        folder: &Path,
        dates: &[Date],
        exchange: Exchange,
        underlying: &str,
    ) -> (Self, Vec<(Date, TickError)>) {
        let mut days = BTreeMap::new();
        let mut unread = Vec::new();
        for date in dates {
            match read_day(&folder.join(kept_name(*date)), exchange, underlying) {
                Ok(Some(held)) => {
                    days.insert(*date, held);
                }
                Ok(None) => {}
                Err(error) => unread.push((*date, error)),
            }
        }
        let read = Self {
            days,
            ..Self::EMPTY
        };
        (read, unread)
    }

    pub fn floor(
        &self,
        date: Date,
        instrument: &Instrument,
        exchange: Exchange,
        underlying_paise: impl FnOnce() -> Option<i64>,
    ) -> Option<SaleFloor> {
        let kind = instrument.kind();
        if let Some(tick_paise) = self.listed(date, instrument) {
            return Some(SaleFloor {
                tick_paise,
                source: TickSource::Dhan,
            });
        }
        if let Some(tick_paise) = self.nse_tick(date, instrument, exchange) {
            return Some(SaleFloor {
                tick_paise,
                source: TickSource::Nse,
            });
        }
        if !kind.is_option() {
            return None;
        }
        let floor = match nse_rule(kind, exchange, underlying_paise()) {
            Some(tick_paise) => SaleFloor {
                tick_paise,
                source: TickSource::NseRule,
            },
            None => SaleFloor {
                tick_paise: NSE_FINE_TICK_PAISE,
                source: TickSource::Unknown,
            },
        };
        Some(floor)
    }

    fn listed(&self, date: Date, instrument: &Instrument) -> Option<i64> {
        let (side, strike_paise, expiry) = instrument.option_details()?;
        let held = self.days.get(&date)?;
        held.get(&(side, strike_paise, expiry)).copied()
    }

    fn nse_tick(&self, date: Date, instrument: &Instrument, exchange: Exchange) -> Option<i64> {
        if instrument.charged_on(exchange) != Exchange::Nse {
            return None;
        }
        let kind = instrument.kind();
        let row = in_force(
            &self.nse,
            |row| row.instrument_kind == kind,
            |row| row.effective_from,
            date,
        )?;
        Some(row.tick_paise)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/costs/ticks.rs"]
mod tests;
