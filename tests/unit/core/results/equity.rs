use super::*;
use crate::results::table::{read_table, write_table};
use time::macros::date;

const OPEN: i64 = 1_793_158_200_000;
const DAY_MS: i64 = 86_400_000;

fn point(date: Date, ts: i64) -> EquityPoint {
    EquityPoint {
        ts,
        date,
        realised: ts % 7_000,
        unrealised: -(ts % 3_000),
        equity: ts % 7_000 - ts % 3_000,
        open_positions: 2,
    }
}

fn curve(seconds: &[(Date, i64, bool)]) -> Vec<i64> {
    let mut curve = EquityCurve::default();
    for (date, ts, filled) in seconds {
        curve.push(point(*date, *ts), *filled);
    }
    curve.finish().0.iter().map(|kept| kept.ts).collect()
}

#[test]
fn the_curve_keeps_each_minute_s_last_second_every_fill_and_each_day_s_ends() {
    let (first, second) = (date!(2026 - 10 - 29), date!(2026 - 10 - 30));
    let at = |base: i64, k: i64| base + k * 1_000;
    let mut seconds = Vec::new();
    for k in (0..=150).filter(|k| !(100..=110).contains(k)) {
        seconds.push((first, at(OPEN, k), [20, 119, 125].contains(&k)));
    }
    for k in 0..=3 {
        seconds.push((second, at(OPEN + DAY_MS, k), k == 0));
    }
    let kept = curve(&seconds);
    assert_eq!(
        kept,
        [
            at(OPEN, 0),
            at(OPEN, 20),
            at(OPEN, 59),
            at(OPEN, 119),
            at(OPEN, 125),
            at(OPEN, 150),
            at(OPEN + DAY_MS, 0),
            at(OPEN + DAY_MS, 3),
        ]
    );
}

#[test]
fn a_minute_with_missing_seconds_keeps_its_last_captured_one() {
    let day = date!(2026 - 10 - 29);
    let seconds = [
        (day, OPEN + 5_000, false),
        (day, OPEN + 30_000, false),
        (day, OPEN + 45_000, false),
        (day, OPEN + 61_000, false),
    ];
    assert_eq!(
        curve(&seconds),
        [OPEN + 5_000, OPEN + 45_000, OPEN + 61_000]
    );
}

#[test]
fn a_one_second_day_is_kept_once() {
    let day = date!(2026 - 10 - 29);
    assert_eq!(curve(&[(day, OPEN, true)]), [OPEN]);
    assert_eq!(curve(&[]), Vec::<i64>::new());
}

#[test]
fn every_column_of_the_curve_round_trips() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(EQUITY_FILE);
    let rows = vec![
        point(date!(2026 - 10 - 29), OPEN),
        point(date!(2026 - 10 - 29), OPEN + 59_000),
    ];
    write_table(&path, &rows).unwrap();
    assert_eq!(read_table::<EquityPoint>(&path).unwrap(), rows);
}
