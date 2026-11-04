use super::*;
use crate::spec::support::example_a;
use crate::spec::validate::validate;
use crate::sweep::grid::grid;
use serde_json::json;

fn numbers(values: &[&str]) -> Vec<ParamValue> {
    values
        .iter()
        .map(|value| ParamValue::Number((*value).to_string()))
        .collect()
}

#[test]
fn a_parameter_with_a_range_expands_and_one_with_no_sweep_is_left_out() {
    let mut json = example_a();
    json["parameters"]["kept"] = json!({ "value": 1 });
    let document = validate(&json.to_string()).document.unwrap();
    let found = declared(&document.parameters, 100).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "sl_pct");
    assert_eq!(
        found[0].values,
        numbers(&["15", "20", "25", "30", "35", "40"])
    );
}

#[test]
fn listed_values_stay_as_written_and_two_parameters_form_their_product() {
    let mut json = example_a();
    json["parameters"]["entry_time"] = json!({
        "value": "09:20:00",
        "sweep": { "values": ["09:20:00", "09:30:00"] }
    });
    let document = validate(&json.to_string()).document.unwrap();
    let found = declared(&document.parameters, 100).unwrap();
    assert_eq!(found[0].name, "entry_time");
    assert_eq!(
        found[0].values,
        [
            ParamValue::Text("09:20:00".to_string()),
            ParamValue::Text("09:30:00".to_string())
        ]
    );
    assert_eq!(grid(&found, 100).unwrap().len(), 12);
}

#[test]
fn a_range_written_in_text_is_not_a_decimal() {
    let parameter = Parameter {
        value: ParamValue::Number("1".to_string()),
        sweep: Some(Sweep::Range {
            from: ParamValue::Text("a".to_string()),
            to: ParamValue::Number("2".to_string()),
            step: ParamValue::Number("1".to_string()),
        }),
    };
    let parameters = BTreeMap::from([("x".to_string(), parameter)]);
    assert_eq!(
        declared(&parameters, 10).unwrap_err(),
        SweepError::NotDecimal("a".to_string())
    );
}
