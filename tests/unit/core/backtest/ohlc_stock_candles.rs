use crate::backtest::ohlc_stock_support::{
    DAY, ENTRY_MS, EXIT_MS, equity, future, option, run, stock_bench,
};
use crate::backtest::ohlc_support::ohlc_fields;
use crate::results::candles::{CANDLE_FILLS_FILE, CandleFills, CandlePoint, FillFrame};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::json::read_json;
use crate::results::table::read_table;
use serde_json::{Value, json};
use tempfile::TempDir;

type Seen = (u16, i64, [i64; 4], FillFrame, CandlePoint, bool);

const ENTRY_MINUTE: i64 = ENTRY_MS - 15_000;
const EXIT_MINUTE: i64 = EXIT_MS - 15_000;

fn candle(opening: i64) -> [i64; 4] {
    [opening, opening + 150, opening - 100, opening + 40]
}

fn opened(leg: u16, minute: i64, opening: i64) -> Seen {
    let (frame, point) = (FillFrame::NextOpen, CandlePoint::Open);
    (leg, minute, candle(opening), frame, point, false)
}

fn seen(symbol: &str, legs: Value) -> Vec<Seen> {
    let (folder, result) = run(&stock_bench(), symbol, legs, ohlc_fields(DAY, DAY));
    assert_eq!(result.unwrap().days_traded, 1);
    stored(&folder)
}

fn stored(folder: &TempDir) -> Vec<Seen> {
    let mut fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    fills.sort_by_key(|fill| (fill.ts, fill.leg));
    let stored: CandleFills = read_json(&folder.path().join(CANDLE_FILLS_FILE)).unwrap();
    assert_eq!(stored.fills.len(), fills.len());
    fills
        .iter()
        .map(|fill| {
            let candle = stored
                .fills
                .iter()
                .find(|candle| candle.fill_id == fill.fill_id)
                .unwrap();
            (
                fill.leg,
                candle.minute_start,
                [candle.open, candle.high, candle.low, candle.close],
                candle.frame,
                candle.point,
                candle.between.is_some() || candle.floored,
            )
        })
        .collect()
}

#[test]
fn a_stock_run_names_the_candle_each_future_and_equity_fill_was_taken_from() {
    assert_eq!(
        seen("M&M", json!([future(), equity()])),
        [
            opened(0, ENTRY_MINUTE, 321_100),
            opened(1, ENTRY_MINUTE, 320_100),
            opened(0, EXIT_MINUTE, 321_200),
            opened(1, EXIT_MINUTE, 320_200),
        ]
    );
}

#[test]
fn a_stock_run_names_the_candle_of_a_future_on_bse() {
    assert_eq!(
        seen("INFY", json!([future()])),
        [
            opened(0, ENTRY_MINUTE, 321_100),
            opened(0, EXIT_MINUTE, 321_200),
        ]
    );
}

#[test]
fn a_stock_run_names_the_chain_candle_each_option_fill_was_taken_from() {
    let legs = json!([option("pe", "PE", "sell"), option("ce", "CE", "buy")]);
    assert_eq!(
        seen("INFY", legs),
        [
            opened(0, ENTRY_MINUTE, 1_990),
            opened(1, ENTRY_MINUTE, 8_010),
            opened(0, EXIT_MINUTE, 1_980),
            opened(1, EXIT_MINUTE, 8_020),
        ]
    );
}
