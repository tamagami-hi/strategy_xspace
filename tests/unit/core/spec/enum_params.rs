use crate::backtest::support::read_only;
use crate::spec::document::{Action, SelectionPrice, StrikeRule};
use crate::spec::read_params::defaults;
use crate::spec::resolve::resolve;
use crate::spec::schema::schema;
use crate::spec::support::{codes, edited, example_a, found};
use crate::spec::values::ParamValue;
use serde_json::{Value, json};

fn priced(value: &str, sweep: Value) -> crate::spec::validate::Validation {
    edited(|doc| {
        doc["selection_price"] = json!({ "param": "price" });
        doc["parameters"]["price"] = json!({ "value": value, "sweep": sweep });
    })
}

fn errors(found: Vec<(String, String)>) -> Vec<(String, String)> {
    found
        .into_iter()
        .filter(|(code, _)| code.starts_with("E_"))
        .collect()
}

fn text(value: &str) -> ParamValue {
    ParamValue::Text(value.to_string())
}

#[test]
fn a_parameter_holds_a_field_s_enum_value_and_a_trial_s_value_replaces_it() {
    let mut json = example_a();
    json["selection_price"] = json!({ "param": "price" });
    json["parameters"]["price"] = json!({ "value": "mid", "sweep": { "values": ["ltp", "mid"] } });
    assert_eq!(errors(codes(&edited(|doc| *doc = json.clone()))), []);
    let document = read_only(&json);
    let plain = resolve(&document, &defaults(&document.parameters)).unwrap();
    assert_eq!(plain.selection_price, SelectionPrice::Mid);
    let mut values = defaults(&document.parameters);
    values.insert("price".to_string(), text("ltp"));
    let trial = resolve(&document, &values).unwrap();
    assert_eq!(trial.selection_price, SelectionPrice::Ltp);
    assert_eq!(trial.parameters["price"].value, text("ltp"));
}

#[test]
fn a_leg_s_action_and_its_strike_take_a_parameter() {
    let mut json = example_a();
    json["legs"][0]["action"] = json!({ "param": "side" });
    json["legs"][0]["strike"]["selection"] = json!({ "param": "strike" });
    json["parameters"]["side"] = json!({ "value": "sell", "sweep": null });
    json["parameters"]["strike"] = json!({ "value": "OTM2", "sweep": null });
    let document = read_only(&json);
    let mut values = defaults(&document.parameters);
    values.insert("side".to_string(), text("buy"));
    values.insert("strike".to_string(), text("ITM1"));
    let trial = resolve(&document, &values).unwrap();
    assert_eq!(trial.legs[0].action, Action::Buy);
    let rule = &trial.legs[0].strike.as_ref().unwrap().rule;
    assert!(matches!(rule, StrikeRule::StrikeType { selection } if selection.text() == "ITM1"));
}

#[test]
fn a_value_the_field_does_not_list_is_a_parameter_type_error() {
    let value = priced("close", Value::Null);
    assert!(found(&value, "E_PARAM_TYPE", "/selection_price"));
    let swept = priced("mid", json!({ "values": ["ltp", "close"] }));
    assert!(found(
        &swept,
        "E_PARAM_TYPE",
        "/parameters/price/sweep/values/1"
    ));
    let range = priced("mid", json!({ "from": 1, "to": 2, "step": 1 }));
    assert!(found(
        &range,
        "E_PARAM_TYPE",
        "/parameters/price/sweep/from"
    ));
}

#[test]
fn an_undeclared_parameter_is_named_at_the_field_that_reads_it() {
    let read = edited(|doc| doc["selection_price"] = json!({ "param": "nothing" }));
    assert!(found(&read, "E_PARAM_UNKNOWN", "/selection_price"));
}

#[test]
fn a_parameter_used_as_an_enum_and_a_number_is_two_types() {
    let read = edited(|doc| {
        doc["selection_price"] = json!({ "param": "sl_pct" });
        doc["parameters"]["sl_pct"] = json!({ "value": "mid", "sweep": null });
    });
    assert!(codes(&read).iter().any(|(code, _)| code == "E_PARAM_TYPE"));
}

#[test]
fn the_schema_offers_a_parameter_where_it_offers_an_enum_value() {
    let schema = schema();
    for name in ["SelectionPrice", "Action", "SquareOff", "OptionSide"] {
        let text = schema["$defs"][name].to_string();
        assert!(text.contains(r#""param""#), "{name}: {text}");
    }
}
