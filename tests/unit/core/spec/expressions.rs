use super::*;
use crate::backtest::support::edited;
use crate::spec::document::Entry;
use crate::spec::series::{DataMode, check_run};
use crate::spec::support::{codes, edited as validated};
use crate::spec::validate::semantics;
use serde_json::json;

fn with_entry(expr: &str) -> Document {
    edited(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:30:00", "14:20:00"] });
        doc["entry"] = json!({ "type": "condition", "expr": expr, "max_entries": 2 });
    })
}

fn found(document: &Document) -> Vec<(String, String)> {
    semantics(document)
        .into_iter()
        .filter(|issue| issue.code.starts_with("E_"))
        .map(|issue| (issue.code.to_string(), issue.path.clone()))
        .collect()
}

fn pair(code: &str, path: &str) -> (String, String) {
    (code.to_string(), path.to_string())
}

#[test]
fn a_sound_condition_saves_without_an_error() {
    assert_eq!(
        found(&with_entry("spot > 24987.35 and time < 11:00:00")),
        []
    );
}

#[test]
fn a_parse_error_names_the_entry_s_expr() {
    let found = found(&with_entry("spot >"));
    assert_eq!(found, [pair("E_EXPR_PARSE", "/entry/expr")]);
}

#[test]
fn a_type_error_names_the_exit_condition_it_is_in() {
    let document = edited(|doc| {
        doc["exit_conditions"] = json!([
            { "expr": "time >= 11:00:00", "exit": "all" },
            { "expr": "nothing > 1", "exit": "all" }
        ]);
    });
    assert_eq!(
        found(&document),
        [pair("E_EXPR_TYPE", "/exit_conditions/1/expr")]
    );
}

#[test]
fn a_condition_that_is_not_true_or_false_is_refused() {
    assert_eq!(
        found(&with_entry("spot + 1")),
        [pair("E_EXPR_TYPE", "/entry/expr")]
    );
}

#[test]
fn an_indicator_s_bad_input_is_its_own_code() {
    assert_eq!(
        found(&with_entry("sma(spot, 0) > 1")),
        [pair("E_INDICATOR_INPUT", "/entry/expr")]
    );
}

#[test]
fn bars_of_a_relative_strike_are_refused_and_of_an_exact_strike_are_not() {
    let relative = "bar(option(\"atm\", \"CE\"), \"5m\").close > 1";
    assert_eq!(
        found(&with_entry(relative)),
        [pair("E_EXPR_TYPE", "/entry/expr")]
    );
    let pivot = "pivot(option(\"atm+1\", \"PE\"), \"classic\").p > 1";
    assert_eq!(
        found(&with_entry(pivot)),
        [pair("E_EXPR_TYPE", "/entry/expr")]
    );
    let exact = "bar(option(\"strike:24000\", \"CE\"), \"5m\").close > 1";
    assert_eq!(found(&with_entry(exact)), []);
}

#[test]
fn a_condition_entry_needs_a_range_and_owns_the_entry() {
    let document = edited(|doc| {
        doc["entry"] = json!({ "type": "condition", "expr": "spot > 1", "max_entries": 1 });
    });
    assert_eq!(found(&document), [pair("E_ENTRY_WINDOW", "/entry")]);
    let momentum = edited(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:30:00", "14:20:00"] });
        doc["entry"] = json!({ "type": "condition", "expr": "spot > 1", "max_entries": 1 });
        doc["legs"][0]["momentum"] = json!({ "type": "pct_up", "value": 10 });
    });
    assert_eq!(found(&momentum), [pair("E_ENTRY_KIND", "/legs/0/momentum")]);
}

fn run_codes(expr: &str, mode: DataMode) -> Vec<String> {
    check_run(
        &with_entry(expr),
        mode,
        Some(crate::spec::series::BarTimeframe::M5),
    )
    .into_iter()
    .map(|issue| issue.code.to_string())
    .collect()
}

#[test]
fn a_run_refuses_the_series_its_mode_has_not() {
    let candles = "candles(spot, \"5m\").close > 1";
    let none: Vec<String> = check_run(&with_entry(candles), DataMode::PerSecond, None)
        .into_iter()
        .map(|issue| issue.code.to_string())
        .collect();
    assert_eq!(none, ["E_SERIES_FOR_MODE"]);
    assert_eq!(
        run_codes("bar(spot, \"3m\").close > 1", DataMode::Ohlc),
        ["E_SERIES_FOR_MODE"]
    );
    assert_eq!(
        run_codes("bar(spot, \"5m\").close > 1", DataMode::Ohlc),
        Vec::<String>::new()
    );
    assert_eq!(run_codes(candles, DataMode::Ohlc), ["E_SERIES_FOR_MODE"]);
    assert_eq!(run_codes(candles, DataMode::Hybrid), ["E_SERIES_FOR_MODE"]);
}

#[test]
fn a_document_with_no_exit_conditions_key_still_reads() {
    let read = validated(|doc| {
        doc.as_object_mut().unwrap().remove("exit_conditions");
    });
    let errors = codes(&read);
    assert!(
        errors.iter().all(|(code, _)| !code.starts_with("E_")),
        "{errors:?}"
    );
}

#[test]
fn the_columns_follow_what_the_expressions_read_beside_what_a_fill_reads() {
    use crate::spec::series::{ChainColumn, FILL_COLUMNS, columns};
    use std::collections::BTreeSet;
    let oi = with_entry("option(\"atm\", \"CE\").oi > 1");
    assert!(columns(&oi).contains(&ChainColumn::Oi));
    let plain = columns(&with_entry("spot > 1"));
    assert_eq!(plain, BTreeSet::from(FILL_COLUMNS));
    assert_eq!(columns(&oi), plain);
}

#[test]
fn the_reader_refuses_a_condition_without_its_cap_and_an_exit_with_no_scope() {
    let zero = validated(|doc| {
        doc["entry"] = json!({ "type": "condition", "expr": "spot > 1", "max_entries": 0 });
    });
    assert!(codes(&zero).contains(&pair("E_TYPE", "/entry/max_entries")));
    let missing = validated(|doc| {
        doc["entry"] = json!({ "type": "condition", "expr": "spot > 1" });
    });
    assert!(codes(&missing).contains(&pair("E_TYPE", "/entry/max_entries")));
    let scope = validated(|doc| {
        doc["exit_conditions"] = json!([{ "expr": "spot > 1", "exit": "leg" }]);
    });
    assert!(codes(&scope).contains(&pair("E_TYPE", "/exit_conditions/0/exit")));
}

#[test]
fn a_saved_document_reads_back_its_conditions() {
    let document = with_entry("spot > 1");
    assert_eq!(
        document.entry,
        Entry::Condition {
            expr: "spot > 1".to_string(),
            max_entries: crate::spec::values::ParamOr::Literal(2),
        }
    );
    assert_eq!(
        serde_json::to_value(&document).unwrap()["exit_conditions"],
        json!([])
    );
}

#[test]
fn a_trial_s_value_reaches_inside_its_expressions() {
    let document = edited(|doc| {
        doc["parameters"]["start"] = json!({ "value": "09:30:00", "sweep": null });
    });
    let mut values = crate::spec::read_params::defaults(&document.parameters);
    values.insert("start".to_string(), Declared::Text("11:42:16".to_string()));
    let resolved = crate::spec::resolve::resolve(&document, &values).unwrap();
    let env = env_of(&resolved);
    let start = env.parameters.iter().find(|param| param.name == "start");
    assert_eq!(start.unwrap().value, ParamValue::Time(42_136));
}

#[test]
fn a_level_s_expression_is_a_number_and_names_its_path() {
    let level = |expr: &str| {
        edited(|doc| {
            doc["legs"][1]["risk"]["stop_loss"] =
                json!({ "type": "expr_at_entry", "expr": expr, "as": "points" });
        })
    };
    assert_eq!(found(&level("spot * 0.01")), []);
    let path = "/legs/1/risk/stop_loss/expr";
    assert_eq!(found(&level("spot > 1")), [pair("E_EXPR_TYPE", path)]);
    assert_eq!(found(&level("spot *")), [pair("E_EXPR_PARSE", path)]);
}

#[test]
fn the_reader_takes_only_points_for_a_level_s_unit() {
    let read = validated(|doc| {
        doc["legs"][0]["risk"]["target"] =
            json!({ "type": "expr_at_entry", "expr": "spot * 0.01", "as": "percent" });
    });
    assert!(codes(&read).contains(&pair("E_TYPE", "/legs/0/risk/target/as")));
}

#[test]
fn a_sweep_value_an_expression_refuses_is_named_at_its_parameter() {
    let swept = |values: serde_json::Value| {
        edited(|doc| {
            doc["timing"]["entry"] = json!({ "between": ["09:30:00", "14:20:00"] });
            doc["entry"] = json!({
                "type": "condition", "expr": "sma(spot, param(\"fast\")) > 1", "max_entries": 2
            });
            doc["parameters"]["fast"] = json!({ "value": 5, "sweep": { "values": values } });
        })
    };
    assert_eq!(found(&swept(json!([5, 9]))), []);
    assert_eq!(
        found(&swept(json!([5, 0]))),
        [pair("E_PARAM_TYPE", "/parameters/fast/sweep")]
    );
}
