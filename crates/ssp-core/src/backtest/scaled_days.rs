use crate::candles::share_scale::AsTraded;
use crate::results::settings::iso_date;
use crate::splits::StockSplit;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use time::Date;

const TEXT_PLACES: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScaledDays {
    #[serde(with = "iso_date")]
    pub from: Date,
    #[serde(with = "iso_date")]
    pub to: Date,
    pub days: u32,
    pub new_shares: i64,
    pub old_shares: i64,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "iso_date::option"
    )]
    pub first_day: Option<Date>,
}

impl ScaledDays {
    pub(super) fn of(date: Date, traded: &AsTraded) -> Self {
        let (new_shares, old_shares) = traded.ratio();
        Self {
            from: date,
            to: date,
            days: 1,
            new_shares,
            old_shares,
            first_day: traded.through,
        }
    }

    fn scale(&self) -> (i64, i64, Option<Date>) {
        (self.new_shares, self.old_shares, self.first_day)
    }

    pub fn traded_on(scales: &[Self], date: Date) -> Option<AsTraded> {
        let own = scales
            .iter()
            .find(|days| days.from <= date && date <= days.to)?;
        AsTraded::of_price(own.new_shares, own.old_shares)
    }
}

pub fn scaled_days(scales: &BTreeMap<Date, AsTraded>) -> Vec<ScaledDays> {
    let mut found: Vec<ScaledDays> = Vec::new();
    for (date, traded) in scales {
        let next = ScaledDays::of(*date, traded);
        match found.last_mut().filter(|days| days.scale() == next.scale()) {
            Some(days) => {
                days.to = next.to;
                days.days += 1;
            }
            None => found.push(next),
        }
    }
    found
}

pub fn times_text(new: i64, old: i64) -> String {
    let text = format!("{:.TEXT_PLACES$}", new as f64 / old as f64);
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    format!("× {trimmed}")
}

fn words(rows: &[StockSplit], days: &ScaledDays) -> String {
    let counted = rows.iter().filter(|split| {
        split.confirmed && days.to < split.first_day && Some(split.first_day) <= days.first_day
    });
    let named: Vec<String> = counted
        .map(|split| format!("its {}", split.words()))
        .collect();
    named.join(" and ")
}

pub fn put_back_words(rows: &[StockSplit], date: Date, traded: &AsTraded) -> Option<String> {
    let days = ScaledDays::of(date, traded);
    let symbol = rows.first()?.symbol.as_str();
    days.first_day.map(|_| {
        format!(
            "{symbol}'s share prices are put back as traded: {}, before {}",
            times_text(days.new_shares, days.old_shares),
            words(rows, &days)
        )
    })
}

pub fn scale_labels(rows: &[StockSplit], scales: &[ScaledDays]) -> Vec<String> {
    let mut told: Vec<ScaledDays> = Vec::new();
    for days in scales.iter().filter(|days| days.first_day.is_some()) {
        match told.iter_mut().find(|held| held.scale() == days.scale()) {
            Some(held) => {
                held.days += days.days;
                held.to = held.to.max(days.to);
            }
            None => told.push(days.clone()),
        }
    }
    let symbol = rows.first().map_or("", |split| split.symbol.as_str());
    let label = |days: &ScaledDays| {
        let count = match days.days {
            1 => "1 day".to_string(),
            many => format!("{many} days"),
        };
        format!(
            "{symbol}'s share prices are put back as traded on {count}: {}, before {}",
            times_text(days.new_shares, days.old_shares),
            words(rows, days)
        )
    };
    told.iter().map(label).collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/scaled_days.rs"]
mod tests;
