use crate::backtest::ohlc_support::{
    OhlcBench, WEDNESDAY, candles, exiting_on, ohlc_fields, run_week,
};
use crate::candles::path::PathOrder;
use crate::clock::unix_second;
use crate::results::candles::{
    CANDLE_FILLS_FILE, CandleFills, CandlePoint, FillBetween, FillFrame,
};
use crate::results::fills::{FILLS_FILE, Fill, FillReason, Side};
use crate::results::json::read_json;
use crate::results::table::read_table;
use time::macros::time;

const JUMP: &str = "spot crosses_above spot[4] + 30";

type Exit = (i64, Side, i64, FillReason);

fn exit_and_candle() -> (Exit, FillFrame, CandlePoint, Option<FillBetween>) {
    let root = run_week();
    let fields = ohlc_fields(WEDNESDAY, WEDNESDAY);
    let run = candles(&root, PathOrder::Adverse);
    let (folder, result) = OhlcBench::new().run(&exiting_on(JUMP), fields, &run);
    result.unwrap();
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let stored: CandleFills = read_json(&folder.path().join(CANDLE_FILLS_FILE)).unwrap();
    let exit = fills
        .iter()
        .find(|fill| fill.reason != FillReason::Entry)
        .unwrap();
    let candle = stored
        .fills
        .iter()
        .find(|candle| candle.fill_id == exit.fill_id)
        .unwrap();
    (
        (exit.ts, exit.side, exit.fill_price, exit.reason),
        candle.frame,
        candle.point,
        candle.between,
    )
}

#[test]
fn a_crossing_inside_the_jump_minute_fills_where_it_crossed_on_the_tick_and_says_so() {
    let (exit, frame, point, between) = exit_and_candle();
    let ts = (unix_second(WEDNESDAY, time!(09:45:45)) * 1_000) as i64;
    assert_eq!(exit, (ts, Side::Buy, 7_440, FillReason::Signal));
    assert_eq!((frame, point), (FillFrame::Extreme2, CandlePoint::Low));
    assert_eq!(between.map(|at| at.from), Some(FillFrame::Extreme1));
    let fraction = between.map_or(0.0, |at| at.fraction);
    assert!((fraction - 29.0 / 48.0).abs() < 1e-9, "{between:?}");
}
