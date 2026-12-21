use crate::backtest::support::edited;
use crate::spec::document::Document;
use crate::spec::series::{BarTimeframe, DataMode, check_run};
use serde_json::{Value, json};

const NO_QUOTE: &str = "an ohlc run's candles carry no quote";
const REGIMES: &str = "regimes read the archive's daily table, which an ohlc run does not open";
const FRAME: &str = "an ohlc run steps every 15 s, so a duration is a whole number of 15 s frames";

fn on_condition(entry: &str, exit: &str) -> impl FnOnce(&mut Value) {
    let (entry, exit) = (entry.to_string(), exit.to_string());
    move |doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:16:00", "15:00:00"] });
        doc["entry"] = json!({ "type": "condition", "expr": entry, "max_entries": 1 });
        doc["exit_conditions"] = json!([{ "expr": exit, "exit": "all" }]);
    }
}

fn refusals(document: &Document, mode: DataMode) -> Vec<(String, String)> {
    let timeframe = (mode != DataMode::PerSecond).then_some(BarTimeframe::M1);
    check_run(document, mode, timeframe)
        .into_iter()
        .filter(|issue| issue.code == "E_SERIES_FOR_MODE")
        .map(|issue| (issue.path, issue.message))
        .collect()
}

fn row(path: &str, message: &str) -> (String, String) {
    (path.to_string(), message.to_string())
}

fn refused_documents() -> Vec<(Document, (String, String))> {
    vec![
        (
            edited(|doc| doc["legs"][0]["risk"]["check_on"] = json!({ "type": "touch" })),
            row("/legs/0/risk/check_on", NO_QUOTE),
        ),
        (
            edited(|doc| doc["overall_risk"]["check_on"] = json!({ "type": "touch" })),
            row("/overall_risk/check_on", NO_QUOTE),
        ),
        (
            edited(|doc| doc["selection_price"] = json!("mid")),
            row("/selection_price", NO_QUOTE),
        ),
        (
            edited(|doc| doc["filters"]["regimes"] = json!({ "vix_bucket": ["low"] })),
            row("/filters/regimes", REGIMES),
        ),
        (
            edited(on_condition(
                r#"option("atm", "CE").bid > 1"#,
                "mtm < -5000",
            )),
            row("/entry/expr", &format!("at 0: {NO_QUOTE}")),
        ),
        (
            edited(on_condition("spot > 1", "spot < ago(spot, 20s)")),
            row("/exit_conditions/0/expr", &format!("at 17: {FRAME}")),
        ),
    ]
}

#[test]
fn an_ohlc_run_refuses_what_candles_cannot_back_each_at_its_path_with_its_reason() {
    for (document, wanted) in refused_documents() {
        assert_eq!(
            refusals(&document, DataMode::Ohlc),
            std::slice::from_ref(&wanted),
            "{wanted:?}"
        );
    }
}

#[test]
fn the_same_documents_run_per_second() {
    for (document, wanted) in refused_documents() {
        assert_eq!(refusals(&document, DataMode::PerSecond), [], "{wanted:?}");
    }
}

#[test]
fn a_delta_strike_rule_and_a_delta_stop_and_target_pass_an_ohlc_run() {
    let document = edited(|doc| {
        doc["legs"][0]["strike"] = json!({ "type": "delta_range", "lower": 0.2, "upper": 0.3 });
        doc["legs"][1]["strike"] = json!({ "type": "closest_delta", "target": 0.25 });
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "delta", "value": 0.4 });
        doc["legs"][1]["risk"]["target"] = json!({ "type": "delta", "value": 0.1 });
    });
    assert_eq!(refusals(&document, DataMode::Ohlc), []);
    assert_eq!(refusals(&document, DataMode::Hybrid), []);
}

#[test]
fn a_straddle_atm_iv_and_spike_document_passes_an_ohlc_run_whole() {
    let entry = r#"straddle("atm") > 1 and atm_iv > 0.1 and spike("atm_iv", 1m, 10, 5m).up > 2"#;
    let document = edited(on_condition(entry, "last_when(spot > 1, 1, 15s) > 0"));
    assert_eq!(
        check_run(&document, DataMode::Ohlc, Some(BarTimeframe::M1)),
        []
    );
}

fn at(document: &Document, timeframe: BarTimeframe) -> Vec<(String, String)> {
    check_run(document, DataMode::Ohlc, Some(timeframe))
        .into_iter()
        .map(|issue| (issue.path, issue.message))
        .collect()
}

#[test]
fn a_bar_at_a_whole_number_of_the_runs_bars_passes_an_ohlc_run_and_another_is_refused_naming_why() {
    let five = edited(on_condition(
        r#"bar(spot, "5m").close > 1"#,
        r#"vwap(bar(option("strike:25000", "CE"), "10m")) > 1"#,
    ));
    for timeframe in [BarTimeframe::M1, BarTimeframe::M5] {
        assert_eq!(at(&five, timeframe), [], "{timeframe:?}");
    }
    let refused = |by: &str, run: &str| {
        format!(
            "bar(…, \"{by}\") is not a whole number of an ohlc run's {run} bars, from which it is built"
        )
    };
    assert_eq!(
        at(&five, BarTimeframe::M3),
        [
            row("/entry/expr", &format!("at 0: {}", refused("5m", "3m"))),
            row(
                "/exit_conditions/0/expr",
                &format!("at 5: {}", refused("10m", "3m"))
            ),
        ]
    );
    let daily = edited(on_condition(
        r#"bar(option("strike:25000", "CE"), "1d").close > 1"#,
        r#"spot < bar(spot, "1d").low"#,
    ));
    assert_eq!(
        at(&daily, BarTimeframe::M1),
        [row(
            "/entry/expr",
            "at 0: bar(…, \"1d\"): on candles a daily bar is an index's spot alone (SPEC-43)"
        )]
    );
}

#[test]
fn a_check_on_a_bars_close_is_still_refused_on_candles() {
    let document = edited(|doc| {
        doc["legs"][0]["risk"]["check_on"] = json!({ "type": "candle_close", "timeframe": "5m" })
    });
    assert_eq!(
        at(&document, BarTimeframe::M1),
        [row(
            "/data_mode",
            "bar(…, \"5m\") reads derived bars, which an ohlc run has not"
        )]
    );
}
