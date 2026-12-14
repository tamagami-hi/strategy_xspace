use crate::backtest::ohlc_stock_support::{
    DAY, ENTRY_MS, EXIT_MS, equity, fills_of, option, run_document_in, sids, stock_bench,
};
use crate::backtest::ohlc_support::{SLIPPAGE, ohlc_fields, on_a_stock};
use crate::candles::support::ohlc;
use crate::results::daily::{DAILY_FILE, DailyRow};
use crate::results::fills::Side;
use crate::results::table::read_table;
use serde_json::{Value, json};
use std::path::Path;
use tempfile::TempDir;

type Seen = Vec<(u16, Side, i64, i64, i64)>;

fn with_india_vix() -> TempDir {
    let root = tempfile::tempdir().unwrap();
    let minute = root.path().join("1MIN");
    std::fs::create_dir(&minute).unwrap();
    for segment in ["CHAIN", "EQUITY", "FNO", "FUTURES"] {
        std::os::unix::fs::symlink(sids().join("1MIN").join(segment), minute.join(segment))
            .unwrap();
    }
    std::os::unix::fs::symlink(ohlc().join("1MIN/INDEX"), minute.join("INDEX")).unwrap();
    root
}

fn run(root: &Path, document: Value) -> (Seen, Vec<DailyRow>) {
    let bench = stock_bench();
    let run = (ohlc_fields(DAY, DAY), SLIPPAGE);
    let (folder, result) = run_document_in(root, &bench, ("M&M", document), run);
    result.unwrap();
    let daily = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    (fills_of(&folder), daily)
}

fn vix_of(daily: &[DailyRow]) -> Vec<(Option<i64>, Option<i64>, Option<i64>)> {
    daily
        .iter()
        .map(|day| (day.vix_open, day.vix_entry, day.vix_close))
        .collect()
}

fn filtered() -> Value {
    let mut document = on_a_stock("M&M", json!([equity()]));
    document["filters"]["vix"] = json!({ "op": "above", "value_x100": 1500, "at": "entry" });
    document
}

#[test]
fn a_stock_strategy_s_days_read_india_vix_from_its_own_minute_candles() {
    let root = with_india_vix();
    let (fills, daily) = run(root.path(), filtered());
    assert_eq!(
        fills,
        [
            (0, Side::Buy, ENTRY_MS, 320_100 + 50, 1),
            (0, Side::Sell, EXIT_MS, 320_200 - 50, 1)
        ]
    );
    assert_eq!(vix_of(&daily), [(Some(1_250), Some(1_290), Some(1_300))]);
}

#[test]
fn a_stock_strategy_on_a_day_without_india_vix_s_file_reads_vix_as_unknown() {
    let (_, daily) = run(&sids(), filtered());
    assert_eq!(vix_of(&daily), [(None, None, None)]);
}

fn entering(root: &Path, condition: &str) -> Seen {
    let mut document = on_a_stock("M&M", json!([equity()]));
    document["timing"]["entry"] = json!({ "between": ["09:15:00", "09:16:45"] });
    document["entry"] = json!({ "type": "condition", "expr": condition, "max_entries": 1 });
    run(root, document).0
}

#[test]
fn a_stock_strategy_s_condition_reads_india_vix_and_unknown_without_its_file() {
    let fills = entering(with_india_vix().path(), "vix > 0");
    assert_eq!(
        fills.first().map(|fill| (fill.1, fill.2)),
        Some((Side::Buy, ENTRY_MS - 45_000))
    );
    assert!(entering(&sids(), "vix > 0").is_empty());
}

#[test]
fn a_stock_option_strategy_reads_india_vix_from_its_own_minute_file_not_its_chain_s() {
    let mut document = on_a_stock("INFY", json!([option("pe", "PE", "sell")]));
    document["filters"]["vix"] = json!({ "op": "above", "value_x100": 1_100, "at": "entry" });
    let read = |root: &Path| {
        let bench = stock_bench();
        let run = (ohlc_fields(DAY, DAY), SLIPPAGE);
        let (folder, result) = run_document_in(root, &bench, ("INFY", document.clone()), run);
        result.unwrap();
        vix_of(&read_table(&folder.path().join(DAILY_FILE)).unwrap())
    };
    assert_eq!(
        read(with_india_vix().path()),
        [(Some(1_250), Some(1_290), Some(1_300))]
    );
    assert_eq!(read(&sids()), [(None, None, None)]);
}

#[test]
fn a_stock_strategy_s_vix_filter_naming_an_index_reads_india_vix_s_own_minute_file() {
    let mut document = filtered();
    document["filters"]["vix"]["origin"] = json!("BANKNIFTY");
    let (_, daily) = run(with_india_vix().path(), document);
    assert_eq!(vix_of(&daily), [(Some(1_250), Some(1_290), Some(1_300))]);
}
