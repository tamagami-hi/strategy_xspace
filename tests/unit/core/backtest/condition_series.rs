use super::conditions::{condition, decided};
use super::leg_risk::{Row, fills_of};
use crate::backtest::input::Extras;
use crate::backtest::record::{RUN_FILE, RunRecord};
use crate::backtest::support::{Bench, fields};
use crate::clock::unix_second;
use crate::market_table::rows::MarketRow;
use crate::results::fills::FillReason;
use crate::results::json::read_json;
use crate::spec::document::Document;
use crate::tables::RiskFreeRateRow;
use std::collections::BTreeSet;
use time::macros::{date, time};
use time::{Date, Time};

const FIRST: Date = date!(2026 - 10 - 19);
const SECOND: Date = date!(2026 - 10 - 20);
const THIRD: Date = date!(2026 - 10 - 21);
const WINDOW: [&str; 2] = ["09:20:00", "14:20:00"];

fn simple(expr: &str) -> Document {
    let rising = format!("({expr}) and time >= 09:20:00");
    condition(WINDOW, &rising, 1, &[], |_| {})
}

fn over(document: &Document, from: Date, to: Date) -> Vec<Row> {
    let bench = Bench::examples();
    let (folder, summary) = bench.run(document, fields(from, to));
    summary.unwrap();
    fills_of(folder.path())
}

fn entry_of(rows: &[Row]) -> Vec<i64> {
    decided(rows, FillReason::Entry)
        .into_iter()
        .map(|row| row.0)
        .collect()
}

fn ms(date: Date, at: Time) -> i64 {
    unix_second(date, at) as i64 * 1000
}

#[test]
fn bars_count_only_once_closed_and_an_indicator_waits_for_its_samples() {
    let at = ms(FIRST, time!(09:20));
    let one = over(&simple("sma(bar(spot, \"1m\").close, 1) > 0"), FIRST, FIRST);
    assert_eq!(entry_of(&one), [at, at]);
    let two = over(&simple("sma(bar(spot, \"1m\").close, 2) > 0"), FIRST, FIRST);
    assert!(two.is_empty(), "{two:?}");
}

#[test]
fn a_run_s_first_day_is_warmed_by_the_archive_before_it() {
    let rows = over(&simple("sma(bar(spot, \"1m\").close, 2) > 0"), THIRD, THIRD);
    let at = ms(THIRD, time!(09:20));
    assert_eq!(entry_of(&rows), [at, at]);
}

#[test]
fn a_straddle_s_bars_are_warmed_by_the_archive_as_the_spot_s_are() {
    let rows = over(
        &simple("sma(bar(straddle(\"atm\"), \"1m\").close, 2) > 0"),
        THIRD,
        THIRD,
    );
    let at = ms(THIRD, time!(09:20));
    assert_eq!(entry_of(&rows), [at, at]);
}

#[test]
fn each_day_s_last_bar_is_fed_at_its_close_and_carries_to_the_next_day() {
    let window = ["09:15:00", "14:20:00"];
    let level = "sma(bar(spot, \"1d\").close, 2) > 0 and spot > 0";
    let daily = condition(window, level, 1, &[], |_| {});
    assert!(over(&daily, FIRST, FIRST).is_empty());
    let at = ms(THIRD, time!(09:15));
    assert_eq!(entry_of(&over(&daily, FIRST, THIRD)), [at, at]);
}

#[test]
fn a_pivot_reads_the_previous_day_warmed_or_carried() {
    let pivot = simple("pivot(spot, \"classic\").p > 0");
    assert!(over(&pivot, FIRST, FIRST).is_empty());
    let at = ms(THIRD, time!(09:20));
    assert_eq!(entry_of(&over(&pivot, THIRD, THIRD)), [at, at]);
    assert!(entry_of(&over(&pivot, FIRST, THIRD)).contains(&at));
}

#[test]
fn an_option_reference_follows_the_frame_s_atm_each_second() {
    let rows = over(&simple("option(\"atm\", \"CE\").ltp > 0"), FIRST, FIRST);
    let at = ms(FIRST, time!(09:20));
    assert_eq!(entry_of(&rows), [at, at]);
}

fn row(on: Date, iv: Option<f64>) -> MarketRow {
    MarketRow {
        date: on,
        spot_open: None,
        spot_close: None,
        vix_open: None,
        vix_close: None,
        realised_var_1s: None,
        atm_iv_open: None,
        atm_iv_close: iv,
    }
}

#[test]
fn iv_rank_needs_its_days_in_the_market_rows_and_reads_only_earlier_ones() {
    let document = simple("iv_rank(2) >= 0 or iv_rank(2) < 0");
    let bench = Bench::examples();
    let run = |rows: &[MarketRow]| {
        let rates = [RiskFreeRateRow {
            id: 1,
            effective_from: FIRST,
            rate_ppb: 65_000_000,
        }];
        let extras = Extras {
            market_rows: rows,
            risk_free_rates: &rates,
            ..Extras::default()
        };
        let (folder, summary) = bench.run_with(&document, fields(THIRD, THIRD), &extras);
        summary.unwrap();
        fills_of(folder.path())
    };
    assert!(run(&[]).is_empty());
    let too_late = [row(SECOND, Some(0.1)), row(THIRD, Some(0.2))];
    assert!(run(&too_late).is_empty());
    let enough = [
        row(FIRST, Some(0.1)),
        row(SECOND, Some(0.2)),
        row(THIRD, Some(0.3)),
    ];
    let at = ms(THIRD, time!(09:20));
    assert_eq!(entry_of(&run(&enough)), [at, at]);
}

fn rate_from(effective_from: Date) -> [RiskFreeRateRow; 1] {
    [RiskFreeRateRow {
        id: 7,
        effective_from,
        rate_ppb: 65_000_000,
    }]
}

fn rates_listed(expr: &str, rates: &[RiskFreeRateRow]) -> (BTreeSet<i64>, BTreeSet<i64>) {
    let bench = Bench::examples();
    let extras = Extras {
        risk_free_rates: rates,
        ..Extras::default()
    };
    let (folder, summary) = bench.run_with(&simple(expr), fields(FIRST, FIRST), &extras);
    let record: RunRecord = read_json(&folder.path().join(RUN_FILE)).unwrap();
    (
        summary.unwrap().rows.risk_free_rates,
        record.rows.risk_free_rates,
    )
}

#[test]
fn a_greek_an_expression_read_lists_its_rate_row_in_run_json() {
    let listed = BTreeSet::from([7]);
    for expr in [
        "option(\"atm\", \"CE\").iv > 0",
        "option(\"atm\", \"CE\").delta > 0",
    ] {
        let found = rates_listed(expr, &rate_from(FIRST));
        assert_eq!(found, (listed.clone(), listed.clone()), "{expr}");
    }
}

#[test]
fn a_rate_no_expression_read_stays_out_of_run_json() {
    let none = BTreeSet::new();
    let unread = rates_listed("spot > 0", &rate_from(FIRST));
    assert_eq!(unread, (none.clone(), none.clone()));
    let not_in_force = rates_listed("option(\"atm\", \"CE\").iv > 0", &rate_from(SECOND));
    assert_eq!(not_in_force, (none.clone(), none));
}
