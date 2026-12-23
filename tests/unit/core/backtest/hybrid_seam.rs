use super::tests::{FIRST_SECOND_DAY, HybridBench, days_of, fills_of, hybrid_fields};
use crate::backtest::ohlc_support::{LOT, hybrid_seam, put_credit};
use crate::backtest::support::read_only;
use crate::clock::unix_second;
use crate::results::candles::{CANDLE_FILLS_FILE, CandleFills, FillFrame};
use crate::results::daily::{DailyRow, DataSource};
use crate::results::fills::{FILLS_FILE, Fill, FillReason, Side};
use crate::results::json::read_json;
use crate::results::table::read_table;
use serde_json::{Value, json};
use time::macros::{date, time};
use time::{Date, Time};

const CANDLE_DAY: Date = date!(2026 - 10 - 16);
const TUESDAY: Date = date!(2026 - 10 - 20);

fn at(date: Date, clock: Time) -> i64 {
    (unix_second(date, clock) * 1_000) as i64
}

fn held_over_the_weekend() -> Value {
    let mut json = put_credit();
    json["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:20:00" });
    json["timing"]["exit_time"] = Value::Null;
    json["timing"]["no_reentry_after"] = Value::Null;
    json["overall_risk"] = Value::Null;
    json["filters"]["weekdays"] = json!(["fri"]);
    json
}

#[test]
fn a_seconds_first_run_walks_the_candle_day_then_the_archive_s_next_days() {
    let bench = HybridBench::over(hybrid_seam());
    let document = read_only(&put_credit());
    let (folder, result) = bench.run(&document, hybrid_fields(CANDLE_DAY, TUESDAY));
    result.unwrap();
    let sources: Vec<(Date, Option<DataSource>)> = days_of(folder.path())
        .iter()
        .map(|day: &DailyRow| (day.date, day.data_source))
        .collect();
    assert_eq!(
        sources,
        [
            (CANDLE_DAY, Some(DataSource::Candles)),
            (FIRST_SECOND_DAY, Some(DataSource::Archive)),
            (TUESDAY, Some(DataSource::Archive)),
        ]
    );
}

#[test]
fn a_position_opened_on_the_candle_day_exits_at_the_archive_s_price_the_next_day() {
    let bench = HybridBench::over(hybrid_seam());
    let document = read_only(&held_over_the_weekend());
    let fields = hybrid_fields(CANDLE_DAY, FIRST_SECOND_DAY);
    let (folder, result) = bench.run(&document, fields);
    result.unwrap();
    let fills = fills_of(folder.path());
    let seen: Vec<(Date, u16, Side, i64, i64, FillReason)> = fills
        .iter()
        .map(|fill| {
            let (date, leg, side) = (fill.date, fill.leg, fill.side);
            (date, leg, side, fill.fill_price, fill.quantity, fill.reason)
        })
        .collect();
    let sold_at_the_0920_candle_s_next_open_of_80_less_0_50 = 7_950;
    let bought_at_the_0920_candle_s_next_open_of_16_plus_0_50 = 1_650;
    let bought_back_at_the_archive_s_0920_01_ask = 9_830;
    let sold_back_at_the_archive_s_0920_01_bid_four_strikes_down = 9_790 - 4 * 1_500;
    assert_eq!(
        seen,
        [
            (
                CANDLE_DAY,
                0,
                Side::Sell,
                sold_at_the_0920_candle_s_next_open_of_80_less_0_50,
                LOT,
                FillReason::Entry
            ),
            (
                CANDLE_DAY,
                1,
                Side::Buy,
                bought_at_the_0920_candle_s_next_open_of_16_plus_0_50,
                LOT,
                FillReason::Entry
            ),
            (
                FIRST_SECOND_DAY,
                0,
                Side::Buy,
                bought_back_at_the_archive_s_0920_01_ask,
                LOT,
                FillReason::TimeExit
            ),
            (
                FIRST_SECOND_DAY,
                1,
                Side::Sell,
                sold_back_at_the_archive_s_0920_01_bid_four_strikes_down,
                LOT,
                FillReason::TimeExit
            ),
        ]
    );
    let exits: Vec<i64> = fills.iter().skip(2).map(|fill| fill.ts).collect();
    assert_eq!(exits, [at(FIRST_SECOND_DAY, time!(09:20:01)); 2]);
    assert_eq!(fills[0].key, fills[2].key);
    let stored: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let entries: Vec<u32> = stored
        .iter()
        .filter(|fill| fill.date == CANDLE_DAY)
        .map(|fill| fill.fill_id)
        .collect();
    let candles: CandleFills = read_json(&folder.path().join(CANDLE_FILLS_FILE)).unwrap();
    let candled: Vec<(u32, i64, FillFrame)> = candles
        .fills
        .iter()
        .map(|candle| (candle.fill_id, candle.minute_start, candle.frame))
        .collect();
    let minute = at(CANDLE_DAY, time!(09:20:00));
    assert_eq!(
        candled,
        entries
            .iter()
            .map(|id| (*id, minute, FillFrame::NextOpen))
            .collect::<Vec<_>>()
    );
}

#[test]
fn an_overnight_strategy_filtered_out_on_the_candle_day_enters_on_the_archive_s_next_day() {
    let bench = HybridBench::over(hybrid_seam());
    let mut json = held_over_the_weekend();
    json["filters"]["weekdays"] = json!(["mon"]);
    let document = read_only(&json);
    let entries = |from: Date| {
        let (folder, result) = bench.run(&document, hybrid_fields(from, FIRST_SECOND_DAY));
        result.unwrap();
        fills_of(folder.path())
    };
    let fills = entries(CANDLE_DAY);
    let decided: Vec<i64> = fills.iter().map(|fill| fill.decision_ts).collect();
    assert_eq!(decided, [at(FIRST_SECOND_DAY, time!(09:20)); 2]);
    assert_eq!(fills, entries(FIRST_SECOND_DAY));
}
