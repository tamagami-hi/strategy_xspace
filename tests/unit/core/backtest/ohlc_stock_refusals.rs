use super::*;
use crate::backtest::ohlc_support::{candles, leg, on_a_stock, put_credit};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::candles::support::candle_fixtures;
use serde_json::{Value, json};

fn refusal(document: Value, timeframe: Option<BarTimeframe>) -> Result<(), String> {
    let root = candle_fixtures().join("SIDS");
    let candles = candles(&root, PathOrder::Adverse);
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

fn put() -> Value {
    let strike = json!({ "type": "strike_type", "selection": "ATM" });
    leg(
        "pe",
        json!({ "type": "option", "side": "PE" }),
        "sell",
        strike,
    )
}

#[test]
fn a_stock_s_future_equity_and_option_legs_on_one_minute_candles_are_taken() {
    let document = on_a_stock("INFY", json!([future(), equity(), put()]));
    assert_eq!(refusal(document, Some(BarTimeframe::M1)), Ok(()));
}

#[test]
fn a_stock_option_held_past_its_day_is_taken_as_an_index_option_is() {
    let mut document = on_a_stock("INFY", json!([put()]));
    document["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:20:00" });
    document["timing"]["exit_time"] = Value::Null;
    assert_eq!(refusal(document, Some(BarTimeframe::M1)), Ok(()));
}

#[test]
fn a_bse_stock_s_option_leg_is_refused_naming_src_12_and_its_future_runs() {
    let root = tempfile::tempdir().unwrap();
    let futures = root.path().join("1MIN/FUTURES/BSE");
    std::fs::create_dir_all(&futures).unwrap();
    let held = candle_fixtures().join("SIDS/1MIN/FUTURES/BSE/INFY");
    std::os::unix::fs::symlink(held, futures.join("INFY")).unwrap();
    let options = read_only(&on_a_stock("INFY", json!([put()])));
    let refused = refused_on_candle_files(root.path(), &options).unwrap();
    assert_eq!(
        refused,
        "INFY's futures and options trade on BSE, and FYERS' candles hold no option chain of a BSE stock (SRC-12): its option legs cannot run, its futures can"
    );
    let future = read_only(&on_a_stock("INFY", json!([future()])));
    assert_eq!(refused_on_candle_files(root.path(), &future), None);
    let sids = candle_fixtures().join("SIDS");
    assert_eq!(refused_on_candle_files(&sids, &options), None);
    let mm = candle_fixtures().join("SIDS/1MIN/FUTURES/BSE/INFY");
    std::os::unix::fs::symlink(mm, futures.join("M_M")).unwrap();
    let options = read_only(&on_a_stock("M&M", json!([put()])));
    let refused = refused_on_candle_files(root.path(), &options).unwrap();
    assert_eq!(
        refused,
        "M&M's futures and options trade on BSE, and FYERS' candles hold no option chain of a BSE stock (SRC-12): its option legs cannot run, its futures can"
    );
}

#[test]
fn a_stock_strategy_on_coarser_candles_is_taken_as_an_index_s_is() {
    for timeframe in [BarTimeframe::M5, BarTimeframe::M60] {
        let document = on_a_stock("INFY", json!([future(), equity(), put()]));
        assert_eq!(refusal(document, Some(timeframe)), Ok(()), "{timeframe:?}");
    }
}

#[test]
fn a_stock_strategy_reading_india_vix_is_taken() {
    let mut filtered = on_a_stock("M&M", json!([equity()]));
    filtered["filters"]["vix"] = json!({ "op": "above", "value_x100": 1500, "at": "entry" });
    assert_eq!(refusal(filtered, Some(BarTimeframe::M1)), Ok(()));
    let mut condition = on_a_stock("M&M", json!([equity()]));
    condition["exit_conditions"] = json!([{ "exit": "all", "expr": "vix > 15" }]);
    assert_eq!(refusal(condition, Some(BarTimeframe::M5)), Ok(()));
}

#[test]
fn a_stock_strategy_reading_its_own_vwap_or_a_bar_s_volume_is_taken() {
    for condition in [
        r#"spot > vwap(bar(spot, "1m"))"#,
        r#"bar(spot, "1m").volume > 0"#,
    ] {
        let mut document = on_a_stock("M&M", json!([equity(), future()]));
        document["exit_conditions"] = json!([{ "exit": "all", "expr": condition }]);
        assert_eq!(
            refusal(document, Some(BarTimeframe::M1)),
            Ok(()),
            "{condition}"
        );
    }
}

#[test]
fn a_straddle_vwap_on_a_stock_strategy_with_no_option_leg_is_refused_naming_why() {
    let mut document = on_a_stock("M&M", json!([equity()]));
    document["exit_conditions"] =
        json!([{ "exit": "all", "expr": "spot > straddle_vwap(\"atm\")" }]);
    let refused = refusal(document, Some(BarTimeframe::M1)).unwrap_err();
    assert_eq!(
        refused,
        "a straddle VWAP is worked from an option chain's candles, which a stock strategy (M&M) on its equity and futures does not read"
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
