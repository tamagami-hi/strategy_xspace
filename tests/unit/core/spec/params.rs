use super::*;
use crate::spec::support::{codes, edited, found};
use crate::spec::validate::Validation;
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

fn said(validation: &Validation, path: &str) -> Vec<String> {
    let at = validation.issues.iter().filter(|issue| issue.path == path);
    at.filter(|issue| !issue.is_warning())
        .map(|issue| issue.message.clone())
        .collect()
}

#[test]
fn a_swept_value_is_held_to_its_field_s_limits_as_the_document_s_own_value_is() {
    let lots = edited(|doc| {
        doc["parameters"]["lots"] =
            json!({ "value": 2, "sweep": { "from": 0, "to": 3, "step": 1 } });
        doc["legs"][0]["lots"] = json!({ "param": "lots" });
    });
    let refused = said(&lots, "/parameters/lots/sweep");
    assert_eq!(refused.len(), 1, "{:?}", lots.issues);
    assert!(refused[0].contains("the value 0 "), "{refused:?}");
    let from_zero = edited(|doc| {
        doc["parameters"]["sl_pct"]["sweep"] = json!({ "from": 0, "to": 40, "step": 10 });
    });
    let refused = said(&from_zero, "/parameters/sl_pct/sweep");
    assert_eq!(refused.len(), 1, "{:?}", from_zero.issues);
    assert!(refused[0].contains("the value 0 "), "{refused:?}");
    assert!(refused[0].contains("/legs/0/risk/stop_loss"), "{refused:?}");
    let negative = edited(|doc| {
        doc["parameters"]["sl_pct"]["sweep"] = json!({ "values": [10, -5] });
    });
    let refused = said(&negative, "/parameters/sl_pct/sweep");
    assert!(refused[0].contains("the value -5 "), "{refused:?}");
    let fine = edited(|doc| {
        doc["parameters"]["sl_pct"]["sweep"] = json!({ "from": 5, "to": 40, "step": 5 });
    });
    assert!(fine.valid(), "{:?}", fine.issues);
}

#[test]
fn a_stop_or_target_of_zero_exits_at_the_entry_and_is_refused() {
    for key in ["stop_loss", "target"] {
        for level in [
            json!({ "type": "pct", "value": 0 }),
            json!({ "type": "points", "value_paise": 0 }),
            json!({ "type": "points", "value_paise": -100 }),
        ] {
            let zero = edited(|doc| doc["legs"][1]["risk"][key] = level.clone());
            let path = format!("/legs/1/risk/{key}");
            let refused = zero
                .issues
                .iter()
                .any(|issue| issue.path.starts_with(&path));
            assert!(refused && !zero.valid(), "{key} {level} {:?}", zero.issues);
        }
    }
    let swept = edited(|doc| {
        doc["parameters"]["points"] =
            json!({ "value": 2000, "sweep": { "from": 0, "to": 2000, "step": 1000 } });
        doc["legs"][1]["risk"]["target"] =
            json!({ "type": "points", "value_paise": { "param": "points" } });
    });
    let refused = said(&swept, "/parameters/points/sweep");
    assert!(refused[0].contains("the value 0 "), "{:?}", swept.issues);
}
