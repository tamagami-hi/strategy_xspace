use super::*;
use crate::metrics::days::series;
use crate::metrics::stats::fixture::assert_near;
use crate::metrics::support::{traded, view_day};
use crate::metrics::value::Value;
use crate::results::daily::DayStatus;
use time::macros::date;

fn days() -> Vec<ViewDay> {
    vec![
        traded(date!(2026 - 08 - 03), 50_000, 1_000, 250, 3_000),
        traded(date!(2026 - 08 - 04), -80_000, 2_000, 300, 3_200),
        view_day(date!(2026 - 08 - 05), DayStatus::NoTrade, None),
        view_day(date!(2026 - 08 - 07), DayStatus::NoData, None),
        traded(date!(2026 - 08 - 10), 20_000, 500, 100, 2_900),
        traded(date!(2026 - 09 - 01), 30_000, 500, 100, 2_900),
    ]
}

fn figures(days: &[ViewDay], sessions_per_year: Option<f64>) -> DayFigures {
    day_figures(&series(days), days, sessions_per_year)
}

fn real(metric: &Metric) -> Option<f64> {
    match metric.value {
        Some(Value::Real(value)) => Some(value),
        Some(Value::Whole(value)) => Some(value as f64),
        None => None,
    }
}

#[test]
fn the_days_worked_by_hand() {
    let found = figures(&days(), Some(250.0));
    assert_near(real(&found.avg_day), 1_450.0, 1e-9);
    assert_eq!(found.avg_day.n, 5);
    assert_near(real(&found.expectancy_day), 1_450.0, 1e-9);
    assert_near(real(&found.win_days_share), 0.75, 1e-15);
    assert_eq!(found.win_days_share.n, 4);
    assert_near(real(&found.time_under_water), 0.8, 1e-15);
    assert_near(real(&found.calmar), 250.0 * 1_450.0 / 83_500.0, 1e-10);
    assert_near(real(&found.omega_0), 90_750.0 / 83_500.0, 1e-12);
    assert_near(real(&found.recovery_factor), 7_250.0 / 83_500.0, 1e-12);
    assert_eq!(found.streak_win_days, Metric::count(2, 5));
    assert_eq!(found.streak_loss_days, Metric::count(1, 5));
}

#[test]
fn weeks_and_months_are_named_and_summed() {
    let found = figures(&days(), None);
    let months = found.pnl_by_month.value.expect("months");
    assert_eq!(months.get("2026-08"), Some(&-19_750));
    assert_eq!(months.get("2026-09"), Some(&27_000));
    let weeks = found.pnl_by_week.value.expect("weeks");
    assert_eq!(weeks.get("2026-W32"), Some(&-36_750));
    assert_eq!(weeks.get("2026-W33"), Some(&17_000));
    assert_eq!(weeks.get("2026-W36"), Some(&27_000));
    assert_eq!(found.pnl_by_week.n, 5);
    assert_eq!(found.pnl_by_month.unit, Unit::Paise);
}

#[test]
fn gain_to_pain_reads_the_months() {
    let found = figures(&days(), None);
    assert_near(real(&found.gain_to_pain), 7_250.0 / 19_750.0, 1e-12);
}

#[test]
fn the_deepest_episodes_are_listed_with_their_dates() {
    let found = figures(&days(), None);
    let rows = found.drawdowns_top5.value.expect("episodes");
    assert_eq!(
        rows,
        vec![DrawdownRow {
            start: Some(date!(2026 - 08 - 03)),
            trough: date!(2026 - 08 - 04),
            recovery: None,
            depth: 83_500,
            trading_days: 4,
            calendar_days: 29,
            censored: true,
        }]
    );
    assert_eq!(found.drawdowns_top5.n, 5);
}

#[test]
fn intraday_worst_is_the_lowest_of_the_kept_days() {
    let mut days = days();
    days[0].day.max_open_loss = -9_000;
    days[1].day.max_open_loss = -120_000;
    days[4].day.max_open_loss = -300_000;
    days[4].kept = false;
    let found = figures(&days, None);
    assert_eq!(found.intraday_worst, Metric::paise(Some(-120_000), 4));
}

#[test]
fn a_calmar_without_sessions_is_unknown() {
    assert_eq!(figures(&days(), None).calmar.value, None);
}

#[test]
fn a_tail_is_a_positive_loss_in_paise() {
    let found = figures(&days(), None);
    assert_near(real(&found.var_95), 83_500.0 - 0.2 * 83_500.0, 1e-9);
    assert_near(real(&found.es_95), 83_500.0, 1e-9);
    assert_eq!(found.var_95.unit, Unit::Paise);
    assert_eq!(found.skew.unit, Unit::Number);
}

#[test]
fn an_unknown_day_leaves_every_figure_resting_on_it_unknown() {
    let mut days = days();
    days[1].day.net_pnl = None;
    let found = figures(&days, Some(250.0));
    for metric in [
        &found.avg_day,
        &found.expectancy_day,
        &found.time_under_water,
        &found.calmar,
        &found.t_stat_nw,
        &found.var_95,
        &found.jarque_bera_p,
        &found.streak_win_days,
    ] {
        assert_eq!(metric.value, None);
        assert_eq!(metric.n, 5);
    }
    assert_eq!(found.pnl_by_month.value, None);
    assert_eq!(found.drawdowns_top5.value, None);
}
