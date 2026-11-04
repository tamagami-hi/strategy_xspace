use super::days::SeriesDay;
use super::stats::drawdowns::{DayPnl, deepest, episodes, time_under_water};
use super::stats::inference::{newey_west_lags, newey_west_t};
use super::stats::moments::{excess_kurtosis, floats, mean, skew};
use super::stats::periods::{iso_week_totals, month_totals};
use super::stats::ratios::{calmar, gain_to_pain, omega, recovery_factor};
use super::stats::streaks::longest_streaks;
use super::stats::tail::{
    cornish_fisher_var, expected_shortfall, historical_var, jarque_bera_p, tail_ratio,
};
use super::value::{Measured, Metric, Unit, Value};
use crate::results::settings::iso_date;
use crate::results::view::ViewDay;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use time::Date;

const TOP_EPISODES: usize = 5;
const TAIL_95: f64 = 0.05;
const TAIL_99: f64 = 0.01;

pub type Periods = BTreeMap<String, i64>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawdownRow {
    #[serde(with = "iso_date::option")]
    pub start: Option<Date>,
    #[serde(with = "iso_date")]
    pub trough: Date,
    #[serde(with = "iso_date::option")]
    pub recovery: Option<Date>,
    pub depth: i64,
    pub trading_days: u32,
    pub calendar_days: u32,
    pub censored: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DayFigures {
    pub expectancy_day: Metric,
    pub avg_day: Metric,
    pub win_days_share: Metric,
    pub intraday_worst: Metric,
    pub time_under_water: Metric,
    pub calmar: Metric,
    pub omega_0: Metric,
    pub gain_to_pain: Metric,
    pub recovery_factor: Metric,
    pub t_stat_nw: Metric,
    pub var_95: Metric,
    pub var_99: Metric,
    pub es_95: Metric,
    pub es_99: Metric,
    pub cf_var_95: Metric,
    pub tail_ratio: Metric,
    pub skew: Metric,
    pub excess_kurtosis: Metric,
    pub jarque_bera_p: Metric,
    pub streak_win_days: Metric,
    pub streak_loss_days: Metric,
    pub pnl_by_week: Measured<Periods>,
    pub pnl_by_month: Measured<Periods>,
    pub drawdowns_top5: Measured<Vec<DrawdownRow>>,
}

pub fn day_figures(
    series: &[SeriesDay],
    days: &[ViewDay],
    sessions_per_year: Option<f64>,
) -> DayFigures {
    let n = series.len();
    let known: Option<Vec<DayPnl>> = series
        .iter()
        .map(|day| {
            day.net_pnl.map(|net| DayPnl {
                date: day.date,
                net,
            })
        })
        .collect();
    let dated = known.as_deref();
    let plain: Option<Vec<i64>> = dated.map(|days| days.iter().map(|day| day.net).collect());
    let net = plain.as_deref();
    let values = net.map(floats);
    let values = values.as_deref();
    let paise = |value: Option<f64>| Metric::real(value, n, Unit::Paise);
    let number = |value: Option<f64>| Metric::number(value, n);
    let tail = |measure: fn(&[i64], f64) -> Option<f64>, share: f64| {
        paise(net.and_then(|net| measure(net, share)))
    };
    let streaks = net.and_then(longest_streaks);
    let streak = |found: Option<usize>| {
        Metric::new(
            found.map(|count| Value::Whole(count as i64)),
            n,
            Unit::Count,
        )
    };
    let months = dated.map(month_totals);
    let monthly: Option<Vec<i128>> = months
        .as_ref()
        .map(|found| found.values().copied().collect());
    let lags = newey_west_lags(n);
    DayFigures {
        expectancy_day: paise(values.and_then(mean)),
        avg_day: paise(values.and_then(mean)),
        win_days_share: win_days(series),
        intraday_worst: intraday_worst(days),
        time_under_water: Metric::real(net.and_then(time_under_water), n, Unit::Ratio),
        calmar: number(
            net.zip(sessions_per_year)
                .and_then(|(net, year)| calmar(net, year)),
        ),
        omega_0: number(net.and_then(|net| omega(net, 0))),
        gain_to_pain: number(monthly.as_deref().and_then(gain_to_pain)),
        recovery_factor: number(net.and_then(recovery_factor)),
        t_stat_nw: number(values.and_then(|values| newey_west_t(values, lags))),
        var_95: tail(historical_var, TAIL_95),
        var_99: tail(historical_var, TAIL_99),
        es_95: tail(expected_shortfall, TAIL_95),
        es_99: tail(expected_shortfall, TAIL_99),
        cf_var_95: tail(cornish_fisher_var, TAIL_95),
        tail_ratio: number(net.and_then(tail_ratio)),
        skew: number(values.and_then(skew)),
        excess_kurtosis: number(values.and_then(excess_kurtosis)),
        jarque_bera_p: number(values.and_then(jarque_bera_p)),
        streak_win_days: streak(streaks.map(|found| found.wins)),
        streak_loss_days: streak(streaks.map(|found| found.losses)),
        pnl_by_week: periods(dated.map(week_names), n),
        pnl_by_month: periods(months.map(month_names), n),
        drawdowns_top5: Measured::new(dated.and_then(top_episodes), n, Unit::Paise),
    }
}

fn win_days(series: &[SeriesDay]) -> Metric {
    let traded: Option<Vec<i64>> = series
        .iter()
        .filter(|day| day.traded)
        .map(|day| day.net_pnl)
        .collect();
    let Some(traded) = traded else {
        return Metric::new(
            None,
            series.iter().filter(|day| day.traded).count(),
            Unit::Ratio,
        );
    };
    Metric::ratio(traded.iter().filter(|net| **net > 0).count(), traded.len())
}

fn intraday_worst(days: &[ViewDay]) -> Metric {
    let kept = days.iter().filter(|view| view.kept);
    let lowest = kept.clone().map(|view| view.day.max_open_loss).min();
    Metric::paise(lowest, kept.count())
}

fn periods(found: Option<Option<Periods>>, n: usize) -> Measured<Periods> {
    Measured::new(found.flatten(), n, Unit::Paise)
}

fn month_names(months: BTreeMap<(i32, u8), i128>) -> Option<Periods> {
    named(months, |(year, month)| format!("{year}-{month:02}"))
}

fn week_names(days: &[DayPnl]) -> Option<Periods> {
    named(iso_week_totals(days), |(year, week)| {
        format!("{year}-W{week:02}")
    })
}

fn named(totals: BTreeMap<(i32, u8), i128>, name: impl Fn((i32, u8)) -> String) -> Option<Periods> {
    totals
        .into_iter()
        .map(|(period, total)| Some((name(period), i64::try_from(total).ok()?)))
        .collect()
}

fn top_episodes(days: &[DayPnl]) -> Option<Vec<DrawdownRow>> {
    deepest(&episodes(days), TOP_EPISODES)
        .into_iter()
        .map(|episode| {
            Some(DrawdownRow {
                start: episode.start,
                trough: episode.trough,
                recovery: episode.recovery,
                depth: i64::try_from(episode.depth).ok()?,
                trading_days: u32::try_from(episode.trading_days).ok()?,
                calendar_days: u32::try_from(episode.calendar_days).ok()?,
                censored: episode.recovery.is_none(),
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/day_figures.rs"]
mod tests;
