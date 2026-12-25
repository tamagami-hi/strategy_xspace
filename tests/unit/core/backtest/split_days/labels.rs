use super::scaled::{DAYS, FUTURE, NOVEMBER, RANGE, stock_at, straddle};
use super::support::*;
use crate::backtest::input::LeftOut;
use crate::backtest::splits::{BEFORE_SPLIT, split_labels};
use crate::splits::{SplitCause, StockSplit};
use time::Date;
use time::macros::date;

const FIRST: Date = date!(2026 - 11 - 18);

fn rows() -> [StockSplit; 2] {
    let early = StockSplit {
        first_day: FIRST,
        ..bonus(true)
    };
    [early, bonus(true)]
}

fn cause(first_day: Date, dated_too_early: bool) -> Option<SplitCause> {
    Some(SplitCause {
        first_day,
        dated_too_early,
    })
}

fn out(date: Date, split: Option<SplitCause>) -> LeftOut {
    LeftOut {
        date,
        status: BEFORE_SPLIT.into(),
        detail: String::new(),
        split,
        counted_on: None,
        refused_candle: None,
    }
}

#[test]
fn a_day_left_out_for_an_early_row_is_not_blamed_on_the_split_after_it() {
    let told = |left_out: &[LeftOut]| split_labels(&rows(), left_out, DAYS[0]);
    let mixed = [
        out(DAYS[0], cause(FIRST, true)),
        out(DAYS[1], cause(TECHM[4], false)),
        out(date!(2026 - 11 - 23), cause(FIRST, false)),
    ];
    let labels = [
        "1 day left out: TECHM's 1:1 bonus of 2026-11-18 is dated too early",
        "1 day left out: TECHM on the first sessions of its 1:1 bonus of 2026-11-18",
        "1 day left out: TECHM before its 1:1 bonus of 2026-11-30",
    ];
    assert_eq!(told(&mixed), labels);
    let before_both = [out(date!(2026 - 11 - 17), cause(FIRST, false))];
    let label = "1 day left out: TECHM before its 1:1 bonus of 2026-11-18";
    assert_eq!(told(&before_both), [label]);
}

#[test]
fn a_run_stored_before_the_row_was_kept_reads_as_it_did() {
    let stored: LeftOut = serde_json::from_str(
        r#"{"date":"2026-11-20","status":"before_split","detail":"TECHM: before its 1:1 bonus"}"#,
    )
    .unwrap();
    assert_eq!(stored.split, None);
    let label = "1 day left out: TECHM before its 1:1 bonus of 2026-11-30";
    assert_eq!(split_labels(&rows(), &[stored], DAYS[0]), [label]);
}

#[test]
fn a_run_keeps_the_row_each_day_was_left_out_for() {
    let kept = |ratio: f64| {
        let ran = stock_at(ratio, &[(NOVEMBER, FUTURE, 0)]).ran(&straddle(), RANGE, &rows());
        let causes: Vec<Option<SplitCause>> =
            ran.record.left_out.iter().map(|out| out.split).collect();
        (causes, ran.labels)
    };
    let (causes, labels) = kept(4.0);
    assert_eq!(causes, [cause(FIRST, true); 2]);
    let said = "2 days left out: TECHM's 1:1 bonus of 2026-11-18 is dated too early".to_string();
    assert!(labels.contains(&said), "{labels:?}");
    assert_eq!(kept(1.5).0, [cause(TECHM[4], false); 2]);
}
