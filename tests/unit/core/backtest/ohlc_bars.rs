use crate::backtest::input::{RunError, RunFields};
use crate::backtest::ohlc_support::{
    LOT, OhlcBench, candles, entering_on, exiting_on, ohlc_fields, put_credit,
};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::candles::support::candle_fixtures;
use crate::clock::unix_second;
use crate::results::fills::{Fill, FillReason, Side};
use crate::spec::series::BarTimeframe;
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use time::macros::{date, time};
use time::{Date, Time};

const FIVE_DAY: Date = date!(2026 - 07 - 24);
const MINUTE_DAY: Date = date!(2026 - 07 - 27);
const THREE_DAY: Date = date!(2026 - 07 - 28);
const FIFTEEN_DAY: Date = date!(2026 - 07 - 29);

fn bar_root() -> PathBuf {
    candle_fixtures().join("RUN_5M")
}

fn five(from: Date, to: Date) -> RunFields {
    RunFields {
        bar_timeframe: Some(BarTimeframe::M5),
        ..ohlc_fields(from, to)
    }
}

fn at(clock: Time) -> i64 {
    (unix_second(FIVE_DAY, clock) * 1_000) as i64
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

fn unsupported(error: RunError) -> String {
    match error {
        RunError::Unsupported(message) => message,
        other => panic!("not refused as unsupported: {other}"),
    }
}

#[test]
fn a_five_minute_run_fills_on_its_bars_frames() {
    let root = bar_root();
    let document = read_only(&put_credit());
    let run = candles(&root, PathOrder::Colour);
    let fills = OhlcBench::new().fills(&document, five(FIVE_DAY, FIVE_DAY), &run);
    let entered = at(time!(09:21:15));
    let exited = at(time!(15:11:15));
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

#[test]
fn a_five_minute_run_names_its_timeframe_in_its_basis() {
    let root = bar_root();
    let document = read_only(&put_credit());
    let run = candles(&root, PathOrder::Colour);
    let (_folder, result) = OhlcBench::new().run(&document, five(FIVE_DAY, FIVE_DAY), &run);
    let labels = result.unwrap().metrics.labels;
    assert!(
        labels
            .iter()
            .any(|label| label.starts_with("OHLC 5m (FYERS)")),
        "{labels:?}"
    );
}

#[test]
fn a_day_with_only_one_minute_candles_is_left_out_of_a_five_minute_run_and_named() {
    let root = bar_root();
    let document = read_only(&put_credit());
    let run = candles(&root, PathOrder::Colour);
    let (_folder, result) = OhlcBench::new().run(&document, five(FIVE_DAY, MINUTE_DAY), &run);
    let summary = result.unwrap();
    assert_eq!(summary.days_traded, 1);
    let left: Vec<(Date, &str)> = summary
        .left_out
        .iter()
        .map(|left| (left.date, left.detail.as_str()))
        .collect();
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0].0, MINUTE_DAY);
    assert!(
        left[0].1.contains("no 5MIN candle chain file") && left[0].1.contains("Q-116"),
        "{}",
        left[0].1
    );
}

fn copied(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            fs::create_dir_all(&target).unwrap();
            copied(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

fn held_only_at(root: &Path, folder: &str, date: Date) {
    let chain = root.join(folder).join("CHAIN/NSE/NIFTY/2026");
    fs::create_dir_all(&chain).unwrap();
    let source = bar_root().join("5MIN/CHAIN/NSE/NIFTY/2026/2026-07-24.bin.zst");
    fs::copy(source, chain.join(format!("{date}.bin.zst"))).unwrap();
}

#[test]
fn a_day_held_only_at_another_timeframe_is_left_out_and_names_the_timeframes_it_holds() {
    let root = tempfile::tempdir().unwrap();
    copied(&bar_root(), root.path());
    held_only_at(root.path(), "3MIN", THREE_DAY);
    held_only_at(root.path(), "15MIN", FIFTEEN_DAY);
    let document = read_only(&put_credit());
    let run = candles(root.path(), PathOrder::Colour);
    let fields = five(FIVE_DAY, FIFTEEN_DAY);
    let (_folder, result) = OhlcBench::new().run(&document, fields, &run);
    let summary = result.unwrap();
    assert_eq!(summary.days_traded, 1);
    let left: Vec<(Date, &str)> = summary
        .left_out
        .iter()
        .map(|left| (left.date, left.detail.as_str()))
        .collect();
    let only = |date: Date, held: &str| {
        format!(
            "no 5MIN candle chain file for NIFTY on {date}, only {held} candles, which are not resampled (Q-116)"
        )
    };
    assert_eq!(
        left,
        [
            (MINUTE_DAY, only(MINUTE_DAY, "1MIN").as_str()),
            (THREE_DAY, only(THREE_DAY, "3MIN").as_str()),
            (FIFTEEN_DAY, only(FIFTEEN_DAY, "15MIN").as_str()),
        ]
    );
}

#[test]
fn a_length_that_is_no_whole_number_of_75_s_frames_is_refused_naming_it() {
    let root = bar_root();
    let run = candles(&root, PathOrder::Colour);
    let bench = OhlcBench::new();
    let odd = exiting_on("spot > ema(spot, 89m)");
    let (_folder, result) = bench.run(&odd, five(FIVE_DAY, FIVE_DAY), &run);
    let refused = result.unwrap_err().to_string();
    assert!(refused.contains("E_SERIES_FOR_MODE"), "{refused}");
    let whole = exiting_on("spot > ema(spot, 90m)");
    let (_folder, result) = bench.run(&whole, five(FIVE_DAY, FIVE_DAY), &run);
    result.unwrap();
    let (_folder, result) = bench.run(&odd, ohlc_fields(MINUTE_DAY, MINUTE_DAY), &run);
    result.unwrap();
}

#[test]
fn spike_and_vwap_are_refused_on_bars_other_than_one_minute() {
    let root = bar_root();
    let run = candles(&root, PathOrder::Colour);
    let bench = OhlcBench::new();
    let spiked = read_only(&entering_on("spike(\"spot\", 5m, 2, 5m).up >= 1"));
    let (_folder, result) = bench.run(&spiked, five(FIVE_DAY, FIVE_DAY), &run);
    assert!(unsupported(result.unwrap_err()).starts_with("spike() counts one-minute candles"));
    let weighed = exiting_on("straddle(\"atm\") > straddle_vwap(\"atm\")");
    let (_folder, result) = bench.run(&weighed, five(FIVE_DAY, FIVE_DAY), &run);
    assert!(
        unsupported(result.unwrap_err()).starts_with("a VWAP is worked from one-minute candles")
    );
}

#[test]
fn a_one_minute_run_over_the_same_root_reads_only_the_one_minute_day_and_names_the_other() {
    let root = bar_root();
    let mut document = put_credit();
    document["overall_risk"] = json!(null);
    let run = candles(&root, PathOrder::Colour);
    let fields = ohlc_fields(FIVE_DAY, MINUTE_DAY);
    let (_folder, result) = OhlcBench::new().run(&read_only(&document), fields, &run);
    let summary = result.unwrap();
    assert_eq!((summary.days_total, summary.days_traded), (2, 1));
    let left: Vec<(Date, &str)> = summary
        .left_out
        .iter()
        .map(|left| (left.date, left.detail.as_str()))
        .collect();
    assert_eq!(
        left,
        [(
            FIVE_DAY,
            "no 1MIN candle chain file for NIFTY on 2026-07-24, only 5MIN candles, which are not resampled (Q-116)"
        )]
    );
}
