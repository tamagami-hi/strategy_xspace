use super::value::{Metric, sum};
use crate::results::daily::DayStatus;
use crate::results::view::ViewDay;
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeriesDay {
    pub date: Date,
    pub traded: bool,
    pub gross_pnl: Option<i64>,
    pub spread_slippage: Option<i64>,
    pub pct_slippage: Option<i64>,
    pub charges: Option<i64>,
    pub net_pnl: Option<i64>,
}

pub fn series(days: &[ViewDay]) -> Vec<SeriesDay> {
    let mut series: Vec<SeriesDay> = days
        .iter()
        .filter(|view| !view.day.status.is_gap())
        .map(|view| {
            let flat = !view.kept;
            let booked = |value: Option<i64>| if flat { Some(0) } else { value };
            SeriesDay {
                date: view.day.date,
                traded: view.kept && view.day.status == DayStatus::Traded,
                gross_pnl: booked(view.day.gross_pnl),
                spread_slippage: booked(view.day.spread_slippage),
                pct_slippage: booked(view.pct_slippage),
                charges: booked(view.day.charges),
                net_pnl: booked(view.day.net_pnl),
            }
        })
        .collect();
    series.sort_by_key(|day| day.date);
    series
}

pub fn total(series: &[SeriesDay], value: impl Fn(&SeriesDay) -> Option<i64>, n: usize) -> Metric {
    Metric::paise(sum(series.iter().map(value)), n)
}

pub fn extreme_day(series: &[SeriesDay], best: bool) -> Metric {
    let known: Option<Vec<(Date, i64)>> = series
        .iter()
        .map(|day| day.net_pnl.map(|net| (day.date, net)))
        .collect();
    let chosen = known.and_then(|days| {
        days.into_iter().reduce(|kept, next| {
            let better = if best {
                next.1 > kept.1
            } else {
                next.1 < kept.1
            };
            if better { next } else { kept }
        })
    });
    let mut metric = Metric::paise(chosen.map(|(_, net)| net), series.len());
    metric.date = chosen.map(|(date, _)| date);
    metric
}

pub fn days_traded(series: &[SeriesDay]) -> usize {
    series.iter().filter(|day| day.traded).count()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/days.rs"]
mod tests;
