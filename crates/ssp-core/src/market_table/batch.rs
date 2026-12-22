use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::market_table::minutes::{MinuteRow, Pricing, merge_minutes, minute_rows, minutes_file};
use crate::market_table::rows::{
    MarketError, MarketRow, QUOTES, market_file, market_row, merge_into,
};
use crate::scan::SourceDay;
use crate::tables::{RiskFreeRateRow, SessionRow};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use time::Date;

pub const CHUNK_DATES: usize = 30;
const NIFTY: &str = "NIFTY";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedDay {
    pub underlying: String,
    pub date: Date,
    pub error: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarketBatch {
    pub rows: u64,
    pub minute_rows: u64,
    pub refused: Vec<RefusedDay>,
    pub merges: u64,
}

type Held = BTreeMap<Underlying, BTreeMap<Date, (MarketRow, Vec<MinuteRow>)>>;

fn refused(underlying: Underlying, date: Date, error: &MarketError) -> RefusedDay {
    RefusedDay {
        underlying: underlying.name().to_string(),
        date,
        error: error.to_string(),
    }
}

fn opened(
    archive: &Path,
    (underlying, date): (Underlying, Date),
    columns: &[crate::archive::chain::columns::Column],
) -> Result<DayColumns, MarketError> {
    DayColumns::open(archive, underlying, date, columns).map_err(|error| MarketError::Day {
        underlying: underlying.name().to_string(),
        date,
        error,
    })
}

fn read_date(
    archive: &Path,
    (date, due): (Date, &[Underlying]),
    pricing: Pricing<'_>,
    (held, batch): (&mut Held, &mut MarketBatch),
) {
    let nifty = Underlying::from_name(NIFTY);
    let marks = nifty
        .filter(|nifty| due.iter().any(|underlying| underlying != nifty))
        .and_then(|nifty| opened(archive, (nifty, date), &[]).ok());
    for underlying in due {
        match opened(archive, (*underlying, date), &QUOTES) {
            Ok(day) => {
                let day = Arc::new(day);
                let vix = match Some(*underlying) == nifty {
                    true => Some(day.as_ref()),
                    false => marks.as_ref(),
                };
                let row = market_row(&day, vix, pricing.sessions, pricing.rates);
                let minutes = minute_rows(&day, pricing);
                held.entry(*underlying)
                    .or_default()
                    .insert(date, (row, minutes));
            }
            Err(error) => batch.refused.push(refused(*underlying, date, &error)),
        }
    }
}

fn merged(
    data: &Path,
    underlying: Underlying,
    days: &[(Date, MarketRow, Vec<MinuteRow>)],
) -> Result<(), MarketError> {
    let rows: Vec<MarketRow> = days.iter().map(|(_, row, _)| row.clone()).collect();
    merge_into(&market_file(data, underlying), rows)?;
    let minutes: Vec<MinuteRow> = days
        .iter()
        .flat_map(|(_, _, minutes)| minutes.iter().cloned())
        .collect();
    if !minutes.is_empty() {
        merge_minutes(&minutes_file(data, underlying), minutes)?;
    }
    Ok(())
}

fn merge_all(data: &Path, held: Held, batch: &mut MarketBatch) {
    for (underlying, days) in held {
        let days: Vec<(Date, MarketRow, Vec<MinuteRow>)> = days
            .into_iter()
            .map(|(date, (row, minutes))| (date, row, minutes))
            .collect();
        batch.merges += 1;
        match merged(data, underlying, &days) {
            Ok(()) => {
                batch.rows += days.len() as u64;
                let minutes = days.iter().map(|(_, _, minutes)| minutes.len() as u64);
                batch.minute_rows += minutes.sum::<u64>();
            }
            Err(error) => {
                let each = days
                    .iter()
                    .map(|(date, _, _)| refused(underlying, *date, &error));
                batch.refused.extend(each);
            }
        }
    }
}

pub fn write_market_dates(
    (archive, data): (&Path, &Path),
    days: &[SourceDay],
    (sessions, rates): (&[SessionRow], &[RiskFreeRateRow]),
    stop: &dyn Fn() -> bool,
    chunk_dates: usize,
) -> MarketBatch {
    let mut by_date: BTreeMap<Date, Vec<Underlying>> = BTreeMap::new();
    for day in days {
        let due = by_date.entry(day.date).or_default();
        if !due.contains(&day.underlying) {
            due.push(day.underlying);
        }
    }
    let pricing = Pricing { rates, sessions };
    let dates: Vec<(Date, Vec<Underlying>)> = by_date.into_iter().collect();
    let mut batch = MarketBatch::default();
    for chunk in dates.chunks(chunk_dates.max(1)) {
        let mut held = Held::new();
        let mut stopped = false;
        for (date, due) in chunk {
            if stop() {
                stopped = true;
                break;
            }
            read_date(archive, (*date, due), pricing, (&mut held, &mut batch));
        }
        merge_all(data, held, &mut batch);
        if stopped {
            break;
        }
    }
    batch
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/market_table/batch.rs"]
mod tests;
