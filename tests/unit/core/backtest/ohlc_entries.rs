use crate::backtest::candle::CandleRun;
use crate::backtest::ohlc_support::{
    FRIDAY, LOT, OhlcBench, candles, entering_on, ohlc_fields, run_week, with_fyers_iv,
};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::clock::unix_second;
use crate::results::fills::{Fill, FillReason, Side};
use time::Time;
use time::macros::time;

const ONLY_AT_THE_HIGH: &str = "spot > 25120";

fn entries(run: &CandleRun<'_>) -> Vec<(i64, Side, i64, i64, FillReason)> {
    let document = read_only(&entering_on(ONLY_AT_THE_HIGH));
    let fills: Vec<Fill> = OhlcBench::new().fills(&document, ohlc_fields(FRIDAY, FRIDAY), run);
    fills
        .iter()
        .filter(|fill| fill.reason == FillReason::Entry)
        .map(|fill| {
            (
                fill.ts,
                fill.side,
                fill.fill_price,
                fill.quantity,
                fill.reason,
            )
        })
        .collect()
}

fn sold_at(clock: Time, paise: i64) -> Vec<(i64, Side, i64, i64, FillReason)> {
    let ts = (unix_second(FRIDAY, clock) * 1_000) as i64;
    vec![(ts, Side::Sell, paise - 50, LOT, FillReason::Entry)]
}

#[test]
fn an_entry_true_only_at_the_red_minutes_high_enters_and_fills_at_the_next_frame() {
    let root = run_week();
    assert_eq!(
        entries(&candles(&root, PathOrder::Colour)),
        sold_at(time!(10:30:45), 16_200)
    );
    assert_eq!(
        entries(&candles(&root, PathOrder::LowFirst)),
        sold_at(time!(10:31:00), 14_200)
    );
}

#[test]
fn a_run_whose_iv_is_known_at_closes_only_still_judges_entries_at_closes() {
    let root = run_week();
    let fyers = with_fyers_iv(candles(&root, PathOrder::Colour));
    assert_eq!(entries(&fyers), Vec::new());
}
