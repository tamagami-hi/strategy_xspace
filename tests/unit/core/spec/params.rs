use super::*;
use crate::spec::support::{codes, edited, found};
use serde_json::json;

#[test]
fn a_reference_to_an_undeclared_parameter_is_e_param_unknown() {
    let validation = edited(|doc| doc["legs"][1]["lots"] = json!({ "param": "lots" }));
    assert_eq!(
        codes(&validation),
        [("E_PARAM_UNKNOWN".to_string(), "/legs/1/lots".to_string())]
    );
}

#[test]
fn a_parameter_used_as_two_types_or_valued_unlike_its_use_is_e_param_type() {
    let twice = edited(|doc| doc["legs"][0]["lots"] = json!({ "param": "sl_pct" }));
    assert_eq!(
        codes(&twice),
        [("E_PARAM_TYPE".to_string(), "/parameters/sl_pct".to_string())]
    );
    let unlike = edited(|doc| {
        doc["parameters"]["sl_pct"]["value"] = json!("09:20:00");
        doc["parameters"]["sl_pct"]["sweep"] = json!({ "values": [10, 12.123456789] });
    });
    assert_eq!(
        codes(&unlike),
        [
            (
                "E_PARAM_TYPE".to_string(),
                "/parameters/sl_pct/value".to_string()
            ),
            (
                "E_PARAM_TYPE".to_string(),
                "/parameters/sl_pct/sweep/values/1".to_string()
            ),
        ]
    );
    let lots = edited(|doc| {
        doc["parameters"]["lots"] =
            json!({ "value": 2, "sweep": { "from": 1, "to": 3, "step": 0.5 } });
        doc["legs"][0]["lots"] = json!({ "param": "lots" });
    });
    assert!(found(&lots, "E_PARAM_TYPE", "/parameters/lots/sweep/step"));
}

#[test]
fn a_range_sweep_runs_upward_by_a_positive_step() {
    let backwards = edited(|doc| {
        doc["parameters"]["sl_pct"]["sweep"] = json!({ "from": 40, "to": 15, "step": 5 });
    });
    assert!(found(&backwards, "E_SWEEP", "/parameters/sl_pct/sweep"));
    let still = edited(|doc| {
        doc["parameters"]["sl_pct"]["sweep"] = json!({ "from": 15, "to": 40, "step": 0 });
    });
    assert!(found(&still, "E_SWEEP", "/parameters/sl_pct/sweep/step"));
    let empty = edited(|doc| doc["parameters"]["sl_pct"]["sweep"] = json!({ "values": [] }));
    assert!(found(&empty, "E_SWEEP", "/parameters/sl_pct/sweep/values"));
    let exact = edited(|doc| {
        doc["parameters"]["sl_pct"]["sweep"] = json!({ "from": 0.1, "to": 0.3, "step": 0.1 });
    });
    assert!(exact.valid(), "{:?}", exact.issues);
}

#[test]
fn values_are_read_exactly_for_their_use() {
    let number = ParamValue::Number("12.5".to_string());
    assert_eq!(percent_of(&number), Some(Percent(125_000_000)));
    assert_eq!(integer_of(&number, 0, 100), None);
    assert_eq!(
        integer_of(&ParamValue::Number("65".to_string()), 1, 65),
        Some(65)
    );
    assert_eq!(
        integer_of(&ParamValue::Number("66".to_string()), 1, 65),
        None
    );
    let time = ParamValue::Text("09:20:00".to_string());
    assert!(fits(UseKind::Clock, &time));
    assert!(!fits(UseKind::Percent, &time));
    assert!(!fits(UseKind::Clock, &number));
}
