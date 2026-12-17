use crate::spec::document::{LegLevel, LegRisk, TrailStep};
use crate::spec::support::{edited, example_a};
use crate::spec::validate::{Validation, validate};
use crate::spec::values::{ParamOr, Ratio};
use serde_json::{Value, json};

fn risk_of(validation: &Validation) -> LegRisk {
    let found = validation.document.as_ref().unwrap_or_else(|| {
        panic!("{:?}", validation.issues);
    });
    found.legs[0].risk.clone()
}

fn issue(validation: &Validation, code: &str, path: &str) -> bool {
    validation
        .issues
        .iter()
        .any(|issue| issue.code == code && issue.path == path)
}

fn with_risk(edit: impl FnOnce(&mut Value)) -> Validation {
    edited(|doc| edit(&mut doc["legs"][0]["risk"]))
}

fn steps(kind: &str) -> Value {
    json!({
        "x": { "type": kind, "value_paise": 2_000 },
        "y": { "type": kind, "value_paise": 1_000 }
    })
}

#[test]
fn an_underlying_level_reads_its_move_in_paise_and_a_delta_level_its_absolute_value() {
    let validation = with_risk(|risk| {
        risk["stop_loss"] = json!({ "type": "underlying", "value_paise": 5_000 });
        risk["target"] = json!({ "type": "delta", "value": 0.6 });
    });
    let risk = risk_of(&validation);
    assert_eq!(
        risk.stop_loss,
        Some(LegLevel::Underlying {
            value_paise: ParamOr::Literal(5_000)
        })
    );
    assert_eq!(
        risk.target,
        Some(LegLevel::Delta {
            value: ParamOr::Literal(Ratio(600_000_000))
        })
    );
    assert!(risk.reads_underlying() && risk.reads_delta());
}

#[test]
fn a_parameter_can_hold_an_underlying_move_or_a_delta() {
    let validation = edited(|doc| {
        doc["parameters"]["move"] = json!({ "value": 4_000 });
        doc["parameters"]["reach"] = json!({ "value": 0.35 });
        let risk = &mut doc["legs"][0]["risk"];
        risk["stop_loss"] = json!({ "type": "underlying", "value_paise": { "param": "move" } });
        risk["target"] = json!({ "type": "delta", "value": { "param": "reach" } });
    });
    assert!(validation.valid(), "{:?}", validation.issues);
}

#[test]
fn trailing_an_underlying_stop_reads_underlying_steps() {
    let validation = with_risk(|risk| {
        risk["stop_loss"] = json!({ "type": "underlying", "value_paise": 5_000 });
        risk["trailing"] = steps("underlying");
    });
    let trailing = risk_of(&validation).trailing.unwrap();
    assert_eq!(
        trailing.x,
        TrailStep::Underlying {
            value_paise: ParamOr::Literal(2_000)
        }
    );
}

#[test]
fn a_delta_outside_zero_to_one_or_an_underlying_move_not_above_zero_is_refused() {
    let delta = |value: Value| {
        with_risk(|risk| {
            risk["target"] = json!({ "type": "delta", "value": value });
        })
    };
    assert!(issue(
        &delta(json!(0)),
        "E_TYPE",
        "/legs/0/risk/target/value"
    ));
    assert!(issue(
        &delta(json!(1.2)),
        "E_TYPE",
        "/legs/0/risk/target/value"
    ));
    assert!(issue(
        &delta(json!(-0.3)),
        "E_TYPE",
        "/legs/0/risk/target/value"
    ));
    assert!(delta(json!(1)).valid());
    let flat = with_risk(|risk| {
        risk["stop_loss"] = json!({ "type": "underlying", "value_paise": 0 });
    });
    assert!(issue(&flat, "E_TYPE", "/legs/0/risk/stop_loss/value_paise"));
}

#[test]
fn a_delta_stop_takes_no_trailing_and_no_lock() {
    let trailed = with_risk(|risk| {
        risk["stop_loss"] = json!({ "type": "delta", "value": 0.5 });
        risk["trailing"] = json!({
            "x": { "type": "points", "value_paise": 1_000 },
            "y": { "type": "points", "value_paise": 500 }
        });
        risk["lock_and_trail"] = json!({
            "lock_at_paise": 100, "lock_profit_paise": 50,
            "trail_every_paise": 10, "trail_by_paise": 5
        });
    });
    assert!(issue(&trailed, "E_TYPE", "/legs/0/risk/trailing"));
    assert!(issue(&trailed, "E_TYPE", "/legs/0/risk/lock_and_trail"));
}

#[test]
fn a_trailing_step_is_in_its_stop_s_own_unit() {
    let premium_stop = with_risk(|risk| {
        risk["trailing"] = steps("underlying");
    });
    assert!(issue(&premium_stop, "E_TYPE", "/legs/0/risk/trailing/x"));
    assert!(issue(&premium_stop, "E_TYPE", "/legs/0/risk/trailing/y"));
    let spot_stop = with_risk(|risk| {
        risk["stop_loss"] = json!({ "type": "underlying", "value_paise": 5_000 });
        risk["trailing"] = steps("points");
    });
    assert!(issue(&spot_stop, "E_TYPE", "/legs/0/risk/trailing/x"));
}

#[test]
fn a_delta_level_needs_an_option_leg() {
    let validation = edited(|doc| {
        doc["underlying"] = json!({ "type": "stock", "symbol": "RELIANCE" });
        let leg = &mut doc["legs"][0];
        leg["instrument"] = json!({ "type": "future", "slot": "current" });
        leg["strike"] = Value::Null;
        leg["risk"]["stop_loss"] = json!({ "type": "delta", "value": 0.5 });
    });
    assert!(issue(&validation, "E_TYPE", "/legs/0/risk/stop_loss"));
}

#[test]
fn a_document_without_the_new_types_reads_as_before() {
    let validation = validate(&example_a().to_string());
    assert!(validation.valid(), "{:?}", validation.issues);
    let risk = risk_of(&validation);
    assert!(!risk.reads_underlying() && !risk.reads_delta());
}

#[test]
fn an_unknown_level_type_names_every_type_built() {
    let validation = with_risk(|risk| {
        risk["target"] = json!({ "type": "gamma", "value": 1 });
    });
    let found = validation
        .issues
        .iter()
        .find(|issue| issue.path == "/legs/0/risk/target/type")
        .unwrap();
    assert!(
        found.message.contains("underlying") && found.message.contains("delta"),
        "{}",
        found.message
    );
}
