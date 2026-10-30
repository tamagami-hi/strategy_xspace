use super::*;
use crate::metrics::days::series;
use crate::metrics::support::{net_day, traded, view_day};
use crate::results::daily::DayStatus;
use crate::results::view::ViewDay;
use time::macros::date;

fn drawdown(days: &[ViewDay]) -> Drawdown {
    max_drawdown(&series(days))
}

fn whole(metric: &Metric) -> Option<Value> {
    metric.value
}

#[test]
fn an_unrecovered_drawdown_runs_from_its_peak_to_the_end_and_is_censored() {
    let days = [
        traded(date!(2026 - 08 - 03), 50_000, 1_000, 250, 3_000),
        traded(date!(2026 - 08 - 04), -80_000, 2_000, 300, 3_200),
        view_day(date!(2026 - 08 - 05), DayStatus::NoTrade, None),
        view_day(date!(2026 - 08 - 07), DayStatus::NoData, None),
        traded(date!(2026 - 08 - 10), 20_000, 500, 100, 2_900),
        traded(date!(2026 - 08 - 11), 30_000, 500, 100, 2_900),
    ];
    let found = drawdown(&days);
    assert_eq!(whole(&found.depth), Some(Value::Whole(83_500)));
    assert_eq!(found.depth.n, 5);
    assert_eq!(
        found.depth.episode,
        Some(Episode {
            start: Some(date!(2026 - 08 - 03)),
            trough: date!(2026 - 08 - 04),
            recovery: None,
        })
    );
    assert_eq!(whole(&found.trading_days), Some(Value::Whole(4)));
    assert_eq!(whole(&found.calendar_days), Some(Value::Whole(8)));
    assert_eq!(found.trading_days.censored, Some(true));
    assert_eq!(found.calendar_days.censored, Some(true));
}

#[test]
fn a_loss_on_the_first_day_is_a_drawdown_from_the_run_s_start() {
    let days = [
        net_day(date!(2026 - 09 - 01), -10_000),
        net_day(date!(2026 - 09 - 02), 4_000),
        net_day(date!(2026 - 09 - 03), 6_000),
        net_day(date!(2026 - 09 - 04), -5_000),
        net_day(date!(2026 - 09 - 07), 5_000),
    ];
    let found = drawdown(&days);
    assert_eq!(whole(&found.depth), Some(Value::Whole(10_000)));
    assert_eq!(
        found.depth.episode,
        Some(Episode {
            start: None,
            trough: date!(2026 - 09 - 01),
            recovery: Some(date!(2026 - 09 - 03)),
        })
    );
    assert_eq!(whole(&found.trading_days), Some(Value::Whole(3)));
    assert_eq!(whole(&found.calendar_days), Some(Value::Whole(3)));
    assert_eq!(found.trading_days.censored, Some(false));
}

#[test]
fn the_deepest_episode_is_reported_and_the_first_trough_wins_a_tie() {
    let days = [
        net_day(date!(2026 - 09 - 01), 10_000),
        net_day(date!(2026 - 09 - 02), -3_000),
        net_day(date!(2026 - 09 - 03), 3_000),
        net_day(date!(2026 - 09 - 04), 5_000),
        net_day(date!(2026 - 09 - 07), -7_000),
        net_day(date!(2026 - 09 - 08), 7_000),
        net_day(date!(2026 - 09 - 09), -7_000),
        net_day(date!(2026 - 09 - 14), 7_000),
    ];
    let found = drawdown(&days);
    assert_eq!(whole(&found.depth), Some(Value::Whole(7_000)));
    assert_eq!(
        found.depth.episode,
        Some(Episode {
            start: Some(date!(2026 - 09 - 04)),
            trough: date!(2026 - 09 - 07),
            recovery: Some(date!(2026 - 09 - 08)),
        })
    );
    assert_eq!(whole(&found.trading_days), Some(Value::Whole(2)));
    assert_eq!(whole(&found.calendar_days), Some(Value::Whole(4)));
}

#[test]
fn no_loss_below_the_peak_is_a_drawdown_of_zero_with_no_episode() {
    let days = [
        net_day(date!(2026 - 09 - 01), 1_000),
        net_day(date!(2026 - 09 - 02), 0),
        net_day(date!(2026 - 09 - 03), 2_000),
    ];
    let found = drawdown(&days);
    assert_eq!(whole(&found.depth), Some(Value::Whole(0)));
    assert_eq!(found.depth.episode, None);
    assert_eq!(whole(&found.trading_days), Some(Value::Whole(0)));
    assert_eq!(found.trading_days.censored, None);
    let empty = drawdown(&[]);
    assert_eq!(whole(&empty.depth), Some(Value::Whole(0)));
    assert_eq!(empty.depth.n, 0);
}

#[test]
fn an_unknown_day_leaves_the_drawdown_unknown() {
    let mut days = vec![
        net_day(date!(2026 - 09 - 01), 1_000),
        net_day(date!(2026 - 09 - 02), -2_000),
    ];
    days[1].day.net_pnl = None;
    let found = drawdown(&days);
    assert_eq!(found.depth.value, None);
    assert_eq!(found.trading_days.value, None);
    assert_eq!(found.calendar_days.value, None);
    assert_eq!(found.depth.episode, None);
}
