use super::*;
use crate::metrics::support::traded;
use crate::metrics::value::Value;
use time::macros::date;

const ONE: Date = date!(2026 - 08 - 03);
const TWO: Date = date!(2026 - 08 - 04);
const OPEN: i64 = 1_000_000;

fn stretch(date: Date, from_ts: i64, shape: [i64; 4], seconds: i64) -> Stretch {
    let [low, high, fall, last] = shape;
    Stretch {
        date,
        from_ts,
        seconds,
        low,
        high,
        fall,
        last,
    }
}

fn day(date: Date, net: i64) -> ViewDay {
    traded(date, net, 0, 0, 0)
}

fn cost(date: Date, ts: i64, paise: i128) -> FillCost {
    FillCost {
        date,
        ts,
        nano: paise * NANO,
    }
}

fn whole(metric: &Metric) -> i64 {
    match metric.value {
        Some(Value::Whole(value)) => value,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_fall_inside_a_stretch_is_measured_though_no_stored_point_shows_it() {
    let path = [stretch(ONE, OPEN, [40, 100, 60, 90], 30)];
    let found = intraday_max_drawdown(&path, &[day(ONE, 90)], &[]);
    assert_eq!(found, Metric::paise(Some(60), 30));
}

#[test]
fn the_deepest_fall_runs_across_stretches_from_an_earlier_high_to_a_later_low() {
    let path = [
        stretch(ONE, OPEN, [0, 100, 0, 100], 5),
        stretch(ONE, OPEN + 5, [30, 90, 20, 50], 5),
    ];
    let found = intraday_max_drawdown(&path, &[day(ONE, 50)], &[]);
    assert_eq!(whole(&found), 70);
}

#[test]
fn a_kept_day_that_traded_with_no_path_of_its_own_leaves_the_drawdown_unknown() {
    let path = [stretch(ONE, OPEN, [40, 100, 60, 90], 30)];
    let days = [day(ONE, 90), day(TWO, -20)];
    assert!(days[1].day.trades > 0);
    let found = intraday_max_drawdown(&path, &days, &[]);
    assert_eq!((found.value, found.n), (None, 30));
    let mut removed = days.clone();
    removed[1].kept = false;
    let found = intraday_max_drawdown(&path, &removed, &[]);
    assert_eq!(whole(&found), 60);
    let mut idle = days.clone();
    idle[1].day.trades = 0;
    let found = intraday_max_drawdown(&path, &idle, &[]);
    assert_eq!(whole(&found), 60);
}

#[test]
fn a_cost_lowers_the_path_from_the_fill_s_own_second_on() {
    let path = [
        stretch(ONE, OPEN, [0, 100, 0, 100], 5),
        stretch(ONE, OPEN + 5, [90, 100, 10, 100], 5),
    ];
    let costs = [cost(ONE, OPEN + 5, 30)];
    let found = intraday_max_drawdown(&path, &[day(ONE, 70)], &costs);
    assert_eq!(whole(&found), 40);
}

#[test]
fn a_cost_after_a_stretch_starts_does_not_reach_back_into_it() {
    let path = [
        stretch(ONE, OPEN, [50, 100, 50, 100], 5),
        stretch(ONE, OPEN + 5, [100, 100, 0, 100], 5),
    ];
    let costs = [cost(ONE, OPEN + 5, 30)];
    let found = intraday_max_drawdown(&path, &[day(ONE, 70)], &costs);
    assert_eq!(whole(&found), 50);
}

#[test]
fn each_day_s_close_is_on_the_walk_so_it_never_reads_below_the_daily_close_figure() {
    let path = [
        stretch(ONE, OPEN, [0, 100, 0, 100], 5),
        stretch(TWO, OPEN + 100, [100, 100, 0, 100], 5),
    ];
    let days = [day(ONE, 100), day(TWO, -500)];
    let found = intraday_max_drawdown(&path, &days, &[]);
    assert_eq!(whole(&found), 500);
}

#[test]
fn a_day_the_view_left_out_leaves_the_walk_and_the_next_keeps_only_its_own_moves() {
    let path = [
        stretch(ONE, OPEN, [-400, 0, 400, -400], 5),
        stretch(TWO, OPEN + 100, [-500, -350, 100, -450], 5),
    ];
    let mut days = [day(ONE, -400), day(TWO, -50)];
    days[0].kept = false;
    let found = intraday_max_drawdown(&path, &days, &[]);
    assert_eq!(found, Metric::paise(Some(100), 5));
}

#[test]
fn a_first_loss_is_a_drawdown_from_zero() {
    let path = [stretch(ONE, OPEN, [-30, -30, 0, -30], 1)];
    let found = intraday_max_drawdown(&path, &[day(ONE, -30)], &[]);
    assert_eq!(whole(&found), 30);
}

#[test]
fn a_kept_day_of_unknown_net_leaves_the_figure_unknown() {
    let path = [stretch(ONE, OPEN, [0, 100, 0, 100], 5)];
    let mut unknown = day(ONE, 100);
    unknown.day.net_pnl = None;
    let found = intraday_max_drawdown(&path, &[unknown], &[]);
    assert_eq!(found, Metric::paise(None, 5));
}

#[test]
fn no_path_is_unknown_never_a_flat_zero() {
    let found = intraday_max_drawdown(&[], &[day(ONE, 0)], &[]);
    assert_eq!(found, Metric::paise(None, 0));
    let path = [stretch(ONE, OPEN, [0, 100, 0, 100], 5)];
    let mut left_out = day(ONE, 100);
    left_out.kept = false;
    let found = intraday_max_drawdown(&path, &[left_out], &[]);
    assert_eq!(found, Metric::paise(None, 0));
}
