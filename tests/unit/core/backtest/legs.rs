use crate::backtest::support::{Bench, edited, fields};
use crate::clock::unix_second;
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason, Side};
use crate::results::table::read_table;
use crate::results::trades::{TRADES_FILE, Trade};
use serde_json::{Value, json};
use std::path::Path;
use time::macros::{date, time};
use time::{Date, Time};

const DAY_1: Date = date!(2026 - 10 - 26);

fn ms(at: Time) -> i64 {
    unix_second(DAY_1, at) as i64 * 1000
}

fn fills_of(folder: &Path) -> Vec<(i64, i64, u16, Side, i64, FillReason)> {
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).unwrap();
    fills
        .iter()
        .map(|f| (f.ts, f.decision_ts, f.leg, f.side, f.fill_price, f.reason))
        .collect()
}

fn bought_call_with_a_target() -> crate::spec::document::Document {
    edited(|json| {
        json["legs"][0]["id"] = Value::from("ce_long");
        json["legs"][0]["action"] = Value::from("buy");
        json["legs"][0]["risk"]["stop_loss"] = Value::Null;
        json["legs"][0]["risk"]["target"] = json!({ "type": "points", "value_paise": 2_000 });
        json["legs"][0]["risk"]["check_on"] = json!({ "type": "touch" });
        json["legs"][0]["reentry"] = json!({ "on": "target", "type": "re_cost", "max_count": 1 });
        json["legs"][1]["risk"]["stop_loss"] = Value::Null;
        json["leg_settings"]["square_off"] = Value::from("complete");
        json["parameters"] = json!({});
    })
}

#[test]
fn a_bought_leg_s_target_on_its_touch_exits_it_and_a_complete_square_off_every_leg() {
    let bench = Bench::examples();
    let (folder, _) = bench.run(&bought_call_with_a_target(), fields(DAY_1, DAY_1));
    use FillReason::{Entry, Target};
    assert_eq!(
        fills_of(folder.path()),
        [
            (
                ms(time!(09:20:01)),
                ms(time!(09:20:00)),
                0,
                Side::Buy,
                10_160,
                Entry
            ),
            (
                ms(time!(09:20:01)),
                ms(time!(09:20:00)),
                1,
                Side::Sell,
                9_685,
                Entry
            ),
            (
                ms(time!(11:42:17)),
                ms(time!(11:42:16)),
                0,
                Side::Sell,
                12_660,
                Target
            ),
            (
                ms(time!(11:42:17)),
                ms(time!(11:42:16)),
                1,
                Side::Buy,
                7_600,
                Target
            ),
        ]
    );
    let trades: Vec<Trade> = read_table(&folder.path().join(TRADES_FILE)).unwrap();
    let gross: Vec<Option<i64>> = trades.iter().map(|trade| trade.gross_pnl).collect();
    assert_eq!(gross, [Some(162_500), Some(135_525)]);
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let squared: Vec<(i64, &str)> = events
        .iter()
        .filter(|e| e.kind == "square_off" || e.kind == "re_entry_armed")
        .map(|e| (e.ts, e.detail.as_str()))
        .collect();
    assert_eq!(squared, [(ms(time!(11:42:16)), r#"{"by":"ce_long"}"#)]);
}

#[test]
fn a_leg_stop_and_the_overall_stop_in_one_second_queue_one_exit_for_the_leg() {
    let bench = Bench::examples();
    let day_2 = date!(2026 - 10 - 28);
    let tighter = edited(|json| {
        json["overall_risk"]["stop_loss"]["value_paise"] = Value::from(-525_000);
    });
    let (folder, _) = bench.run(&tighter, fields(day_2, day_2));
    let at = |clock: Time| unix_second(day_2, clock) as i64 * 1000;
    use FillReason::{Entry, OverallSl, StopLoss};
    assert_eq!(
        fills_of(folder.path()),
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
                at(time!(10:10:01)),
                at(time!(10:10:00)),
                0,
                Side::Buy,
                50_000,
                StopLoss
            ),
            (
                at(time!(10:10:01)),
                at(time!(10:10:00)),
                1,
                Side::Buy,
                38_550,
                OverallSl
            ),
        ]
    );
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let stops: Vec<(i64, &str, &str)> = events
        .iter()
        .filter(|e| e.kind == "overall_stop")
        .map(|e| (e.ts, e.kind.as_str(), e.detail.as_str()))
        .collect();
    assert_eq!(
        stops,
        [(
            at(time!(10:10:00)),
            "overall_stop",
            r#"{"mtm_paise":-528125}"#
        )]
    );
}

#[test]
fn an_exit_due_after_the_window_s_last_captured_second_leaves_the_trade_and_the_day_unknown() {
    let bench = Bench::examples();
    let late = edited(|json| {
        json["session"]["end"] = Value::from("15:40:00");
        json["timing"]["exit_time"] = Value::from("15:39:00");
    });
    let (folder, summary) = bench.run(&late, fields(DAY_1, DAY_1));
    assert_eq!(summary.unwrap().days_traded, 1);
    let fills = fills_of(folder.path());
    assert_eq!(fills.len(), 5);
    assert!(fills.iter().all(|fill| fill.0 <= ms(time!(14:00:01))));
    let trades: Vec<Trade> = read_table(&folder.path().join(TRADES_FILE)).unwrap();
    let last = trades.last().unwrap();
    assert_eq!((last.leg, last.entry_price), (0, 10_125));
    assert_eq!(
        (last.exit_ts, last.exit_price, last.gross_pnl),
        (None, None, None)
    );
    let days: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    assert_eq!(days[0].status, DayStatus::Traded);
    assert_eq!((days[0].gross_pnl, days[0].net_pnl), (None, None));
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let unfilled: Vec<(i64, Option<u16>, &str)> = events
        .iter()
        .filter(|e| e.kind == "unfilled_at_close")
        .map(|e| (e.ts, e.leg, e.detail.as_str()))
        .collect();
    assert_eq!(
        unfilled,
        [(ms(time!(15:39:00)), Some(0), r#"{"valued":false}"#)]
    );
}
