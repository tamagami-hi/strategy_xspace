use crate::backtest::input::RunFields;
use crate::backtest::ohlc_stock_support::{
    DAY, equity, fills_of, future, option, run_document, stock_bench,
};
use crate::backtest::ohlc_support::{SLIPPAGE, ohlc_fields, on_a_stock};
use crate::clock::unix_second;
use crate::results::candles::{CANDLE_FILLS_FILE, CandleFills, FillFrame};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::Side;
use crate::results::json::read_json;
use crate::results::table::read_table;
use crate::spec::series::BarTimeframe;
use serde_json::{Value, json};
use time::Time;
use time::macros::time;

fn ms(clock: Time) -> i64 {
    unix_second(DAY, clock) as i64 * 1_000
}

#[test]
fn a_stock_s_five_minute_run_fills_on_bars_built_from_its_minutes_and_says_so() {
    let mut document = on_a_stock("M&M", json!([future(), equity()]));
    document["timing"] = json!({
        "entry": { "at": "09:15:00" },
        "exit_time": "09:18:00",
        "no_reentry_after": "09:18:00"
    });
    let fields = RunFields {
        bar_timeframe: Some(BarTimeframe::M5),
        ..ohlc_fields(DAY, DAY)
    };
    let (folder, result) = run_document(&stock_bench(), ("M&M", document), fields, SLIPPAGE);
    let labels = result.unwrap().metrics.labels;
    let (entry, exit) = (ms(time!(09:17:30)), ms(time!(09:20:00)));
    assert_eq!(
        fills_of(&folder),
        [
            (0, Side::Buy, entry, 320_900 + 50, 200),
            (1, Side::Buy, entry, 319_900 + 50, 1),
            (0, Side::Sell, exit, 321_240 - 50, 200),
            (1, Side::Sell, exit, 320_240 - 50, 1),
        ]
    );
    assert!(
        labels
            .iter()
            .any(|label| label.starts_with("OHLC 5m (FYERS)"))
    );
    assert!(
        labels.contains(
            &"5m bars built from 1-minute candles on 1 of 1 days (derived, BAR-8): 1 bars partial"
                .to_string()
        )
    );
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let bars = events
        .iter()
        .find(|event| event.kind == "candle_bars")
        .unwrap();
    let detail: Value = serde_json::from_str(&bars.detail).unwrap();
    assert_eq!(
        detail,
        json!({
            "timeframe": "5m",
            "derived": true,
            "from": "1MIN/EQUITY/NSE/2026/2026-10-29.bin.zst",
            "bars": 1,
            "partial": [{ "start_ms": ms(time!(09:15)), "missing_minutes": 2 }],
            "short": null
        })
    );
    let stored: CandleFills = read_json(&folder.path().join(CANDLE_FILLS_FILE)).unwrap();
    let seen: Vec<_> = stored
        .fills
        .iter()
        .map(|fill| {
            (
                fill.minute_start,
                [fill.open, fill.high, fill.low, fill.close],
                fill.frame,
            )
        })
        .collect();
    let start = ms(time!(09:15));
    let near = [321_000, 321_350, 320_900, 321_240];
    let cash = [320_000, 320_350, 319_900, 320_240];
    assert_eq!(
        seen,
        [
            (start, near, FillFrame::Extreme1),
            (start, cash, FillFrame::Extreme1),
            (start, near, FillFrame::Close),
            (start, cash, FillFrame::Close),
        ]
    );
}

#[test]
fn a_stock_option_on_five_minute_bars_reads_its_chain_built_from_its_minutes() {
    let mut document = on_a_stock("INFY", json!([option("pe", "PE", "sell")]));
    document["timing"] = json!({
        "entry": { "at": "09:15:00" },
        "exit_time": "09:18:00",
        "no_reentry_after": "09:18:00"
    });
    let fields = RunFields {
        bar_timeframe: Some(BarTimeframe::M5),
        ..ohlc_fields(DAY, DAY)
    };
    let (folder, result) = run_document(&stock_bench(), ("INFY", document), fields, SLIPPAGE);
    let summary = result.unwrap();
    assert_eq!(summary.days_traded, 1);
    let times: Vec<i64> = fills_of(&folder).iter().map(|fill| fill.2).collect();
    assert_eq!(times, [ms(time!(09:17:30)), ms(time!(09:20:00))]);
    assert!(
        summary.metrics.labels.contains(
            &"5m bars built from 1-minute candles on 1 of 1 days (derived, BAR-8): 1 bars partial"
                .to_string()
        )
    );
}
