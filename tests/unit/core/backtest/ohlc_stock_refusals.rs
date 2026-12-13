use super::*;
use crate::backtest::ohlc_support::{candles, leg, on_a_stock, put_credit};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::candles::support::candle_fixtures;
use serde_json::{Value, json};

fn refusal(document: Value, timeframe: Option<BarTimeframe>) -> Result<(), String> {
    let root = candle_fixtures().join("SIDS");
    let candles = candles(&root, PathOrder::Colour);
    refuse_document(&read_only(&document), &candles, timeframe).map_err(|error| match error {
        RunError::Unsupported(message) => message,
        other => panic!("not refused as unsupported: {other}"),
    })
}

fn future() -> Value {
    leg(
        "fut",
        json!({ "type": "future", "slot": "current" }),
        "buy",
        Value::Null,
    )
}

fn equity() -> Value {
    leg("eq", json!({ "type": "equity" }), "buy", Value::Null)
}

#[test]
fn a_stock_s_future_and_equity_legs_on_one_minute_candles_are_taken() {
    let document = on_a_stock("M&M", json!([future(), equity()]));
    assert_eq!(refusal(document, Some(BarTimeframe::M1)), Ok(()));
}

#[test]
fn a_stock_strategy_on_coarser_candles_is_refused_naming_its_timeframe() {
    let document = on_a_stock("M&M", json!([future()]));
    let refused = refusal(document, Some(BarTimeframe::M5)).unwrap_err();
    assert_eq!(
        refused,
        "a stock strategy (M&M) on candles reads 1m candles; bar_timeframe 5m builds its bars from an index's chain only"
    );
}

#[test]
fn a_stock_strategy_reading_india_vix_is_refused_naming_why() {
    let mut document = on_a_stock("M&M", json!([equity()]));
    document["filters"]["vix"] = json!({ "op": "above", "value_x100": 1500, "at": "entry" });
    let refused = refusal(document, Some(BarTimeframe::M1)).unwrap_err();
    assert!(
        refused.starts_with("India VIX is read from an option chain's candles"),
        "{refused}"
    );
}

#[test]
fn a_stock_strategy_reading_a_vwap_is_refused_naming_why() {
    let mut document = on_a_stock("M&M", json!([equity()]));
    document["exit_conditions"] =
        json!([{ "exit": "all", "expr": "spot > straddle_vwap(\"atm\")" }]);
    let refused = refusal(document, Some(BarTimeframe::M1)).unwrap_err();
    assert_eq!(
        refused,
        "a VWAP on a stock strategy (M&M) on candles waits on C1's later tasks"
    );
}

#[test]
fn an_index_s_future_leg_on_candles_stays_refused() {
    let mut document = put_credit();
    document["legs"] = json!([future()]);
    let refused = refusal(document, Some(BarTimeframe::M1)).unwrap_err();
    assert_eq!(
        refused,
        "an index's future leg on candles waits on C1's later tasks"
    );
}
