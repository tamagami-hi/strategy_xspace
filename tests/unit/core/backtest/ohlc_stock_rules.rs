use super::{breaking, fills, ran_in, range};
use crate::backtest::ohlc_stock_support::{ENTRY_MS, equity, future, option, sids};
use crate::backtest::ohlc_support::on_a_stock;
use crate::results::fills::FillReason;
use serde_json::{Value, json};

fn legs() -> [Value; 3] {
    [option("pe", "PE", "sell"), future(), equity()]
}

fn read_alike(json: impl Fn(Value) -> Value) -> Vec<(i64, FillReason)> {
    let mut seen = legs().map(|leg| {
        let (folder, result) = ran_in(&sids(), "M&M", json(leg));
        result.unwrap();
        let fills = fills(&folder).into_iter();
        fills
            .map(|fill| ((fill.ts - ENTRY_MS) / 1_000, fill.reason))
            .collect::<Vec<_>>()
    });
    assert_eq!(seen[0], seen[1]);
    assert_eq!(seen[1], seen[2]);
    std::mem::take(&mut seen[0])
}

fn until_the_end(leg: Value) -> Value {
    let mut json = on_a_stock("M&M", json!([leg]));
    json["timing"]["exit_time"] = json!("09:17:30");
    json["timing"]["no_reentry_after"] = json!("09:17:30");
    json
}

#[test]
fn an_option_a_future_and_an_equity_leg_enter_alike_on_their_stock_s_spot() {
    for (expr, entered) in [
        ("spot > 3201", -30),
        ("spot crosses_above 3202", 30),
        ("ema(spot, 2) > 0", -30),
        ("highest(spot, 30s) > 0", -30),
        ("opening_range(spot, 09:15:00, 09:15:45).high > 0", -15),
        ("bar(spot, \"1m\").close > 0", 0),
        ("vwap(bar(spot, \"1m\")) > 0", 60),
    ] {
        let seen = read_alike(|leg| {
            let mut json = until_the_end(leg);
            json["timing"]["entry"] = json!({ "between": ["09:15:00", "09:17:15"] });
            json["entry"] = json!({ "type": "condition", "expr": expr, "max_entries": 1 });
            json
        });
        assert_eq!(seen[0], (entered, FillReason::Entry), "{expr}");
    }
}

#[test]
fn an_option_a_future_and_an_equity_leg_leave_alike_on_their_stock_s_spot() {
    let risked = |risk: Value| {
        read_alike(|mut leg| {
            for (level, value) in risk.as_object().unwrap() {
                leg["risk"][level] = value.clone();
            }
            until_the_end(leg)
        })[1]
    };
    let of = |paise: i64| json!({ "type": "underlying", "value_paise": paise });
    assert_eq!(
        risked(json!({ "stop_loss": of(100) })),
        (15, FillReason::StopLoss)
    );
    assert_eq!(
        risked(json!({ "target": of(100) })),
        (30, FillReason::Target)
    );
    let trail = json!({ "stop_loss": of(120), "trailing": { "x": of(50), "y": of(50) } });
    assert_eq!(risked(trail), (75, FillReason::Trail));
    let seen = read_alike(|leg| {
        let mut json = until_the_end(leg);
        json["exit_conditions"] = json!([{ "exit": "all", "expr": "spot crosses_below 3200.5" }]);
        json
    });
    assert_eq!(seen[1].1, FillReason::Signal);
}

#[test]
fn what_a_stock_s_strategy_cannot_read_on_candles_is_refused_for_every_kind_of_leg() {
    for leg in legs() {
        let mut daily = until_the_end(leg.clone());
        daily["timing"]["entry"] = json!({ "between": ["09:15:00", "09:17:15"] });
        daily["entry"] =
            json!({ "type": "condition", "expr": "bar(spot, \"1d\").close > 0", "max_entries": 1 });
        let mut pivot = daily.clone();
        pivot["entry"]["expr"] = json!("pivot(spot, \"classic\").p > 0");
        let mut regime = until_the_end(leg.clone());
        regime["filters"]["regimes"] = json!({ "trend": ["up"] });
        let entry = range(|entry| {
            entry["kind"] = json!("btst");
            entry["on_high"] = json!({ "open": [leg["id"]] });
        });
        let before = breaking("M&M", json!([leg]), entry);
        for (json, why) in [
            (daily, "E_SERIES_FOR_MODE at /entry/expr"),
            (pivot, "an earlier day's value on candles"),
            (regime, "E_SERIES_FOR_MODE at /filters/regimes"),
            (before, "a breakout over earlier days' range on candles"),
        ] {
            let refused = ran_in(&sids(), "M&M", json).1.unwrap_err().to_string();
            assert!(refused.contains(why), "{refused}");
        }
    }
}
