use crate::backtest::candle::uncovered;
use crate::backtest::candle_run::{one_minute_reason, refused_at_timeframe};
use crate::backtest::input::{RunError, RunFields};
use crate::backtest::ohlc_support::{
    LOT, OhlcBench, candles, entering_on, exiting_on, ohlc_fields, put_credit,
};
use crate::backtest::session::DayWindow;
use crate::backtest::support::{read_only, sessions};
use crate::candles::path::PathOrder;
use crate::candles::path_source::PathSource;
use crate::candles::support::candle_fixtures;
use crate::clock::unix_second;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason, Side};
use crate::results::table::read_table;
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
    let run = candles(&root, PathOrder::Adverse);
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
    let run = candles(&root, PathOrder::Adverse);
    let (_folder, result) = OhlcBench::new().run(&document, five(FIVE_DAY, FIVE_DAY), &run);
    let labels = result.unwrap().metrics.labels;
    assert!(
        labels
            .iter()
            .any(|label| label.starts_with("OHLC 5m (FYERS)")),
        "{labels:?}"
    );
}

fn events_of(folder: &Path) -> Vec<Event> {
    read_table::<Event>(&folder.join(EVENTS_FILE)).unwrap()
}

fn bar_flags(folder: &Path) -> Vec<(Date, i64, serde_json::Value)> {
    events_of(folder)
        .into_iter()
        .filter(|event| event.kind == "candle_bars")
        .map(|event| {
            (
                event.date,
                event.ts,
                serde_json::from_str(&event.detail).unwrap(),
            )
        })
        .collect()
}

fn ms_on(date: Date, clock: Time) -> i64 {
    (unix_second(date, clock) * 1_000) as i64
}

#[test]
fn a_day_with_only_one_minute_candles_runs_on_five_minute_bars_built_from_them_and_says_so() {
    let root = bar_root();
    let document = read_only(&put_credit());
    let run = candles(&root, PathOrder::Adverse);
    let (folder, result) = OhlcBench::new().run(&document, five(FIVE_DAY, MINUTE_DAY), &run);
    let summary = result.unwrap();
    assert_eq!((summary.days_total, summary.days_traded), (2, 2));
    assert!(summary.left_out.is_empty(), "{:?}", summary.left_out);
    let labels = &summary.metrics.labels;
    assert!(
        labels.iter().any(|label| label
            == "5m bars built from 1-minute candles on 1 of 2 days (derived, BAR-8): 0 bars partial"),
        "{labels:?}"
    );
    assert_eq!(
        bar_flags(folder.path()),
        [(
            MINUTE_DAY,
            ms_on(MINUTE_DAY, time!(09:15)),
            json!({
                "timeframe": "5m",
                "derived": true,
                "from": "1MIN/CHAIN/NSE/NIFTY/2026/2026-07-27.bin.zst",
                "bars": 75,
                "partial": [],
                "short": null
            })
        )]
    );
}

#[test]
fn a_built_five_minute_bar_opens_at_its_first_minutes_open() {
    let root = bar_root();
    let document = read_only(&put_credit());
    let run = candles(&root, PathOrder::Adverse);
    let bench = OhlcBench::new();
    let built = bench.fills(&document, five(MINUTE_DAY, MINUTE_DAY), &run);
    let minute = bench.fills(&document, ohlc_fields(MINUTE_DAY, MINUTE_DAY), &run);
    let entries = |fills: &[Fill]| -> Vec<(i64, i64)> {
        fills
            .iter()
            .filter(|fill| fill.reason == FillReason::Entry)
            .map(|fill| (fill.ts, fill.fill_price))
            .collect()
    };
    let (on_bars, on_minutes) = (entries(&built), entries(&minute));
    assert_eq!(on_minutes.len(), 2);
    assert_eq!(on_minutes[0].0, ms_on(MINUTE_DAY, time!(09:20:15)));
    assert!(
        on_bars
            .iter()
            .all(|(ts, _)| *ts == ms_on(MINUTE_DAY, time!(09:21:15)))
    );
    let prices = |fills: &[(i64, i64)]| -> Vec<i64> { fills.iter().map(|fill| fill.1).collect() };
    assert_eq!(prices(&on_bars), prices(&on_minutes));
}

#[test]
fn a_sixty_minute_run_ends_on_a_short_bar_stamped_inside_the_session() {
    let root = bar_root();
    let mut held = put_credit();
    held["timing"]["entry"] = json!({ "at": "10:15:00" });
    held["overall_risk"] = json!(null);
    let document = read_only(&held);
    let run = candles(&root, PathOrder::Adverse);
    let fields = RunFields {
        bar_timeframe: Some(BarTimeframe::M60),
        ..ohlc_fields(MINUTE_DAY, MINUTE_DAY)
    };
    let bench = OhlcBench::new();
    let (folder, result) = bench.run(&document, fields, &run);
    let summary = result.unwrap();
    let labels = &summary.metrics.labels;
    assert!(
        labels.iter().any(|label| label
            == "1 of 1 days end on a short last bar, its four frames stamped inside the session (BAR-8)"),
        "{labels:?}"
    );
    let flags = bar_flags(folder.path());
    assert_eq!(flags.len(), 1);
    assert_eq!(
        flags[0].2["short"],
        json!({ "start_ms": ms_on(MINUTE_DAY, time!(15:15)), "seconds": 900 })
    );
    let fills = read_table::<Fill>(&folder.path().join(FILLS_FILE)).unwrap();
    let exits: Vec<i64> = fills
        .iter()
        .filter(|fill| fill.reason == FillReason::TimeExit)
        .map(|fill| fill.ts)
        .collect();
    assert_eq!(exits.len(), 2, "{fills:?}");
    assert!(
        exits
            .iter()
            .all(|ts| *ts == ms_on(MINUTE_DAY, time!(15:18:45)))
    );
}

#[test]
fn a_built_bars_missing_minutes_are_counted_in_the_days_gaps() {
    let source = PathSource::new(
        bar_root(),
        crate::archive::layout::Underlying::from_name("NIFTY").unwrap(),
        PathOrder::Adverse,
    )
    .unwrap()
    .at(crate::candles::names::Timeframe::of_minutes(5).unwrap())
    .with_sessions(sessions().into());
    let whole = std::sync::Arc::new(source.walk(&source.read(MINUTE_DAY).unwrap()));
    let mut minutes = crate::candles::read::read_chain(
        &bar_root(),
        &crate::candles::support::place("1MIN/CHAIN/NSE/NIFTY/2026/2026-07-27.bin.zst"),
    )
    .unwrap();
    minutes.reading.frames.remove(2);
    let close = Some(unix_second(MINUTE_DAY, time!(15:30)));
    let built = crate::candles::built::built_bars(&minutes, source.timeframe(), close);
    let gapped = std::sync::Arc::new(source.walk(&built));
    let window = DayWindow {
        session: 11,
        special: false,
        open: unix_second(MINUTE_DAY, time!(09:15)),
        close: unix_second(MINUTE_DAY, time!(15:30)),
        close_time: time!(15:30),
        start: unix_second(MINUTE_DAY, time!(09:15)),
        end: unix_second(MINUTE_DAY, time!(15:30)),
    };
    assert_eq!(uncovered(&whole, window), Some(0));
    assert_eq!(uncovered(&gapped, window), Some(60));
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
fn a_day_held_only_at_a_timeframe_other_than_its_own_or_1min_is_left_out_and_names_the_timeframes_it_holds()
 {
    let root = tempfile::tempdir().unwrap();
    copied(&bar_root(), root.path());
    held_only_at(root.path(), "3MIN", THREE_DAY);
    held_only_at(root.path(), "15MIN", FIFTEEN_DAY);
    let document = read_only(&put_credit());
    let run = candles(root.path(), PathOrder::Adverse);
    let fields = five(FIVE_DAY, FIFTEEN_DAY);
    let (_folder, result) = OhlcBench::new().run(&document, fields, &run);
    let summary = result.unwrap();
    assert_eq!(summary.days_traded, 2);
    let left: Vec<(Date, &str)> = summary
        .left_out
        .iter()
        .map(|left| (left.date, left.detail.as_str()))
        .collect();
    let only = |date: Date, held: &str| {
        format!(
            "no 5MIN or 1MIN candle chain file for NIFTY on {date}, only {held} candles; a run's bars are built from 1MIN candles alone (BAR-8)"
        )
    };
    assert_eq!(
        left,
        [
            (THREE_DAY, only(THREE_DAY, "3MIN").as_str()),
            (FIFTEEN_DAY, only(FIFTEEN_DAY, "15MIN").as_str()),
        ]
    );
}

#[test]
fn a_length_that_is_no_whole_number_of_75_s_frames_is_refused_naming_it() {
    let root = bar_root();
    let run = candles(&root, PathOrder::Adverse);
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
    let run = candles(&root, PathOrder::Adverse);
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
fn a_document_that_counts_minutes_names_why_it_runs_on_one_minute_bars_alone() {
    let spiked = read_only(&entering_on("spike(\"spot\", 5m, 2, 5m).up >= 1"));
    let weighed = exiting_on("straddle(\"atm\") > straddle_vwap(\"atm\")");
    let plain = exiting_on("spot > ema(spot, 90m)");
    let reasons = [&spiked, &weighed, &plain].map(one_minute_reason);
    assert_eq!(
        reasons,
        [
            Some("spike() counts one-minute candles"),
            Some("a VWAP is worked from one-minute candles"),
            None
        ]
    );
    assert_eq!(
        refused_at_timeframe(&spiked, Some(BarTimeframe::M15)).unwrap(),
        "spike() counts one-minute candles, which a 15m ohlc run does not walk"
    );
    assert_eq!(refused_at_timeframe(&spiked, Some(BarTimeframe::M1)), None);
}

#[test]
fn a_one_minute_run_over_the_same_root_reads_only_the_one_minute_day_and_names_the_other() {
    let root = bar_root();
    let mut document = put_credit();
    document["overall_risk"] = json!(null);
    let run = candles(&root, PathOrder::Adverse);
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
            "no 1MIN candle chain file for NIFTY on 2026-07-24, only 5MIN candles; a run's bars are built from 1MIN candles alone (BAR-8)"
        )]
    );
}
