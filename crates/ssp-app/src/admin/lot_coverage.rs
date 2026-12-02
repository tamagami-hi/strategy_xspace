use crate::auth::login::unix_ms;
use crate::db::lot_lists::FileRead;
use serde_json::{Value, json};
use ssp_core::calendar::market::is_trading_day;
use ssp_core::exchange::Exchange;
use ssp_core::tables::HolidayRow;
use std::collections::BTreeMap;
use time::Date;

#[derive(Debug, Clone, PartialEq)]
pub struct CoveredDay {
    pub date: Date,
    pub market_day: bool,
    pub nse: Option<Value>,
    pub dhan: Option<Value>,
    pub disagreements: i64,
}

impl CoveredDay {
    pub fn view(&self) -> Value {
        json!({
            "date": self.date.to_string(),
            "market_day": self.market_day,
            "nse": self.nse,
            "dhan": self.dhan,
            "disagreements": self.disagreements,
        })
    }
}

fn file_view(file: &FileRead) -> Value {
    json!({
        "file": file.file_name,
        "sha256": file.file_sha256,
        "lots": file.lots,
        "read_ts": unix_ms(file.read_at),
        "error": file.error,
    })
}

pub fn covered_days(
    files: &[FileRead],
    disagreeing: &[(Date, i64)],
    holidays: &[HolidayRow],
    today: Date,
) -> Vec<CoveredDay> {
    let mut by_day: BTreeMap<Date, (Option<Value>, Option<Value>)> = BTreeMap::new();
    for file in files {
        let held = by_day.entry(file.day).or_default();
        match file.source.as_str() {
            "nse" => held.0 = Some(file_view(file)),
            _ => held.1 = Some(file_view(file)),
        }
    }
    let disagreeing: BTreeMap<Date, i64> = disagreeing.iter().copied().collect();
    let Some(first) = by_day.keys().next().copied() else {
        return Vec::new();
    };
    let last = by_day
        .keys()
        .next_back()
        .copied()
        .unwrap_or(first)
        .max(today);
    let mut days = Vec::new();
    let mut date = first;
    while date <= last {
        let market_day = is_trading_day(holidays, Exchange::Nse, date);
        let (nse, dhan) = by_day.remove(&date).unwrap_or_default();
        if market_day || nse.is_some() || dhan.is_some() {
            days.push(CoveredDay {
                date,
                market_day,
                nse,
                dhan,
                disagreements: disagreeing.get(&date).copied().unwrap_or(0),
            });
        }
        let Some(next) = date.next_day() else {
            break;
        };
        date = next;
    }
    days
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/admin/lot_coverage.rs"]
mod tests;
