use super::leg_risk::{DAY_1, Row, bare, ms, run};
use crate::backtest::support::{Bench, fields};
use crate::clock::unix_second;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason, Side};
use crate::results::table::read_table;
use crate::spec::document::Document;
use serde_json::{Value, json};
use time::macros::{date, time};
use time::{Date, Time};

const DAY_2: Date = date!(2026 - 10 - 28);

fn breakout(between: [&str; 2], edit: impl FnOnce(&mut Value)) -> Document {
    bare(|doc| {
        doc["timing"]["entry"] = json!({ "between": between });
        let mut entry = json!({
            "type": "range_breakout", "kind": "intraday", "source": "spot",
            "range_start": "09:15:00", "range_end": "09:30:00",
            "breakout": "either", "buffer": { "type": "points", "value_paise": 500 },
            "on_high": { "open": ["ce_short"] }, "on_low": { "open": ["pe_short"] },
            "stop_loss_at_range": null, "check_on": { "type": "ltp" }
        });
        edit(&mut entry);
        doc["entry"] = entry;
    })
}

fn row(filled: Time, decided: Time, leg: u16, side: Side, price: i64, reason: FillReason) -> Row {
    (ms(filled), ms(decided), leg, side, price, reason)
}

fn call_out_at_the_time_exit() -> Row {
    row(
        time!(15:15:01),
        time!(15:15),
        0,
        Side::Buy,
        7_520,
        FillReason::TimeExit,
    )
}

const WINDOW: [&str; 2] = ["09:30:00", "14:20:00"];

#[test]
fn a_high_breakout_opens_only_the_legs_it_names_at_the_strike_of_that_second() {
    assert_eq!(
        run(&breakout(WINDOW, |_| {})),
        [
            row(
                time!(11:42:17),
                time!(11:42:16),
                0,
                Side::Sell,
                11_160,
                FillReason::Entry
            ),
            call_out_at_the_time_exit(),
        ]
    );
}

#[test]
fn a_low_breakout_with_a_percentage_buffer_opens_the_low_legs_and_the_high_side_does_not_count() {
    let document = breakout(WINDOW, |entry| {
        entry["breakout"] = json!("low");
        entry["buffer"] = json!({ "type": "pct", "value": 0.1 });
    });
    assert_eq!(
        run(&document),
        [
            row(
                time!(14:00),
                time!(13:59:59),
                1,
                Side::Sell,
                9_095,
                FillReason::Entry
            ),
            row(
                time!(15:15:01),
                time!(15:15),
                1,
                Side::Buy,
                6_500,
                FillReason::TimeExit
            ),
        ]
    );
}

#[test]
fn a_price_exactly_at_the_buffered_high_has_not_broken_it() {
    let document = breakout(WINDOW, |entry| {
        entry["buffer"] = json!({ "type": "points", "value_paise": 8_265 });
    });
    assert_eq!(
        run(&document)[0],
        row(
            time!(11:42:18),
            time!(11:42:17),
            0,
            Side::Sell,
            11_190,
            FillReason::Entry
        )
    );
}

#[test]
fn a_breakout_after_the_entry_s_range_counts_for_nothing() {
    assert_eq!(run(&breakout(["09:30:00", "11:00:00"], |_| {})), []);
}

fn on_the_low_at_range_end(stop: Value) -> Document {
    breakout(["09:24:14", "14:20:00"], |entry| {
        entry["range_end"] = json!("09:24:14");
        entry["buffer"] = json!({ "type": "points", "value_paise": 0 });
        entry["stop_loss_at_range"] = stop;
    })
}

#[test]
fn the_range_ends_before_range_end_so_that_second_can_break_it() {
    assert_eq!(
        run(&on_the_low_at_range_end(Value::Null))[0],
        row(
            time!(09:45),
            time!(09:24:14),
            1,
            Side::Sell,
            8_790,
            FillReason::Entry
        )
    );
}

#[test]
fn a_low_leg_s_range_stop_is_the_source_crossing_the_high_not_its_own_premium() {
    assert_eq!(
        run(&on_the_low_at_range_end(json!("opposite_end")))[1],
        row(
            time!(11:42:17),
            time!(11:42:16),
            1,
            Side::Buy,
            6_100,
            FillReason::StopLoss
        )
    );
}

#[test]
fn a_high_leg_s_range_stop_is_the_source_crossing_the_low() {
    let document = breakout(WINDOW, |entry| {
        entry["stop_loss_at_range"] = json!("opposite_end");
    });
    assert_eq!(
        run(&document)[1],
        row(
            time!(14:00),
            time!(13:59:59),
            0,
            Side::Buy,
            9_010,
            FillReason::StopLoss
        )
    );
}

#[test]
fn a_leg_source_follows_the_contract_resolved_at_range_start() {
    let document = breakout(WINDOW, |entry| {
        entry["source"] = json!({ "leg": "ce_short" });
        entry["buffer"] = json!({ "type": "points", "value_paise": 0 });
        entry["on_high"] = json!({ "open": ["pe_short"] });
    });
    assert_eq!(
        run(&document),
        [
            row(
                time!(11:42:17),
                time!(11:42:16),
                1,
                Side::Sell,
                9_080,
                FillReason::Entry
            ),
            row(
                time!(15:15:01),
                time!(15:15),
                1,
                Side::Buy,
                11_000,
                FillReason::TimeExit
            ),
        ]
    );
}

#[test]
fn on_a_candle_close_the_breakout_waits_for_the_source_s_bar_to_be_visible() {
    let document = breakout(WINDOW, |entry| {
        entry["check_on"] = json!({ "type": "candle_close", "timeframe": "1m" });
    });
    assert_eq!(
        run(&document)[0],
        row(
            time!(13:05:43),
            time!(12:30),
            0,
            Side::Sell,
            8_630,
            FillReason::Entry
        )
    );
}

fn at(day: Date, clock: Time) -> i64 {
    unix_second(day, clock) as i64 * 1000
}

fn fills_in(document: &Document, from: Date, to: Date) -> (tempfile::TempDir, Vec<Row>) {
    let bench = Bench::examples();
    let (folder, _) = bench.run(document, fields(from, to));
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let rows = fills
        .iter()
        .map(|f| (f.ts, f.decision_ts, f.leg, f.side, f.fill_price, f.reason))
        .collect();
    (folder, rows)
}

fn drawn_earlier(kind: &str, days: Option<i64>) -> Document {
    breakout(["09:20:00", "12:00:00"], |entry| {
        entry["kind"] = json!(kind);
        entry["buffer"] = json!({ "type": "points", "value_paise": 2_250 });
        if let Some(days) = days {
            entry["range_days"] = json!(days);
        }
    })
}

fn first_day_breakout() -> [Row; 2] {
    [
        (
            at(DAY_1, time!(11:42:17)),
            at(DAY_1, time!(11:42:16)),
            0,
            Side::Sell,
            11_160,
            FillReason::Entry,
        ),
        (
            at(DAY_1, time!(15:15:01)),
            at(DAY_1, time!(15:15)),
            0,
            Side::Buy,
            7_520,
            FillReason::TimeExit,
        ),
    ]
}

#[test]
fn a_btst_range_is_the_previous_day_s_and_the_run_s_first_day_warms_it_from_the_archive() {
    let (folder, rows) = fills_in(&drawn_earlier("btst", None), DAY_1, DAY_2);
    let [entry, exit] = first_day_breakout();
    assert_eq!(
        rows,
        [
            entry,
            exit,
            (
                at(DAY_2, time!(09:20:03)),
                at(DAY_2, time!(09:20:02)),
                0,
                Side::Sell,
                39_940,
                FillReason::Entry
            ),
            (
                at(DAY_2, time!(15:15:01)),
                at(DAY_2, time!(15:15)),
                0,
                Side::Buy,
                38_040,
                FillReason::TimeExit
            ),
        ]
    );
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let unknown: Vec<Date> = events
        .iter()
        .filter(|event| event.kind == "range_unknown")
        .map(|event| event.date)
        .collect();
    assert_eq!(unknown, [] as [Date; 0]);
}

#[test]
fn a_positional_range_spans_its_range_days_before_the_day_it_trades() {
    let from = date!(2026 - 10 - 23);
    let (_folder, rows) = fills_in(&drawn_earlier("positional", Some(2)), from, DAY_2);
    let [entry, exit] = first_day_breakout();
    assert_eq!(
        rows,
        [
            entry,
            exit,
            (
                at(DAY_2, time!(10:10)),
                at(DAY_2, time!(10:09:59)),
                0,
                Side::Sell,
                39_900,
                FillReason::Entry
            ),
            (
                at(DAY_2, time!(15:15:01)),
                at(DAY_2, time!(15:15)),
                0,
                Side::Buy,
                28_040,
                FillReason::TimeExit
            ),
        ]
    );
}

fn mixed_rows(document: &Document) -> Vec<Row> {
    let bench = Bench::mixed();
    let (folder, _) = bench.run(document, fields(DAY_1, DAY_1));
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    fills
        .iter()
        .map(|f| (f.ts, f.decision_ts, f.leg, f.side, f.fill_price, f.reason))
        .collect()
}

fn around_the_mixed_frames(edit: impl FnOnce(&mut Value)) -> Document {
    let mut document = breakout(["09:20:02", "15:15:30"], |entry| {
        entry["range_start"] = json!("09:20:00");
        entry["range_end"] = json!("09:20:02");
        entry["buffer"] = json!({ "type": "points", "value_paise": 50 });
        edit(entry);
    });
    let late = bare(|doc| doc["timing"]["exit_time"] = json!("15:20:00"));
    document.timing.exit_time = late.timing.exit_time;
    document
}

#[test]
fn a_future_source_draws_its_range_from_the_matrix_beside_the_chain_the_legs_trade() {
    let document = around_the_mixed_frames(|entry| {
        entry["source"] = json!({ "future": "current" });
    });
    assert_eq!(
        mixed_rows(&document).first(),
        Some(&row(
            time!(15:15:01),
            time!(15:15),
            0,
            Side::Sell,
            9_000,
            FillReason::Entry
        ))
    );
}

#[test]
fn a_spot_source_opens_the_chain_for_a_strategy_that_trades_only_futures() {
    let mut document = around_the_mixed_frames(|entry| {
        entry["breakout"] = json!("low");
    });
    let futures = bare(|doc| {
        for (leg, slot) in [(0, "mid"), (1, "current")] {
            doc["legs"][leg]["instrument"] = json!({ "type": "future", "slot": slot });
            doc["legs"][leg]["strike"] = Value::Null;
        }
    });
    document.legs = futures.legs;
    assert_eq!(
        mixed_rows(&document).first(),
        Some(&row(
            time!(15:15:01),
            time!(15:15),
            1,
            Side::Sell,
            2_510_300,
            FillReason::Entry
        ))
    );
}
