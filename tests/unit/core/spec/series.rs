use super::*;
use crate::spec::support::edited;

fn example() -> Document {
    edited(|_| {}).document.unwrap()
}

#[test]
fn example_a_reads_seconds_and_the_seven_columns_a_fill_needs() {
    assert_eq!(series(&example()), BTreeSet::from([Series::Seconds]));
    assert_eq!(columns(&example()), BTreeSet::from(FILL_COLUMNS));
    assert!(columns(&example()).contains(&ChainColumn::Oi));
    assert!(columns(&example()).contains(&ChainColumn::Volume));
    assert_eq!(columns(&example()).len() * 2, 14);
}

#[test]
fn a_run_s_timeframe_fits_its_mode() {
    let document = example();
    assert_eq!(check_run(&document, DataMode::PerSecond, None), []);
    let set = check_run(&document, DataMode::PerSecond, Some(BarTimeframe::M5));
    assert_eq!(set.len(), 1);
    assert_eq!(set[0].code, "E_BAR_TIMEFRAME");
    assert_eq!(set[0].path, "/bar_timeframe");
    for mode in [DataMode::Ohlc, DataMode::Hybrid] {
        let missing = check_run(&document, mode, None);
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].code, "E_BAR_TIMEFRAME");
        assert_eq!(check_run(&document, mode, Some(BarTimeframe::M1)), []);
    }
}

#[test]
fn bars_in_an_ohlc_run_and_candles_in_a_per_second_run_are_e_series_for_mode() {
    let read = BTreeSet::from([
        Series::Seconds,
        Series::Bars(BarTimeframe::M5),
        Series::Candles(BarTimeframe::M15),
    ]);
    let ohlc = check_series(&read, DataMode::Ohlc);
    assert_eq!(ohlc.len(), 1);
    assert_eq!(ohlc[0].code, "E_SERIES_FOR_MODE");
    assert_eq!(
        ohlc[0].message,
        "bar(…, \"5m\") reads derived bars, which an ohlc run has not"
    );
    let seconds = check_series(&read, DataMode::PerSecond);
    assert_eq!(seconds.len(), 1);
    assert!(seconds[0].message.starts_with("candles(…, \"15m\")"));
    assert_eq!(check_series(&read, DataMode::Hybrid), []);
}

#[test]
fn modes_and_timeframes_have_the_run_s_names() {
    for mode in DataMode::ALL {
        assert_eq!(DataMode::from_name(mode.name()), Some(mode));
    }
    let names: Vec<&str> = BarTimeframe::ALL.iter().map(|t| t.name()).collect();
    assert_eq!(names, ["1m", "3m", "5m", "10m", "15m", "30m", "60m", "1d"]);
    assert_eq!(BarTimeframe::from_name("2m"), None);
    assert_eq!(DataMode::from_name("ticks"), None);
}

#[test]
fn a_stock_s_option_leg_runs_on_candles_alone() {
    let stock =
        edited(|doc| doc["underlying"] = serde_json::json!({ "type": "stock", "symbol": "INFY" }));
    let document = stock.document.unwrap();
    let per_second: Vec<(String, String)> = check_run(&document, DataMode::PerSecond, None)
        .into_iter()
        .map(|issue| (issue.code.to_string(), issue.path))
        .collect();
    let instrument = |at: usize| {
        (
            "E_STOCK_OPTION".to_string(),
            format!("/legs/{at}/instrument"),
        )
    };
    assert_eq!(per_second, [instrument(0), instrument(1)]);
    let on_candles = check_run(&document, DataMode::Ohlc, Some(BarTimeframe::M1));
    assert!(
        on_candles
            .iter()
            .all(|issue| issue.code != "E_STOCK_OPTION")
    );
}

fn of_a_stock(filters: serde_json::Value) -> Document {
    let read = edited(|doc| {
        doc["underlying"] = serde_json::json!({ "type": "stock", "symbol": "M&M" });
        doc["legs"].as_array_mut().unwrap().truncate(1);
        let leg = &mut doc["legs"][0];
        leg["instrument"] = serde_json::json!({ "type": "future", "slot": "current" });
        leg["strike"] = serde_json::Value::Null;
        for (key, value) in filters.as_object().unwrap() {
            doc["filters"][key] = value.clone();
        }
    });
    read.document.unwrap()
}

#[test]
fn a_stock_s_regime_filter_is_refused_per_second_and_its_vix_and_dte_filters_are_taken() {
    let run = |filters| check_run(&of_a_stock(filters), DataMode::PerSecond, None);
    for regime in ["vix_bucket", "realised_vol_tercile", "trend"] {
        let label = if regime == "trend" { "up" } else { "low" };
        let issues = run(serde_json::json!({ "regimes": { regime: [label] } }));
        let told: Vec<(&str, &str, &str)> = issues
            .iter()
            .map(|issue| (issue.code, issue.path.as_str(), issue.message.as_str()))
            .collect();
        let why =
            "regimes read the archive's daily table, which holds an index's days and no stock's";
        assert_eq!(told, [("E_SERIES_FOR_MODE", "/filters/regimes", why)]);
    }
    for taken in [
        serde_json::json!({ "regimes": null }),
        serde_json::json!({ "regimes": {} }),
        serde_json::json!({ "vix": { "op": "above", "value_x100": 1200, "at": "day_open" } }),
        serde_json::json!({ "dte": [0, 1], "weekdays": ["mon"] }),
    ] {
        assert_eq!(run(taken.clone()), [], "{taken}");
    }
    let index = edited(|doc| doc["filters"]["regimes"] = serde_json::json!({ "trend": ["up"] }));
    let index = index.document.unwrap();
    assert_eq!(check_run(&index, DataMode::PerSecond, None), []);
}
