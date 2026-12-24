use crate::backtest::ohlc_stock_support::{
    DAY, ENTRY_MS, EXIT_MS, equity, fills_of, future, option, run_document, stock_bench,
};
use crate::backtest::ohlc_support::{SLIPPAGE, leg, ohlc_fields, on_a_stock};
use crate::results::candles::{CANDLE_FILLS_FILE, CandleFills};
use crate::results::fills::Side;
use crate::results::json::read_json;
use serde_json::{Value, json};
use tempfile::TempDir;

type Seen = (u16, Side, i64, i64, i64);

const FALLEN_MS: i64 = ENTRY_MS + 15_000;
const RISEN_MS: i64 = ENTRY_MS + 30_000;
const HELD: &str = "spot crosses_above 3201.2";
const LOST: &str = "spot crosses_above 3202";

fn entering(symbol: &str, legs: Value, condition: &str) -> TempDir {
    entering_from("09:16:00", symbol, legs, condition)
}

fn entering_from(start: &str, symbol: &str, legs: Value, condition: &str) -> TempDir {
    let mut document = on_a_stock(symbol, legs);
    document["timing"]["entry"] = json!({ "between": [start, "09:16:45"] });
    document["entry"] = json!({ "type": "condition", "expr": condition, "max_entries": 1 });
    ran(symbol, document)
}

fn ran(symbol: &str, document: Value) -> TempDir {
    let fields = ohlc_fields(DAY, DAY);
    let (folder, result) = run_document(&stock_bench(), (symbol, document), fields, SLIPPAGE);
    result.unwrap();
    folder
}

fn entries(folder: &TempDir) -> Vec<Seen> {
    let mut fills = fills_of(folder);
    fills.retain(|fill| fill.2 != EXIT_MS);
    fills
}

fn sold_future() -> Value {
    leg(
        "fut",
        json!({ "type": "future", "slot": "current" }),
        "sell",
        Value::Null,
    )
}

#[test]
fn a_stock_s_equity_enters_where_its_condition_became_true_between_two_frames() {
    let held = entering("M&M", json!([equity()]), HELD);
    assert_eq!(entries(&held), [(0, Side::Buy, RISEN_MS, 320_120 + 50, 1)]);
    let lost = entering("M&M", json!([equity()]), LOST);
    assert_eq!(entries(&lost), [(0, Side::Buy, RISEN_MS, 320_200 + 50, 1)]);
    let stored: CandleFills = read_json(&lost.path().join(CANDLE_FILLS_FILE)).unwrap();
    let fraction = stored.fills[0].between.map(|at| at.fraction).unwrap();
    assert!((fraction - 0.8).abs() < 1e-9, "{fraction}");
}

#[test]
fn a_stock_s_future_enters_beside_its_equity_at_its_own_price_at_that_moment() {
    let equity_bought = (1, Side::Buy, RISEN_MS, 320_200 + 50, 1);
    let bought = (0, Side::Buy, RISEN_MS, 321_200 + 50, 200);
    let sold = (0, Side::Sell, RISEN_MS, 321_050 - 50, 200);
    for (leg, filled) in [(future(), bought), (sold_future(), sold)] {
        let folder = entering("M&M", json!([leg, equity()]), LOST);
        assert_eq!(entries(&folder), [filled, equity_bought]);
    }
}

#[test]
fn an_entry_the_walk_cannot_place_still_waits_for_the_next_frame() {
    let already = entering_from("09:15:00", "M&M", json!([equity()]), "spot > 3198");
    assert_eq!(
        entries(&already),
        [(0, Side::Buy, ENTRY_MS - 45_000, 320_150 + 50, 1)]
    );
    let opened = entering("M&M", json!([equity()]), "spot > 3200.9");
    assert_eq!(
        entries(&opened),
        [(0, Side::Buy, RISEN_MS, 320_090 + 50, 1)]
    );
}

#[test]
fn a_stock_s_conditional_exit_fills_where_its_condition_became_true() {
    let mut document = on_a_stock("M&M", json!([equity()]));
    document["exit_conditions"] = json!([{ "exit": "all", "expr": "spot crosses_below 3200.5" }]);
    let folder = ran("M&M", document);
    assert_eq!(
        fills_of(&folder),
        [
            (0, Side::Buy, ENTRY_MS, 320_100 + 50, 1),
            (0, Side::Sell, FALLEN_MS, 320_050 - 50, 1)
        ]
    );
}

#[test]
fn a_stock_option_s_entry_at_a_crossing_is_as_it_was() {
    let folder = entering(
        "INFY",
        json!([option("pe", "PE", "buy")]),
        "spot crosses_above 1502",
    );
    assert_eq!(
        entries(&folder),
        [(0, Side::Buy, RISEN_MS, 2_090 + 50, 400)]
    );
}
