use crate::backtest::ohlc_stock_support::{
    DAY, ENTRY_MS, EXIT_MS, equity, fills_of, run_document, stock_bench,
};
use crate::backtest::ohlc_support::{SLIPPAGE, ohlc_fields, on_a_stock};
use crate::results::fills::Side;
use serde_json::{Value, json};

type Seen = Vec<(u16, Side, i64, i64, i64)>;

const MINUTE_VWAP: &str = "VWAP worked from minute candles: each minute's close weighed by its traded volume, seen from its closing frame";

fn exiting(legs: Value, condition: &str) -> (Seen, Vec<String>) {
    let mut document = on_a_stock("M&M", legs);
    document["exit_conditions"] = json!([{ "exit": "all", "expr": condition }]);
    let bench = stock_bench();
    let (folder, result) = run_document(&bench, ("M&M", document), ohlc_fields(DAY, DAY), SLIPPAGE);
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
            (0, Side::Sell, ENTRY_MS + 15_000, 320_040 - 50, 1)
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
