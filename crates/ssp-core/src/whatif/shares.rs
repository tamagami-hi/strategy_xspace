use crate::candles::error::CandleFileError;
use crate::candles::replay_day::equity_symbol;
use crate::results::ResultsError;
use crate::results::table::{Columns, Table, at, dates, days_date, field, optional, values};
use crate::whatif::lock::{Permit, shares_of};
use crate::whatif::past::minute_of;
use crate::whatif::spot::{Hours, MINUTE, Minutes};
use arrow::array::ArrayRef;
use arrow::datatypes::{DataType, Field, Float64Type, UInt16Type};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use time::Date;

pub const SHARES_SCHEMA: u32 = 1;
pub const BANKS: &str = "banks";
pub const HEAVIEST: usize = 5;
const BANK_SHARES: [&str; 7] = [
    "AXISBANK",
    "HDFCBANK",
    "ICICIBANK",
    "INDUSINDBK",
    "KOTAKBANK",
    "SBIN",
    "YESBANK",
];
const OLDEST_LIST_DAYS: i64 = 240;
const A_LEVEL: f64 = 100.0;

pub type Weights = BTreeMap<String, f64>;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct WeightLists(BTreeMap<Date, Weights>);

impl WeightLists {
    pub fn of(rows: impl IntoIterator<Item = (Date, String, f64)>) -> Self {
        let mut lists = Self::default();
        for (date, symbol, weight) in rows {
            lists.0.entry(date).or_default().insert(symbol, weight);
        }
        lists
    }

    pub fn on(&self, date: Date) -> Option<&Weights> {
        let (listed, weights) = self.0.range(..date).next_back()?;
        let is_fresh = (date - *listed).whole_days() <= OLDEST_LIST_DAYS;
        is_fresh.then_some(weights)
    }

    pub fn weight_of(&self, mover: &str, date: Date) -> Option<f64> {
        let weights = self.on(date)?;
        if mover != BANKS {
            return weights.get(mover).copied();
        }
        let banks = weights.iter().filter(|(name, _)| is_a_bank(name));
        let banks: f64 = banks.map(|(_, weight)| weight).sum();
        (banks > 0.0).then_some(banks)
    }

    pub fn movers(&self) -> Vec<String> {
        let ever: BTreeSet<&String> = self.0.values().flat_map(heaviest).collect();
        let shares = ever.into_iter().cloned();
        shares.chain([BANKS.to_string()]).collect()
    }

    pub fn asked(&self) -> BTreeSet<String> {
        let shares = self.movers().into_iter().filter(|name| name != BANKS);
        shares.chain(BANK_SHARES.map(str::to_string)).collect()
    }

    pub fn dates(&self) -> impl Iterator<Item = Date> + '_ {
        self.0.keys().copied()
    }
}

pub fn heaviest(weights: &Weights) -> Vec<&String> {
    let mut shares: Vec<(&String, f64)> = weights.iter().map(|(name, by)| (name, *by)).collect();
    shares.sort_by(|a, b| b.1.total_cmp(&a.1));
    let shares = shares.into_iter().take(HEAVIEST);
    shares.map(|(name, _)| name).collect()
}

pub fn is_a_bank(symbol: &str) -> bool {
    BANK_SHARES.contains(&symbol)
}

#[derive(Debug, Clone, PartialEq)]
pub struct MoverMinute {
    pub date: Date,
    pub minute: u16,
    pub weight: Option<f64>,
    pub level: Option<f64>,
}

pub type Closes = BTreeMap<String, Minutes>;

fn level(minutes: &Minutes, open: u64, second: u64) -> Option<f64> {
    match second == open {
        true => minutes.opened(second),
        false => minutes.at(second),
    }
}

pub fn closes_of(
    root: &Path,
    permit: &impl Permit,
    names: &BTreeMap<String, String>,
) -> Result<Closes, CandleFileError> {
    let exchange = permit.index().exchange();
    let symbol = |held: &String| equity_symbol(exchange, held);
    let symbols: Vec<String> = names.values().map(symbol).collect();
    let day = shares_of(root, permit, &symbols)?;
    let held = names.iter().filter_map(|(name, held)| {
        let cell = day.cell_of(&symbol(held))?;
        Some((name.clone(), Minutes::of_one(&day, cell)))
    });
    Ok(held.collect())
}

struct Lent<'a> {
    parts: Vec<(f64, &'a Minutes)>,
    open: u64,
}

impl Lent<'_> {
    fn weight(&self) -> f64 {
        self.parts.iter().map(|(weight, _)| weight).sum()
    }

    fn level(&self, second: u64) -> Option<f64> {
        let moved = self.parts.iter().map(|(weight, minutes)| {
            let of = |second: u64| level(minutes, self.open, second);
            Some(weight * (of(second)? / of(self.open)?).ln())
        });
        let moved: f64 = moved.sum::<Option<f64>>()?;
        Some(A_LEVEL * (moved / self.weight()).exp())
    }
}

fn banks<'a>(weights: &Weights, closes: &'a Closes, open: u64) -> Option<Lent<'a>> {
    let banks = weights.iter().filter(|(name, _)| is_a_bank(name));
    let parts = banks.map(|(name, weight)| Some((*weight, closes.get(name)?)));
    let parts = parts.collect::<Option<Vec<_>>>()?;
    (!parts.is_empty()).then_some(Lent { parts, open })
}

pub fn minutes_of(
    mover: &str,
    (date, hours): (Date, Hours),
    weights: Option<&Weights>,
    closes: &Closes,
) -> Vec<MoverMinute> {
    let (weight, lent) = match mover == BANKS {
        true => {
            let lent = weights.and_then(|weights| banks(weights, closes, hours.open));
            (lent.as_ref().map(Lent::weight), lent)
        }
        false => {
            let alone = |minutes| Lent {
                parts: vec![(1.0, minutes)],
                open: hours.open,
            };
            let weight = weights.and_then(|weights| weights.get(mover));
            (weight.copied(), closes.get(mover).map(alone))
        }
    };
    let seconds = (hours.open..=hours.close).step_by(MINUTE as usize);
    let of = |second: u64| MoverMinute {
        date,
        minute: minute_of(date, second),
        weight,
        level: lent.as_ref().and_then(|lent| lent.level(second)),
    };
    seconds.map(of).collect()
}

impl Table for MoverMinute {
    const SCHEMA: u32 = SHARES_SCHEMA;

    fn fields() -> Vec<Field> {
        vec![
            field("date", DataType::Date32, false),
            field("minute", DataType::UInt16, false),
            field("weight", DataType::Float64, true),
            field("level", DataType::Float64, true),
        ]
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        let rows = rows.iter();
        Ok(vec![
            dates(rows.clone().map(|row| row.date)),
            values::<UInt16Type, _>(rows.clone().map(|row| row.minute)),
            optional::<Float64Type, _>(rows.clone().map(|row| row.weight)),
            optional::<Float64Type, _>(rows.map(|row| row.level)),
        ])
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let (date, minute) = (columns.dates(), columns.u16());
        let weight = columns.primitive::<Float64Type>();
        let level = columns.primitive::<Float64Type>();
        let row = |row: usize| {
            Ok(MoverMinute {
                date: days_date("date", date.value(row))?,
                minute: minute.value(row),
                weight: at(weight, row),
                level: at(level, row),
            })
        };
        (0..columns.rows()).map(row).collect()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/shares.rs"]
mod tests;
