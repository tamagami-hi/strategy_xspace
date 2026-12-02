use super::tests::walk_with;
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{ltp_day, ltp_frame};
use crate::backtest::support::edited;
use crate::expr::Value;
use crate::spec::expressions::Expressions;
use serde_json::json;
use std::cell::RefCell;
use std::sync::Arc;
use time::macros::time;

const OPEN: u64 = 1_793_159_100;
const LOW: i64 = 2_495_000;
const MID: i64 = 2_500_000;
const HIGH: i64 = 2_505_000;
const ENDS: [u64; 4] = [60, 120, 180, 240];

type Rows = [(i64, i64, i64); 3];

fn rows(low: (i64, i64), mid: (i64, i64), high: (i64, i64)) -> Rows {
    [
        (LOW, low.0, low.1),
        (MID, mid.0, mid.1),
        (HIGH, high.0, high.1),
    ]
}

fn flipping_day() -> (tempfile::TempDir, Arc<DayColumns>) {
    let frame = |after: u64, spot: i64, rows: Rows| ltp_frame((OPEN + after) * 1_000, spot, &rows);
    ltp_day(&[
        frame(
            0,
            2_500_400,
            rows((9_000, 6_000), (7_000, 7_600), (5_000, 9_900)),
        ),
        frame(
            20,
            2_500_400,
            rows((9_100, 6_000), (7_100, 7_600), (5_100, 9_900)),
        ),
        frame(
            59,
            2_503_000,
            rows((9_500, 5_800), (7_400, 7_300), (5_300, 9_600)),
        ),
        frame(
            60,
            2_503_000,
            rows((9_600, 5_700), (7_500, 7_200), (5_500, 9_500)),
        ),
        frame(
            90,
            2_501_000,
            rows((9_400, 5_900), (7_300, 7_400), (5_200, 9_700)),
        ),
        frame(
            120,
            2_501_000,
            rows((9_300, 6_000), (7_200, 7_600), (5_100, 9_800)),
        ),
        frame(
            150,
            2_499_000,
            rows((9_200, 6_100), (7_000, 7_700), (5_000, 9_900)),
        ),
        frame(
            200,
            2_499_000,
            rows((9_000, 6_200), (6_900, 7_750), (4_900, 9_950)),
        ),
    ])
}

fn read_in_a_run(day: &Arc<DayColumns>, text: &str, seconds: &[u64]) -> Vec<Value> {
    let document = edited(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:15:00", "15:00:00"] });
        doc["entry"] = json!({ "type": "condition", "expr": text, "max_entries": 1 });
    });
    let held = Expressions::of(&document).unwrap().unwrap();
    let state = RefCell::new(held);
    let tracked = |view: &mut crate::view::View<'_>| {
        let mut held = state.borrow_mut();
        held.open_day(view, &document, time!(15:30));
        held.entries[0].tracks.clone()
    };
    let read = |market: &dyn crate::expr::Market, second: u64| {
        state.borrow_mut().entries[0].evaluator.step(market, second)
    };
    walk_with(day, &[], seconds, tracked, read)
}

fn every_second() -> Vec<u64> {
    (OPEN..=OPEN + 240).collect()
}

fn at_ends(read: &[Value]) -> Vec<Value> {
    ENDS.iter().map(|end| read[*end as usize].clone()).collect()
}

fn prices(paise: [Option<i64>; 4]) -> Vec<Value> {
    paise
        .iter()
        .map(|price| price.map_or(Value::Unknown, Value::Price))
        .collect()
}

#[test]
fn a_straddle_bar_closes_at_what_its_straddle_reads_at_the_bar_s_end_second() {
    let (_root, day) = flipping_day();
    let seconds = every_second();
    let worked = [
        ("atm", [15_000, 14_800, 14_700, 14_650].map(Some)),
        ("atm-1", [14_700, 15_300, 15_300, 15_200].map(Some)),
        ("strike:25000", [14_700, 14_800, 14_700, 14_650].map(Some)),
        ("min", [14_700, 14_800, 14_700, 14_650].map(Some)),
        ("atm+1", [None, Some(14_900), Some(14_900), Some(14_850)]),
    ];
    for (reference, wanted) in worked {
        let straddle = format!(r#"straddle("{reference}")"#);
        let close = format!(r#"bar(straddle("{reference}"), "1m").close"#);
        let read = at_ends(&read_in_a_run(&day, &straddle, &seconds));
        assert_eq!(read, prices(wanted), "{reference}");
        let bars = at_ends(&read_in_a_run(&day, &close, &seconds));
        for (bar, now) in bars.iter().zip(&read) {
            if *now != Value::Unknown {
                assert_eq!(bar, now, "{reference}");
            }
        }
    }
    let gapped = at_ends(&read_in_a_run(
        &day,
        r#"bar(straddle("atm+1"), "1m").close"#,
        &seconds,
    ));
    assert_eq!(
        gapped,
        prices([Some(15_000), Some(14_900), Some(14_900), Some(14_850)])
    );
}

#[test]
fn a_straddle_bar_is_seen_only_once_its_minute_has_ended() {
    let (_root, day) = flipping_day();
    let close = r#"bar(straddle("atm"), "1m").close"#;
    let read = read_in_a_run(&day, close, &every_second());
    assert!(
        read[..60].iter().all(|value| *value == Value::Unknown),
        "{read:?}"
    );
    assert_eq!(read[60], Value::Price(15_000));
    assert_eq!(read[119], Value::Price(15_000));
    assert_eq!(read[120], Value::Price(14_800));
}

#[test]
fn the_lowest_of_straddle_bars_needs_no_earlier_day_only_a_bar_before_this_one() {
    let (_root, day) = flipping_day();
    let low = r#"lowest(bar(straddle("atm"), "1m").close, 30m)"#;
    let read = read_in_a_run(&day, low, &every_second());
    assert_eq!(read[60], Value::Unknown);
    assert_eq!(read[119], Value::Unknown);
    assert_eq!(read[120], Value::Price(15_000));
    assert_eq!(read[180], Value::Price(14_800));
    assert_eq!(read[240], Value::Price(14_700));
}

#[test]
fn a_straddle_bar_s_volume_is_unknown_where_its_leg_s_is_known() {
    let (_root, day) = flipping_day();
    let seconds = every_second();
    let straddle = read_in_a_run(&day, r#"bar(straddle("atm"), "1m").volume"#, &seconds);
    assert_eq!(at_ends(&straddle), prices([None; 4]));
    let call = r#"bar(option("strike:25000", "CE"), "1m").volume"#;
    let call = read_in_a_run(&day, call, &seconds);
    assert_eq!(call[60], Value::Number(0.0));
}
