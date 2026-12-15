use crate::backtest::candle::CandleRun;
use crate::backtest::ohlc_support::{
    FRIDAY, LOT, OhlcBench, SLIPPAGE, candles, entering_on, ohlc_fields, run_week, with_fyers_iv,
};
use crate::backtest::record::{INSTRUMENTS_FILE, Instruments};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::clock::unix_second;
use crate::results::fills::{FILLS_FILE, Fill, FillReason, Side};
use crate::results::json::read_json;
use crate::results::table::read_table;
use time::Time;
use time::macros::time;

const ONLY_AT_THE_HIGH: &str = "spot > 25120";
const PE_25100: &str = "OPT:NFO:NIFTY:2026-08-04:2510000:PE";
const PE_25150: &str = "OPT:NFO:NIFTY:2026-08-04:2515000:PE";

type Entered = (i64, Side, i64, i64, String);

fn entered_on(condition: &str, run: &CandleRun<'_>) -> Vec<Entered> {
    tried(condition, run).unwrap()
}

fn tried(condition: &str, run: &CandleRun<'_>) -> Result<Vec<Entered>, String> {
    let document = read_only(&entering_on(condition));
    let fields = ohlc_fields(FRIDAY, FRIDAY);
    let (folder, result) = OhlcBench::new().run(&document, fields, run);
    result.map_err(|error| format!("{error:?}"))?;
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let carried: Instruments = read_json(&folder.path().join(INSTRUMENTS_FILE)).unwrap();
    let key = |id: u32| {
        let found = carried.instruments.iter().find(|one| one.id == id);
        found.map_or_else(String::new, |one| one.key.clone())
    };
    let entries = fills
        .iter()
        .filter(|fill| fill.reason == FillReason::Entry)
        .map(|fill| {
            let spelled = key(fill.security_id);
            (fill.ts, fill.side, fill.fill_price, fill.quantity, spelled)
        });
    Ok(entries.collect())
}

fn sold_at(clock: Time, paise: i64, key: &str) -> Vec<Entered> {
    let ts = (unix_second(FRIDAY, clock) * 1_000) as i64;
    let price = paise - i64::from(SLIPPAGE);
    vec![(ts, Side::Sell, price, LOT, key.to_string())]
}

#[test]
fn an_entry_that_turns_true_between_two_frames_fills_where_it_crossed_not_at_the_next_frame() {
    let root = run_week();
    let open_25110_to_high_25150_a_quarter_along = 6_600 + (5_800 - 6_600) / 4;
    assert_eq!(
        entered_on(ONLY_AT_THE_HIGH, &candles(&root, PathOrder::HighFirst)),
        sold_at(
            time!(10:30:30),
            open_25110_to_high_25150_a_quarter_along,
            PE_25100
        )
    );
    let low_25050_to_high_25150_seven_tenths_along = 11_800 + (5_800 - 11_800) * 7 / 10;
    for low_first in [PathOrder::LowFirst, PathOrder::Adverse] {
        assert_eq!(
            entered_on(ONLY_AT_THE_HIGH, &candles(&root, low_first)),
            sold_at(
                time!(10:30:45),
                low_25050_to_high_25150_seven_tenths_along,
                PE_25100
            )
        );
    }
}

#[test]
fn an_entry_takes_its_atm_strike_from_the_spot_where_it_crossed_not_from_its_frame() {
    let root = run_week();
    let high_first = candles(&root, PathOrder::HighFirst);
    let below_the_midpoint = entered_on("spot > 25120", &high_first);
    assert_eq!(below_the_midpoint[0].4, PE_25100);
    let above_the_midpoint = entered_on("spot > 25130", &high_first);
    let open_25110_to_high_25150_halfway = (10_200 + 6_200) / 2;
    assert_eq!(
        above_the_midpoint,
        sold_at(time!(10:30:30), open_25110_to_high_25150_halfway, PE_25150)
    );
}

#[test]
fn a_run_whose_iv_is_known_at_closes_only_still_judges_entries_at_closes() {
    let root = run_week();
    let fyers = with_fyers_iv(candles(&root, PathOrder::Adverse));
    assert_eq!(entered_on(ONLY_AT_THE_HIGH, &fyers), Vec::new());
}

#[test]
fn an_ohlc_run_reads_a_window_under_15_s_as_the_previous_frame_and_a_duration_length_in_frames() {
    let root = run_week();
    let colour = candles(&root, PathOrder::Adverse);
    let previous_frame = entered_on("last_when(spot > 25120, 1, 15s) > 0", &colour);
    assert!(!previous_frame.is_empty());
    let brief = tried("last_when(spot > 25120, 1, 1s) > 0", &colour);
    assert_eq!(brief, Ok(previous_frame));
    let four_frames = entered_on("spot > ema(spot, 4) + 10", &colour);
    assert!(!four_frames.is_empty());
    assert_eq!(tried("spot > ema(spot, 1m) + 10", &colour), Ok(four_frames));
}
