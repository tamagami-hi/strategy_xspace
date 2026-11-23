use crate::backtest::support::{Bench, edited, fields};
use crate::clock::unix_second;
use crate::results::fills::{FILLS_FILE, Fill, FillReason, Side};
use crate::results::table::read_table;
use crate::spec::document::Document;
use serde_json::{Value, json};
use std::path::Path;
use time::macros::{date, time};
use time::{Date, Time};

const DAY_1: Date = date!(2026 - 10 - 26);
const DAY_2: Date = date!(2026 - 10 - 28);

type Row = (i64, i64, u16, Side, i64, FillReason);

fn ms(day: Date, at: Time) -> i64 {
    unix_second(day, at) as i64 * 1000
}

fn fills_of(folder: &Path) -> Vec<Row> {
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).unwrap();
    fills
        .iter()
        .map(|f| (f.ts, f.decision_ts, f.leg, f.side, f.fill_price, f.reason))
        .collect()
}

fn run(document: &Document, day: Date) -> Vec<Row> {
    let bench = Bench::examples();
    let (folder, _) = bench.run(document, fields(day, day));
    fills_of(folder.path())
}

fn close_of(timeframe: &str) -> Value {
    json!({ "type": "candle_close", "timeframe": timeframe })
}

fn minute_close() -> Value {
    close_of("1m")
}

fn call_stopped_on(check_on: Value) -> Document {
    edited(|doc| {
        doc["legs"][0]["risk"]["check_on"] = check_on;
        doc["legs"][0]["reentry"] = Value::Null;
        doc["legs"][1]["risk"]["stop_loss"] = Value::Null;
        doc["legs"][1]["reentry"] = Value::Null;
        doc["overall_risk"] = Value::Null;
    })
}

#[test]
fn a_stop_on_a_candle_close_is_decided_when_the_bar_is_visible_never_at_the_crossing() {
    use FillReason::{Entry, StopLoss, TimeExit};
    let at = |clock| ms(DAY_1, clock);
    assert_eq!(
        run(&call_stopped_on(minute_close()), DAY_1),
        [
            (
                at(time!(09:20:01)),
                at(time!(09:20)),
                0,
                Side::Sell,
                10_140,
                Entry
            ),
            (
                at(time!(09:20:01)),
                at(time!(09:20)),
                1,
                Side::Sell,
                9_685,
                Entry
            ),
            (
                at(time!(13:05:43)),
                at(time!(12:30)),
                0,
                Side::Buy,
                10_150,
                StopLoss
            ),
            (
                at(time!(15:15:01)),
                at(time!(15:15)),
                1,
                Side::Buy,
                9_500,
                TimeExit
            ),
        ]
    );
}

#[test]
fn a_crossing_whose_bar_closes_back_inside_the_level_does_not_count() {
    use FillReason::{Entry, TimeExit};
    let at = |clock| ms(DAY_2, clock);
    assert_eq!(
        run(&call_stopped_on(close_of("3m")), DAY_2),
        [
            (
                at(time!(09:20:03)),
                at(time!(09:20:02)),
                0,
                Side::Sell,
                39_940,
                Entry
            ),
            (
                at(time!(09:20:03)),
                at(time!(09:20:02)),
                1,
                Side::Sell,
                37_960,
                Entry
            ),
            (
                at(time!(15:15:01)),
                at(time!(15:15)),
                0,
                Side::Buy,
                38_040,
                TimeExit
            ),
            (
                at(time!(15:15:01)),
                at(time!(15:15)),
                1,
                Side::Buy,
                36_540,
                TimeExit
            ),
        ]
    );
    let on_ltp = run(&call_stopped_on(json!({ "type": "ltp" })), DAY_2);
    assert_eq!(on_ltp[2].1, at(time!(10:10)));
}

#[test]
fn a_bar_closes_on_the_frame_stamped_at_its_end_as_a_broker_s_candle_does() {
    let at = |clock| ms(DAY_2, clock);
    assert_eq!(
        run(&call_stopped_on(minute_close()), DAY_2)[2],
        (
            at(time!(10:10:01)),
            at(time!(10:10)),
            0,
            Side::Buy,
            50_000,
            FillReason::StopLoss
        )
    );
}

#[test]
fn a_bar_closed_before_the_position_filled_never_stops_it() {
    use FillReason::{Entry, StopLoss};
    let at = |clock| ms(DAY_1, clock);
    let document = edited(|doc| {
        doc["timing"]["entry"]["at"] = Value::from("09:24:13");
        doc["legs"][0]["strike"] = json!({ "type": "exact_strike", "strike_paise": 2_500_000 });
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "points", "value_paise": 100 });
        doc["legs"][0]["risk"]["check_on"] = minute_close();
        doc["legs"][0]["reentry"] = Value::Null;
        doc["legs"][1]["risk"]["stop_loss"] = Value::Null;
        doc["legs"][1]["reentry"] = Value::Null;
        doc["overall_risk"] = Value::Null;
        doc["parameters"] = json!({});
    });
    let fills = run(&document, DAY_1);
    assert_eq!(
        fills[0],
        (
            at(time!(09:24:14)),
            at(time!(09:24:13)),
            0,
            Side::Sell,
            9_130,
            Entry
        )
    );
    assert_eq!(
        fills[2],
        (
            at(time!(09:45:01)),
            at(time!(09:45)),
            0,
            Side::Buy,
            9_530,
            StopLoss
        )
    );
}

#[test]
fn re_cost_on_a_candle_close_waits_for_a_bar_closed_after_the_exit() {
    use FillReason::{ReEntry, StopLoss};
    let at = |clock| ms(DAY_1, clock);
    let document = edited(|doc| {
        doc["legs"][0]["risk"]["check_on"] = minute_close();
        doc["legs"][1]["risk"]["stop_loss"] = Value::Null;
        doc["legs"][1]["reentry"] = Value::Null;
        doc["overall_risk"] = Value::Null;
    });
    let fills = run(&document, DAY_1);
    assert_eq!(
        fills[2],
        (
            at(time!(13:05:43)),
            at(time!(12:30)),
            0,
            Side::Buy,
            10_150,
            StopLoss
        )
    );
    assert_eq!(
        fills[3],
        (
            at(time!(14:00)),
            at(time!(13:59:59)),
            0,
            Side::Sell,
            10_490,
            ReEntry
        )
    );
    assert_eq!(fills.len(), 6);
}

#[test]
fn momentum_on_a_candle_close_counts_on_a_bar_closed_after_the_price_was_noted() {
    use FillReason::Entry;
    let at = |clock| ms(DAY_1, clock);
    let document = edited(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", "10:00:00"] });
        doc["legs"][0]["momentum"] = json!({ "type": "points_down", "value": 1_000 });
        doc["legs"][0]["risk"]["stop_loss"] = Value::Null;
        doc["legs"][0]["reentry"] = Value::Null;
        doc["legs"][0]["risk"]["check_on"] = minute_close();
        doc["legs"][1]["risk"]["stop_loss"] = Value::Null;
        doc["legs"][1]["reentry"] = Value::Null;
        doc["overall_risk"] = Value::Null;
        doc["parameters"] = json!({});
    });
    let fills = run(&document, DAY_1);
    assert_eq!(
        fills[0],
        (
            at(time!(09:20:01)),
            at(time!(09:20)),
            1,
            Side::Sell,
            9_685,
            Entry
        )
    );
    assert_eq!(
        fills[1],
        (
            at(time!(09:45:01)),
            at(time!(09:45)),
            0,
            Side::Sell,
            9_510,
            Entry
        )
    );
}

#[test]
fn an_overall_stop_on_a_candle_close_reads_every_leg_s_closed_bar_one_second_later() {
    use FillReason::OverallSl;
    let at = |clock| ms(DAY_1, clock);
    let document = |check_on: Value| {
        edited(|doc| {
            doc["legs"][0]["risk"]["stop_loss"] = Value::Null;
            doc["legs"][0]["reentry"] = Value::Null;
            doc["legs"][1]["risk"]["stop_loss"] = Value::Null;
            doc["legs"][1]["reentry"] = Value::Null;
            doc["overall_risk"]["stop_loss"]["value_paise"] = Value::from(-180_000);
            doc["overall_risk"]["check_on"] = check_on;
            doc["parameters"] = json!({});
        })
    };
    let on_ltp = run(&document(json!({ "type": "ltp" })), DAY_1);
    assert_eq!(on_ltp[2].1, at(time!(13:59:59)));
    let fills = run(&document(minute_close()), DAY_1);
    assert_eq!(
        fills[2],
        (
            at(time!(14:00:01)),
            at(time!(14:00)),
            0,
            Side::Buy,
            10_490,
            OverallSl
        )
    );
    assert_eq!(
        fills[3],
        (
            at(time!(14:00:01)),
            at(time!(14:00)),
            1,
            Side::Buy,
            12_120,
            OverallSl
        )
    );
}
