use super::drawdowns::DayPnl;
use std::collections::BTreeMap;

pub fn month_totals(days: &[DayPnl]) -> BTreeMap<(i32, u8), i128> {
    totals(days, |day| (day.date.year(), day.date.month() as u8))
}

pub fn iso_week_totals(days: &[DayPnl]) -> BTreeMap<(i32, u8), i128> {
    totals(days, |day| {
        let (year, week, _) = day.date.to_iso_week_date();
        (year, week)
    })
}

fn totals(days: &[DayPnl], period: impl Fn(&DayPnl) -> (i32, u8)) -> BTreeMap<(i32, u8), i128> {
    let mut found = BTreeMap::new();
    for day in days {
        *found.entry(period(day)).or_insert(0) += i128::from(day.net);
    }
    found
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/metrics/stats/periods.rs"]
mod tests;
