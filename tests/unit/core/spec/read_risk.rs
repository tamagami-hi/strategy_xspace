use crate::spec::document::{BreakevenMode, LegLevel, LegRisk, LockAndTrail, TrailStep};
use crate::spec::support::{edited, example_a};
use crate::spec::validate::{Validation, validate};
use crate::spec::values::{ParamOr, Percent, Span};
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

#[test]
fn a_premium_level_reads_as_an_absolute_price() {
    let validation = with_risk(|risk| {
        risk["stop_loss"] = json!({ "type": "premium", "level_paise": 12_000 });
        risk["target"] = json!({ "type": "premium", "level_paise": 8_000 });
    });
    let risk = risk_of(&validation);
    assert_eq!(
        risk.stop_loss,
        Some(LegLevel::Premium {
            level_paise: ParamOr::Literal(12_000)
        })
    );
    assert_eq!(
        risk.target,
        Some(LegLevel::Premium {
            level_paise: ParamOr::Literal(8_000)
        })
    );
}

#[test]
fn trailing_and_its_delay_and_a_lock_read_with_their_own_fields() {
    let validation = with_risk(|risk| {
        risk["trailing"] = json!({
            "x": { "type": "pct", "value": 10 },
            "y": { "type": "points", "value_paise": 500 }
        });
        risk["timed_trailing"] = json!({ "start_after": "30m" });
        risk["lock_and_trail"] = json!({
            "lock_at_paise": 2_000, "lock_profit_paise": 0,
            "trail_every_paise": 1_000, "trail_by_paise": 500
        });
    });
    let risk = risk_of(&validation);
    let trailing = risk.trailing.unwrap();
    assert_eq!(
        trailing.x,
        TrailStep::Pct {
            value: ParamOr::Literal(Percent(100_000_000))
        }
    );
    assert_eq!(
        trailing.y,
        TrailStep::Points {
            value_paise: ParamOr::Literal(500)
        }
    );
    assert_eq!(
        risk.timed_trailing.unwrap().start_after,
        ParamOr::Literal(Span(1_800))
    );
    assert_eq!(
        risk.lock_and_trail,
        Some(LockAndTrail {
            lock_at_paise: ParamOr::Literal(2_000),
            lock_profit_paise: ParamOr::Literal(0),
            trail_every_paise: ParamOr::Literal(1_000),
            trail_by_paise: ParamOr::Literal(500),
        })
    );
}

#[test]
fn a_leg_saved_before_its_trailing_keys_were_built_reads_as_having_none() {
    let mut doc = example_a();
    let risk = doc["legs"][0]["risk"].as_object_mut().unwrap();
    risk.remove("trailing");
    risk.remove("timed_trailing");
    risk.remove("lock_and_trail");
    let settings = doc["leg_settings"].as_object_mut().unwrap();
    settings.remove("trail_to_breakeven");
    let validation = validate(&doc.to_string());
    assert!(validation.valid(), "{:?}", validation.issues);
    let settings = validation.document.as_ref().unwrap().leg_settings;
    assert_eq!(settings.trail_to_breakeven, None);
    let read = risk_of(&validation);
    assert_eq!(
        (read.trailing, read.timed_trailing, read.lock_and_trail),
        (None, None, None)
    );
}

#[test]
fn trail_to_breakeven_reads_its_two_modes() {
    let mode = |text: &str| {
        let validation = edited(|doc| {
            doc["leg_settings"]["trail_to_breakeven"] = json!({ "mode": text });
        });
        validation
            .document
            .and_then(|doc| doc.leg_settings.trail_to_breakeven)
            .map(|setting| setting.mode)
    };
    assert_eq!(mode("all_legs"), Some(BreakevenMode::AllLegs));
    assert_eq!(mode("sl_legs_only"), Some(BreakevenMode::SlLegsOnly));
    assert_eq!(mode("every_leg"), None);
}

#[test]
fn a_rule_with_nothing_to_act_on_or_a_step_that_never_moves_is_refused() {
    let no_stop = with_risk(|risk| {
        risk["stop_loss"] = Value::Null;
        risk["trailing"] = json!({
            "x": { "type": "points", "value_paise": 1 },
            "y": { "type": "points", "value_paise": 1 }
        });
    });
    assert!(issue(&no_stop, "E_TYPE", "/legs/0/risk/trailing"));
    let no_trail = with_risk(|risk| {
        risk["timed_trailing"] = json!({ "start_after": "5m" });
    });
    assert!(issue(&no_trail, "E_TYPE", "/legs/0/risk/timed_trailing"));
    let flat = with_risk(|risk| {
        risk["trailing"] = json!({
            "x": { "type": "pct", "value": 0 },
            "y": { "type": "pct", "value": 5 }
        });
    });
    assert!(issue(&flat, "E_TYPE", "/legs/0/risk/trailing/x"));
    let over = with_risk(|risk| {
        risk["lock_and_trail"] = json!({
            "lock_at_paise": 100, "lock_profit_paise": 200,
            "trail_every_paise": 1, "trail_by_paise": 1
        });
    });
    assert!(issue(
        &over,
        "E_TYPE",
        "/legs/0/risk/lock_and_trail/lock_profit_paise"
    ));
    let zero_step = with_risk(|risk| {
        risk["lock_and_trail"] = json!({
            "lock_at_paise": 100, "lock_profit_paise": 50,
            "trail_every_paise": 0, "trail_by_paise": 1
        });
    });
    assert!(issue(
        &zero_step,
        "E_TYPE",
        "/legs/0/risk/lock_and_trail/trail_every_paise"
    ));
}

#[test]
fn a_duration_is_digits_and_a_unit_and_a_parameter_can_hold_one() {
    let bad = with_risk(|risk| {
        risk["trailing"] = json!({
            "x": { "type": "points", "value_paise": 1 },
            "y": { "type": "points", "value_paise": 1 }
        });
        risk["timed_trailing"] = json!({ "start_after": "30 minutes" });
    });
    assert!(issue(
        &bad,
        "E_TYPE",
        "/legs/0/risk/timed_trailing/start_after"
    ));
    let swept = edited(|doc| {
        doc["parameters"]["wait"] = json!({ "value": "90s" });
        let risk = &mut doc["legs"][0]["risk"];
        risk["trailing"] = json!({
            "x": { "type": "points", "value_paise": 1 },
            "y": { "type": "points", "value_paise": 1 }
        });
        risk["timed_trailing"] = json!({ "start_after": { "param": "wait" } });
    });
    assert!(swept.valid(), "{:?}", swept.issues);
    assert_eq!(serde_json::to_value(Span(90)).unwrap(), json!("90s"));
    assert_eq!(serde_json::to_value(Span(1_800)).unwrap(), json!("30m"));
    assert_eq!(serde_json::to_value(Span(7_200)).unwrap(), json!("2h"));
}
