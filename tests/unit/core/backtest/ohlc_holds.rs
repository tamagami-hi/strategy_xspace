#[path = "golden_candles.rs"]
mod golden_candles;
#[path = "ohlc_restarts.rs"]
mod restarts;
#[path = "ohlc_unpriced.rs"]
mod unpriced;
use crate::backtest::ohlc_support::{
    FRIDAY, LOT, MONDAY, OhlcBench, WEDNESDAY, candles, ohlc_fields, put_credit, run_week,
};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::candles::support::{candle_fixtures, copied, copy_into};
use crate::clock::unix_second;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason, Side};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::spec::series::BarTimeframe;
use crate::tables::RiskFreeRateRow;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use time::macros::{date, time};
use time::{Date, Time};

const TUESDAY: Date = date!(2026 - 07 - 28);
const IN_THE_MONEY: i64 = 2_510_000;

fn held_week() -> PathBuf {
    candle_fixtures().join("RUN_HOLD")
}

fn at(day: Date, clock: Time) -> i64 {
    (unix_second(day, clock) * 1_000) as i64
}

fn held(kind: Value, change: impl FnOnce(&mut Value)) -> Document {
    let mut document = put_credit();
    document["strategy_type"] = kind;
    document["timing"]["exit_time"] = Value::Null;
    document["timing"]["no_reentry_after"] = Value::Null;
    document["overall_risk"] = Value::Null;
    change(&mut document);
    read_only(&document)
}

fn seen(fills: &[Fill]) -> Vec<(i64, u16, Side, i64, FillReason)> {
    fills
        .iter()
        .map(|fill| {
            assert_eq!(fill.quantity, LOT);
            (fill.ts, fill.leg, fill.side, fill.fill_price, fill.reason)
        })
        .collect()
}

#[test]
fn a_btst_run_on_candles_exits_at_the_next_candle_days_close_frame() {
    let document = held(
        json!({ "type": "btst", "exit_next_day_at": "09:16:00" }),
        |document| document["filters"]["weekdays"] = json!(["mon"]),
    );
    let root = run_week();
    let run = candles(&root, PathOrder::Adverse);
    let fills = OhlcBench::new().fills(&document, ohlc_fields(MONDAY, TUESDAY), &run);
    let entered = at(MONDAY, time!(09:20:15));
    let exited = at(TUESDAY, time!(09:16:15));
    assert_eq!(
        seen(&fills),
        [
            (entered, 0, Side::Sell, 8_000 - 50, FillReason::Entry),
            (entered, 1, Side::Buy, 1_600 + 50, FillReason::Entry),
            (exited, 0, Side::Buy, 8_000 + 50, FillReason::TimeExit),
            (exited, 1, Side::Sell, 1_600 - 50, FillReason::TimeExit),
        ]
    );
}

fn to_expiry() -> Document {
    held(
        json!({ "type": "positional", "entry_dte": 1, "exit_dte": 0, "exit_at": "15:50:00" }),
        |document| {
            document["session"]["end"] = json!("16:00:00");
            let mut leg = document["legs"][0].clone();
            leg["action"] = json!("buy");
            leg["strike"] = json!({ "type": "exact_strike", "strike_paise": IN_THE_MONEY });
            document["legs"] = json!([leg]);
        },
    )
}

#[test]
fn a_positional_run_on_candles_settles_at_expiry_on_the_rounded_proxy() {
    let root = held_week();
    let run = candles(&root, PathOrder::Adverse);
    let (folder, result) = OhlcBench::new().run(&to_expiry(), ohlc_fields(MONDAY, TUESDAY), &run);
    result.unwrap();
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let entry_price = (IN_THE_MONEY - 2_500_000) + 6_800;
    let proxy = 2_500_000 + 51;
    let intrinsic = IN_THE_MONEY - proxy;
    assert_eq!(fills.len(), 2);
    assert_eq!(
        (fills[0].ts, fills[0].side, fills[0].fill_price),
        (at(MONDAY, time!(09:20:15)), Side::Buy, entry_price + 50)
    );
    let settled = &fills[1];
    assert_eq!(settled.reason, FillReason::Expiry);
    assert_eq!(settled.date, TUESDAY);
    assert_eq!(settled.fill_price, intrinsic);
    assert!(settled.settlement_approximate);
    assert_eq!(
        settled.charges.stt_on_exercise,
        Some(intrinsic as i128 * LOT as i128 * 1_500_000)
    );
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let settlement = events
        .iter()
        .find(|event| event.kind == "settlement")
        .unwrap();
    let detail: Value = serde_json::from_str(&settlement.detail).unwrap();
    assert_eq!(detail["sum_paise"], (30 * 2_500_000 + 1_515).to_string());
    assert_eq!(detail["captured_minutes"], 30);
    assert_eq!(detail["expected_minutes"], 30);
    assert_eq!(detail["gap_minutes"], 0);
    assert_eq!(detail.get("captured_seconds"), None);
    assert_eq!(detail["spot_paise"], proxy);
    assert_eq!(detail["cash_paise"], intrinsic);
    assert_eq!(detail["approximate"], true);
}

#[test]
fn a_five_minute_run_settles_on_the_30_minute_closes_of_the_1min_file_that_holds_the_day() {
    let root = held_week();
    let run = candles(&root, PathOrder::Adverse);
    let fields = crate::backtest::input::RunFields {
        bar_timeframe: Some(BarTimeframe::M5),
        ..ohlc_fields(MONDAY, TUESDAY)
    };
    let (folder, result) = OhlcBench::new().run(&to_expiry(), fields, &run);
    result.unwrap();
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let settlement = events
        .iter()
        .find(|event| event.kind == "settlement")
        .unwrap();
    let detail: Value = serde_json::from_str(&settlement.detail).unwrap();
    assert_eq!(detail["sum_paise"], (30 * 2_500_000 + 1_515).to_string());
    assert_eq!(detail["captured_minutes"], 30);
    assert_eq!(detail["expected_minutes"], 30);
    assert_eq!(detail["spot_paise"], 2_500_000 + 51);
    assert_eq!(detail.get("from_bar_closes"), None);
}

#[test]
fn an_intraday_run_on_candles_still_squares_off_the_same_day() {
    let document = read_only(&put_credit());
    let root = run_week();
    let run = candles(&root, PathOrder::Adverse);
    let fills = OhlcBench::new().fills(&document, ohlc_fields(MONDAY, TUESDAY), &run);
    let dates: Vec<(Date, FillReason)> =
        fills.iter().map(|fill| (fill.date, fill.reason)).collect();
    assert_eq!(
        dates,
        [
            (MONDAY, FillReason::Entry),
            (MONDAY, FillReason::Entry),
            (MONDAY, FillReason::TimeExit),
            (MONDAY, FillReason::TimeExit),
            (TUESDAY, FillReason::Entry),
            (TUESDAY, FillReason::Entry),
            (TUESDAY, FillReason::TimeExit),
            (TUESDAY, FillReason::TimeExit),
        ]
    );
}

fn entered(root: &Path, document: &Document, (from, to): (Date, Date)) -> Vec<(i64, FillReason)> {
    let run = candles(root, PathOrder::Adverse);
    let mut bench = OhlcBench::new();
    bench.rates = vec![RiskFreeRateRow {
        id: 7,
        effective_from: date!(2026 - 01 - 01),
        rate_ppb: 55_000_000,
    }];
    let fills = bench.fills(document, ohlc_fields(from, to), &run);
    let sold = fills.iter().filter(|fill| fill.leg == 0);
    sold.map(|fill| (fill.decision_ts, fill.reason)).collect()
}

#[test]
fn a_btst_run_on_candles_enters_again_on_the_day_after_each_it_missed() {
    let document = held(
        json!({ "type": "btst", "exit_next_day_at": "09:20:00" }),
        |document| document["timing"]["entry"] = json!({ "at": "09:16:00" }),
    );
    let thursday = WEDNESDAY.next_day().unwrap();
    assert_eq!(
        entered(&run_week(), &document, (MONDAY, FRIDAY)),
        [
            (at(MONDAY, time!(09:16)), FillReason::Entry),
            (at(TUESDAY, time!(09:20)), FillReason::TimeExit),
            (at(WEDNESDAY, time!(09:16)), FillReason::Entry),
            (at(thursday, time!(09:20)), FillReason::TimeExit),
            (at(FRIDAY, time!(09:16)), FillReason::Entry),
        ]
    );
}

#[test]
fn a_btst_run_on_candles_enters_after_the_days_its_filters_removed() {
    let document = held(
        json!({ "type": "btst", "exit_next_day_at": "09:16:00" }),
        |document| document["filters"]["weekdays"] = json!(["wed"]),
    );
    assert_eq!(
        entered(&run_week(), &document, (MONDAY, WEDNESDAY)),
        [(at(WEDNESDAY, time!(09:20)), FillReason::Entry)]
    );
}

#[test]
fn a_positional_run_on_candles_enters_the_cycle_after_one_it_missed() {
    let root = copied(&run_week());
    copy_into(&candle_fixtures().join("RUN_CAS"), root.path());
    let (august, expiry) = (date!(2026 - 08 - 10), date!(2026 - 08 - 11));
    let document = held(
        json!({ "type": "positional", "entry_dte": 1, "exit_dte": 0, "exit_at": "09:30:00" }),
        |document| document["filters"]["excluded_dates"] = json!([MONDAY.to_string()]),
    );
    assert_eq!(
        entered(root.path(), &document, (MONDAY, expiry)),
        [
            (at(august, time!(09:20)), FillReason::Entry),
            (at(expiry, time!(09:30)), FillReason::TimeExit),
        ]
    );
}
