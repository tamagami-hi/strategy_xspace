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
