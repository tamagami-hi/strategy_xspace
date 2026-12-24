use crate::archive::source::opens::take;
use crate::backtest::input::RunSummary;
use crate::backtest::ohlc_stock_support::{
    DAY, ENTRY_MS, EXIT_MS, equity, fills_of, future, run_document_in, sids, stock_bench,
};
use crate::backtest::ohlc_support::{SLIPPAGE, ohlc_fields, on_a_stock};
use crate::candles::support::copied;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::Side;
use crate::results::table::read_table;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use tempfile::TempDir;

const FALLEN_MS: i64 = ENTRY_MS + 15_000;
const RISEN_MS: i64 = ENTRY_MS + 30_000;
const EQUITY: &str = "1MIN/EQUITY/NSE/2026/2026-10-29.bin.zst";
const CROSSED: &str = "spot crosses_above 3202";

fn entering(legs: Value, condition: &str) -> Value {
    let mut document = on_a_stock("M&M", legs);
    document["timing"]["entry"] = json!({ "between": ["09:15:00", "09:16:45"] });
    document["entry"] = json!({ "type": "condition", "expr": condition, "max_entries": 1 });
    document
}

fn ran_in(root: &Path, document: Value) -> (TempDir, RunSummary) {
    let fields = (ohlc_fields(DAY, DAY), SLIPPAGE);
    let (folder, result) = run_document_in(root, &stock_bench(), ("M&M", document), fields);
    (folder, result.unwrap())
}

fn ran(document: Value) -> TempDir {
    ran_in(&sids(), document).0
}

fn unknowns(folder: &TempDir) -> Vec<String> {
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let unknown = events
        .into_iter()
        .filter(|event| event.kind == "spot_unknown");
    unknown.map(|event| event.detail).collect()
}

#[test]
fn a_future_alone_enters_where_its_stock_s_cash_price_crossed() {
    let folder = ran(entering(json!([future()]), CROSSED));
    assert_eq!(
        fills_of(&folder),
        [
            (0, Side::Buy, RISEN_MS, 321_200 + 50, 200),
            (0, Side::Sell, EXIT_MS, 321_200 - 50, 200)
        ]
    );
    assert!(unknowns(&folder).is_empty());
}

#[test]
fn a_future_alone_leaves_where_its_stock_s_cash_price_crossed() {
    let mut document = on_a_stock("M&M", json!([future()]));
    document["exit_conditions"] = json!([{ "exit": "all", "expr": "spot crosses_below 3200.5" }]);
    assert_eq!(
        fills_of(&ran(document)),
        [
            (0, Side::Buy, ENTRY_MS, 321_100 + 50, 200),
            (0, Side::Sell, FALLEN_MS, 321_050 - 50, 200)
        ]
    );
}

#[test]
fn a_future_alone_reads_every_series_on_spot_as_it_does_beside_an_equity_leg() {
    for condition in [
        "spot > 3198",
        "ema(spot, 4) > 3200.5",
        "spot > highest(spot[1], 45s)",
        r#"bar(spot, "1m").close > 3200"#,
        r#"spot > sma(bar(spot, "1m").close, 1) + 1"#,
        r#"bar(spot, "1m").volume >= 900"#,
    ] {
        let alone = fills_of(&ran(entering(json!([future()]), condition)));
        let mut beside = fills_of(&ran(entering(json!([future(), equity()]), condition)));
        beside.retain(|fill| fill.0 == 0);
        assert!(!alone.is_empty(), "{condition}");
        assert_eq!(alone, beside, "{condition}");
    }
}

#[test]
fn a_future_alone_leaves_on_its_stock_s_vwap_as_it_does_beside_an_equity_leg() {
    let exiting = |legs: Value| {
        let mut document = on_a_stock("M&M", legs);
        document["exit_conditions"] =
            json!([{ "exit": "all", "expr": r#"spot < vwap(bar(spot, "1m"))"# }]);
        document["timing"]["exit_time"] = json!("09:18:00");
        document["timing"]["no_reentry_after"] = json!("09:18:00");
        let mut fills = fills_of(&ran(document));
        fills.retain(|fill| fill.0 == 0);
        fills
    };
    let alone = exiting(json!([future()]));
    assert_eq!(alone[1].2, ENTRY_MS + 75_000, "{alone:?}");
    assert_eq!(alone, exiting(json!([future(), equity()])));
}

#[test]
fn a_future_alone_breaks_out_of_its_stock_s_range() {
    let mut document = on_a_stock("M&M", json!([future()]));
    document["timing"]["entry"] = json!({ "between": ["09:16:00", "09:16:45"] });
    document["entry"] = json!({
        "type": "range_breakout", "kind": "intraday", "source": "spot",
        "range_start": "09:15:00", "range_end": "09:15:45",
        "breakout": "high", "buffer": { "type": "points", "value_paise": 10 },
        "on_high": { "open": ["fut"] }, "on_low": { "open": [] },
        "stop_loss_at_range": null, "check_on": { "type": "ltp" }
    });
    let fills = fills_of(&ran(document));
    assert_eq!(
        fills[0],
        (0, Side::Buy, ENTRY_MS, 321_100 + 50, 200),
        "{fills:?}"
    );
}

#[test]
fn a_day_with_no_cash_candle_leaves_spot_unknown_and_names_it_once() {
    let held = copied(&sids());
    fs::remove_file(held.path().join(EQUITY)).unwrap();
    let (folder, summary) = ran_in(held.path(), entering(json!([future()]), "spot > 100"));
    assert!(fills_of(&folder).is_empty());
    assert!(summary.left_out.is_empty(), "{:?}", summary.left_out);
    let said = unknowns(&folder);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("no NSE:M&M-EQ candle in the EQUITY file of 2026-10-29"),
        "{}",
        said[0]
    );
}

#[test]
fn a_refused_equity_file_leaves_spot_unknown_naming_the_refusal_and_the_future_still_walks() {
    let held = copied(&sids());
    let other = sids().join("1MIN/FUTURES/NSE/M_M/2026/2026-10-29.bin.zst");
    fs::copy(other, held.path().join(EQUITY)).unwrap();
    let mut document = on_a_stock("M&M", json!([future()]));
    document["exit_conditions"] = json!([{ "exit": "all", "expr": "spot < 100" }]);
    let (folder, _) = ran_in(held.path(), document);
    assert_eq!(fills_of(&folder).len(), 2);
    let said = unknowns(&folder);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("is refused"), "{}", said[0]);
}

#[test]
fn a_future_whose_document_reads_no_spot_opens_no_equity_file() {
    let held = copied(&sids());
    let root = held.path();
    let opened = |condition: &str| {
        take(root);
        let (folder, _) = ran_in(root, entering(json!([future()]), condition));
        let read = take(root);
        let cash = read
            .iter()
            .filter(|(path, _)| path.starts_with("1MIN/EQUITY"));
        (
            cash.map(|(_, count)| count.decodes()).sum::<u32>(),
            fills_of(&folder).len(),
        )
    };
    assert_eq!(opened("time >= 09:16:00"), (0, 2));
    assert_eq!(opened("spot > 3198"), (1, 2));
}
