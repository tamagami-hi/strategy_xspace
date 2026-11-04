use super::*;
use crate::metrics::value::Value;
use time::macros::date;

const ONE: Date = date!(2026 - 08 - 03);
const TWO: Date = date!(2026 - 08 - 04);

fn point(date: Date, equity: i64) -> EquityPoint {
    EquityPoint {
        ts: 0,
        date,
        realised: equity,
        unrealised: 0,
        equity,
        open_positions: 0,
    }
}

fn path() -> Vec<EquityPoint> {
    vec![
        point(ONE, 100),
        point(ONE, 40),
        point(ONE, 80),
        point(TWO, 60),
        point(TWO, 200),
        point(TWO, 150),
    ]
}

#[test]
fn the_deepest_fall_from_a_peak_on_the_path_worked_by_hand() {
    let found = intraday_max_drawdown(&path(), &BTreeSet::from([ONE, TWO]));
    assert_eq!(found.value, Some(Value::Whole(60)));
    assert_eq!(found.n, 6);
}

#[test]
fn a_day_the_view_left_out_leaves_the_path_and_the_rest_keep_their_moves() {
    let found = intraday_max_drawdown(&path(), &BTreeSet::from([TWO]));
    assert_eq!(found.value, Some(Value::Whole(50)));
    assert_eq!(found.n, 3);
}

#[test]
fn a_first_loss_is_a_drawdown_from_zero() {
    let found = intraday_max_drawdown(&[point(ONE, -30)], &BTreeSet::from([ONE]));
    assert_eq!(found.value, Some(Value::Whole(30)));
}

#[test]
fn no_path_is_unknown_never_a_flat_zero() {
    let found = intraday_max_drawdown(&[], &BTreeSet::from([ONE]));
    assert_eq!(found, Metric::paise(None, 0));
    let found = intraday_max_drawdown(&path(), &BTreeSet::new());
    assert_eq!(found, Metric::paise(None, 0));
}
