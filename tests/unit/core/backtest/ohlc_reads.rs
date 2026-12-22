use crate::archive::source::opens::{Count, take};
use crate::backtest::ohlc_stock_support::{
    DAY, equity, future, option, run_document_in, sids, stock_bench,
};
use crate::backtest::ohlc_support::{
    FRIDAY, MONDAY, OhlcBench, SLIPPAGE, candles, ohlc_fields, on_a_stock, put_credit, run_week,
};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::candles::support::copied;
use serde_json::json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn decoded(read: &BTreeMap<PathBuf, Count>, folder: &str) -> Vec<(String, u32)> {
    read.iter()
        .filter(|(path, _)| path.starts_with(folder))
        .map(|(path, count)| (path.display().to_string(), count.decodes()))
        .collect()
}

fn at_most(found: &[(String, u32)], most: u32) -> bool {
    !found.is_empty() && found.iter().all(|(_, decodes)| *decodes <= most)
}

#[test]
fn an_ohlc_run_decodes_each_chain_file_at_most_twice() {
    let held = copied(&run_week());
    let root = held.path().to_path_buf();
    let bench = OhlcBench::new();
    let document = read_only(&put_credit());
    let fields = ohlc_fields(MONDAY, FRIDAY);
    let run = candles(&root, PathOrder::Adverse);
    let catalogue = bench.catalogue(&root, &fields);
    take(&root);
    let (_folder, result) = bench.run_with_catalogue(&document, fields, &run, &catalogue);
    assert!(result.unwrap().days_traded > 0);
    let chain = decoded(&take(&root), "1MIN/CHAIN");
    assert!(at_most(&chain, 2), "{chain:?}");
}

fn stock_reads(root: &Path) -> BTreeMap<PathBuf, Count> {
    let legs = json!([option("ce", "CE", "buy"), future(), equity()]);
    let document = ("M&M", on_a_stock("M&M", legs));
    let mut bench = stock_bench();
    bench.lot_sizes.push(crate::tables::LotSizeRow {
        id: 905,
        underlying: "M&M".into(),
        instrument_kind: crate::tables::InstrumentKind::StockOption,
        lot_size: 200,
        first_expiry: time::macros::date!(2026 - 10 - 01),
        verified: true,
    });
    let fields = (ohlc_fields(DAY, DAY), SLIPPAGE);
    take(root);
    let (_folder, result) = run_document_in(root, &bench, document, fields);
    assert_eq!(result.unwrap().days_traded, 1);
    take(root)
}

#[test]
fn a_stock_run_decodes_no_file_after_its_walk() {
    let held = copied(&sids());
    let read = stock_reads(held.path());
    for folder in ["1MIN/EQUITY", "1MIN/FUTURES", "1MIN/CHAIN"] {
        let found = decoded(&read, folder);
        assert!(at_most(&found, 2), "{folder}: {read:?}");
    }
}

fn every_once(found: &[(String, u32)]) -> bool {
    !found.is_empty() && found.iter().all(|(_, decodes)| *decodes == 1)
}

fn week_reads(fields: crate::backtest::input::RunFields) -> BTreeMap<PathBuf, Count> {
    let held = copied(&run_week());
    let root = held.path().to_path_buf();
    let bench = OhlcBench::new();
    let document = read_only(&put_credit());
    let run = candles(&root, PathOrder::Adverse);
    let catalogue = bench.catalogue(&root, &fields);
    take(&root);
    let (_folder, result) = bench.run_with_catalogue(&document, fields, &run, &catalogue);
    assert!(result.unwrap().days_traded > 0);
    take(&root)
}

#[test]
fn an_ohlc_run_without_a_profile_decodes_each_chain_file_once() {
    let chain = decoded(&week_reads(ohlc_fields(MONDAY, FRIDAY)), "1MIN/CHAIN");
    assert!(every_once(&chain), "{chain:?}");
}

#[test]
fn a_bar_run_decodes_each_minute_chain_file_once() {
    let fields = crate::backtest::input::RunFields {
        bar_timeframe: Some(crate::spec::series::BarTimeframe::M5),
        ..ohlc_fields(MONDAY, FRIDAY)
    };
    let chain = decoded(&week_reads(fields), "1MIN/CHAIN");
    assert!(every_once(&chain), "{chain:?}");
}

#[test]
fn a_stock_run_decodes_each_equity_futures_and_chain_file_once() {
    let held = copied(&sids());
    let read = stock_reads(held.path());
    for folder in ["1MIN/EQUITY", "1MIN/FUTURES", "1MIN/CHAIN"] {
        let found = decoded(&read, folder);
        assert!(every_once(&found), "{folder}: {read:?}");
    }
}

const WEDNESDAY_CHAIN: &str = "1MIN/CHAIN/NSE/NIFTY/2026/2026-07-29.bin.zst";

fn with_an_empty_wednesday() -> tempfile::TempDir {
    let held = copied(&run_week());
    let broken = crate::candles::support::candle_fixtures()
        .join("broken/empty/1MIN/CHAIN/NSE/NIFTY/2026/2026-10-29.bin.zst");
    std::fs::copy(broken, held.path().join(WEDNESDAY_CHAIN)).unwrap();
    held
}

#[test]
fn a_refused_chain_day_is_left_out_as_before() {
    let held = with_an_empty_wednesday();
    let bench = OhlcBench::new();
    let document = read_only(&put_credit());
    let run = candles(held.path(), PathOrder::Adverse);
    let (folder, result) = bench.run(&document, ohlc_fields(MONDAY, FRIDAY), &run);
    let summary = result.unwrap();
    let out: Vec<_> = summary
        .left_out
        .iter()
        .filter(|out| out.date == crate::backtest::ohlc_support::WEDNESDAY)
        .collect();
    assert_eq!(out.len(), 1, "{:?}", summary.left_out);
    assert_eq!(out[0].status, crate::backtest::input::REFUSED_CANDLE_FILE);
    let refused = format!("{WEDNESDAY_CHAIN} is refused: ");
    assert!(out[0].detail.starts_with(&refused), "{}", out[0].detail);
    let dates: Vec<_> = summary
        .refused_candles
        .iter()
        .map(|candle| candle.date)
        .collect();
    assert_eq!(dates, [crate::backtest::ohlc_support::WEDNESDAY]);
    let record: serde_json::Value = serde_json::from_slice(
        &std::fs::read(folder.path().join(crate::backtest::record::RUN_FILE)).unwrap(),
    )
    .unwrap();
    let expiries = record["chain_expiries"].as_object().unwrap();
    assert!(!expiries.contains_key("2026-07-29"));
    assert_eq!(expiries.len(), 4);
}

fn with_a_refused_vix(day: &str) -> tempfile::TempDir {
    let held = copied(&crate::candles::support::path_week());
    let broken = crate::candles::support::candle_fixtures()
        .join("broken/empty/1MIN/CHAIN/NSE/NIFTY/2026/2026-10-29.bin.zst");
    let vix = format!("1MIN/INDEX/NSE/INDIAVIX/2026/{day}.bin.zst");
    std::fs::copy(broken, held.path().join(vix)).unwrap();
    held
}

#[test]
fn a_day_left_out_for_its_vix_file_keeps_its_expiry_and_bars() {
    let held = with_a_refused_vix("2026-09-02");
    let bench = OhlcBench::new();
    let mut spec = put_credit();
    spec["filters"]["vix"] =
        json!({ "op": "above", "value_x100": 0, "at": "entry", "origin": "BANKNIFTY" });
    let document = read_only(&spec);
    let run = candles(held.path(), PathOrder::Adverse);
    let days = ohlc_fields(
        time::macros::date!(2026 - 09 - 01),
        time::macros::date!(2026 - 09 - 03),
    );
    let (folder, result) = bench.run(&document, days, &run);
    let summary = result.unwrap();
    let left: Vec<String> = summary
        .left_out
        .iter()
        .map(|out| out.date.to_string())
        .collect();
    assert_eq!(left, ["2026-09-02"]);
    let record: serde_json::Value = serde_json::from_slice(
        &std::fs::read(folder.path().join(crate::backtest::record::RUN_FILE)).unwrap(),
    )
    .unwrap();
    let expiries: Vec<&String> = record["chain_expiries"]
        .as_object()
        .unwrap()
        .keys()
        .collect();
    assert_eq!(expiries, ["2026-09-01", "2026-09-02", "2026-09-03"]);
}

fn dhan_run(
    unreadable: &str,
) -> Result<crate::backtest::input::RunSummary, crate::backtest::input::RunError> {
    let held = with_an_empty_wednesday();
    let dhan = tempfile::tempdir().unwrap();
    std::fs::write(
        dhan.path().join(format!("{unreadable}.csv.zst")),
        b"not a zstd frame",
    )
    .unwrap();
    let bench = OhlcBench::new();
    let document = read_only(&put_credit());
    let run = crate::backtest::candle::CandleRun {
        dhan: Some(dhan.path()),
        ..candles(held.path(), PathOrder::Adverse)
    };
    bench.run(&document, ohlc_fields(MONDAY, FRIDAY), &run).1
}

#[test]
fn an_unreadable_dhan_file_refuses_a_run_only_on_a_day_it_walks() {
    assert!(dhan_run("2026-07-29").unwrap().days_traded > 0);
    let error = dhan_run("2026-07-30").unwrap_err().to_string();
    assert!(error.starts_with("Dhan's tick sizes: "), "{error}");
}
