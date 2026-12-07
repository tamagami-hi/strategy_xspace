use crate::backtest::support::edited;
use crate::spec::document::Document;
use crate::spec::series::{BarTimeframe, DataMode, check_run};
use serde_json::{Value, json};

const NO_QUOTE: &str = "an ohlc run's candles carry no quote";
const GREEK: &str = "an ohlc run works out no option IV or Greek but atm_iv";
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
            edited(|doc| {
                doc["legs"][1]["strike"] = json!({ "type": "closest_delta", "target": 0.25 });
            }),
            row("/legs/1/strike", GREEK),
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
fn a_straddle_atm_iv_and_spike_document_passes_an_ohlc_run_whole() {
    let entry = r#"straddle("atm") > 1 and atm_iv > 0.1 and spike("atm_iv", 1m, 10, 5m).up > 2"#;
    let document = edited(on_condition(entry, "last_when(spot > 1, 1, 15s) > 0"));
    assert_eq!(
        check_run(&document, DataMode::Ohlc, Some(BarTimeframe::M1)),
        []
    );
}
