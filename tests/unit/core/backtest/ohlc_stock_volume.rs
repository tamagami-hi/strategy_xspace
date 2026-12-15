use crate::backtest::ohlc_stock_support::{
    DAY, ENTRY_MS, EXIT_MS, equity, fills_of, option, run_document, run_document_in, sids,
    stock_bench,
};
use crate::backtest::ohlc_support::{SLIPPAGE, ohlc_fields, on_a_stock};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::Side;
use crate::results::table::read_table;
use serde_json::{Value, json};
use std::path::Path;
use tempfile::TempDir;

type Seen = Vec<(u16, Side, i64, i64, i64)>;

const MINUTE_VWAP: &str = "VWAP worked from minute candles: each minute's close weighed by its traded volume, the first minute with a price by none, seen from its closing frame";

fn exiting(legs: Value, condition: &str) -> (Seen, Vec<String>) {
    exiting_on("M&M", legs, condition)
}

fn exiting_on(symbol: &str, legs: Value, condition: &str) -> (Seen, Vec<String>) {
    let mut document = on_a_stock(symbol, legs);
    document["exit_conditions"] = json!([{ "exit": "all", "expr": condition }]);
    document["timing"]["exit_time"] = json!("09:18:00");
    document["timing"]["no_reentry_after"] = json!("09:18:00");
    let bench = stock_bench();
    let fields = ohlc_fields(DAY, DAY);
    let (folder, result) = run_document(&bench, (symbol, document), fields, SLIPPAGE);
    let labels = result.unwrap().metrics.labels;
    (fills_of(&folder), labels)
}

#[test]
fn a_stock_s_equity_exits_on_its_vwap_from_its_minute_volume() {
    let (fills, labels) = exiting(json!([equity()]), r#"spot < vwap(bar(spot, "1m"))"#);
    assert_eq!(
        fills,
        [
            (0, Side::Buy, ENTRY_MS, 320_100 + 50, 1),
            (0, Side::Sell, ENTRY_MS + 75_000, 320_140 - 50, 1)
        ]
    );
    assert!(labels.contains(&MINUTE_VWAP.to_string()), "{labels:?}");
}

fn entering(condition: &str) -> Seen {
    let mut document = on_a_stock("M&M", json!([equity()]));
    document["timing"]["entry"] = json!({ "between": ["09:15:00", "09:16:45"] });
    document["entry"] = json!({ "type": "condition", "expr": condition, "max_entries": 1 });
    let bench = stock_bench();
    let (folder, result) = run_document(&bench, ("M&M", document), ohlc_fields(DAY, DAY), SLIPPAGE);
    result.unwrap();
    fills_of(&folder)
}

#[test]
fn a_stock_bar_s_volume_reads_its_minute_volume() {
    assert_eq!(
        entering(r#"bar(spot, "1m").volume >= 900"#),
        [
            (0, Side::Buy, ENTRY_MS, 320_100 + 50, 1),
            (0, Side::Sell, EXIT_MS, 320_200 - 50, 1)
        ]
    );
    assert!(entering(r#"bar(spot, "1m").volume > 900"#).is_empty());
}

#[test]
fn a_stock_option_strategy_s_spot_vwap_reads_its_equity_minute_volume() {
    let put = option("pe", "PE", "sell");
    let (fills, labels) = exiting_on("INFY", json!([put]), r#"spot < vwap(bar(spot, "1m"))"#);
    let exits: Vec<_> = fills.iter().map(|fill| (fill.1, fill.2)).collect();
    assert_eq!(
        exits,
        [(Side::Sell, ENTRY_MS), (Side::Buy, ENTRY_MS + 75_000)]
    );
    assert!(labels.contains(&MINUTE_VWAP.to_string()), "{labels:?}");
}

fn without_equity() -> TempDir {
    let root = tempfile::tempdir().unwrap();
    let minute = root.path().join("1MIN");
    std::fs::create_dir(&minute).unwrap();
    for segment in ["CHAIN", "FNO", "FUTURES"] {
        std::os::unix::fs::symlink(sids().join("1MIN").join(segment), minute.join(segment))
            .unwrap();
    }
    root
}

fn put_exiting_in(root: &Path, condition: &str) -> (Seen, Vec<Event>) {
    let mut document = on_a_stock("INFY", json!([option("pe", "PE", "sell")]));
    document["exit_conditions"] = json!([{ "exit": "all", "expr": condition }]);
    let run = (ohlc_fields(DAY, DAY), SLIPPAGE);
    let (folder, result) = run_document_in(root, &stock_bench(), ("INFY", document), run);
    result.unwrap();
    let events = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    (fills_of(&folder), events)
}

#[test]
fn a_stock_s_spot_vwap_is_unknown_and_says_why_on_a_day_its_equity_file_lacks() {
    let (fills, events) =
        put_exiting_in(without_equity().path(), r#"spot < vwap(bar(spot, "1m"))"#);
    let exits: Vec<_> = fills.iter().map(|fill| (fill.1, fill.2)).collect();
    assert_eq!(exits, [(Side::Sell, ENTRY_MS), (Side::Buy, EXIT_MS)]);
    let unknown: Vec<_> = events
        .iter()
        .filter(|event| event.kind == "volume_unknown")
        .map(|event| event.detail.clone())
        .collect();
    assert_eq!(
        unknown,
        [json!({
            "series": "spot",
            "why": "no NSE:INFY-EQ candle in the EQUITY file of 2026-10-29, whose minute volume a stock's spot VWAP and bar volume read"
        })
        .to_string()]
    );
    let (_, held) = put_exiting_in(&sids(), r#"spot < vwap(bar(spot, "1m"))"#);
    assert!(held.iter().all(|event| event.kind != "volume_unknown"));
}
