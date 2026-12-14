use crate::spec::document::{
    DailyLimits, HybridMode, HybridStopLoss, LockAndTrail, OverallLevel, OverallRisk,
    OverallTrailing,
};
use crate::spec::schema::schema;
use crate::spec::support::{edited, example_a};
use crate::spec::validate::{Validation, validate};
use crate::spec::values::{ParamOr, Percent};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn with_overall(edit: impl FnOnce(&mut Value)) -> Validation {
    edited(|doc| edit(&mut doc["overall_risk"]))
}

fn overall_of(validation: &Validation) -> OverallRisk {
    let found = validation.document.as_ref().unwrap_or_else(|| {
        panic!("{:?}", validation.issues);
    });
    found.overall_risk.clone().unwrap()
}

fn issue(validation: &Validation, code: &str, path: &str) -> bool {
    validation
        .issues
        .iter()
        .any(|issue| issue.code == code && issue.path == path)
}

fn hybrid() -> Value {
    json!({
        "mode": "protect_profit", "activation_decay_percent": 40,
        "base_sl": 900_000, "hard_sl": 980_000, "trail_down_with_profit": false
    })
}

#[test]
fn every_overall_rule_reads_with_its_own_fields() {
    let validation = with_overall(|risk| {
        risk["stop_loss"] = json!({ "type": "premium_pct", "value": 150 });
        risk["target"] = json!({ "type": "premium_pct", "value": 60 });
        risk["trailing"] = json!({ "x_paise": 100_000, "y_paise": 50_000 });
        risk["lock_and_trail"] = json!({
            "lock_at_paise": 300_000, "lock_profit_paise": 100_000,
            "trail_every_paise": 50_000, "trail_by_paise": 25_000
        });
        risk["daily_limits"] = json!({ "max_loss_paise": 800_000, "max_profit_paise": null });
        risk["hybrid_stop_loss"] = hybrid();
    });
    let risk = overall_of(&validation);
    let percent = |ppb| ParamOr::Literal(Percent(ppb));
    assert_eq!(
        risk.stop_loss,
        Some(OverallLevel::PremiumPct {
            value: percent(1_500_000_000)
        })
    );
    assert_eq!(
        risk.target,
        Some(OverallLevel::PremiumPct {
            value: percent(600_000_000)
        })
    );
    assert_eq!(
        risk.trailing,
        Some(OverallTrailing {
            x_paise: ParamOr::Literal(100_000),
            y_paise: ParamOr::Literal(50_000),
        })
    );
    assert_eq!(
        risk.lock_and_trail,
        Some(LockAndTrail {
            lock_at_paise: ParamOr::Literal(300_000),
            lock_profit_paise: ParamOr::Literal(100_000),
            trail_every_paise: ParamOr::Literal(50_000),
            trail_by_paise: ParamOr::Literal(25_000),
        })
    );
    assert_eq!(
        risk.daily_limits,
        Some(DailyLimits {
            max_loss_paise: Some(ParamOr::Literal(800_000)),
            max_profit_paise: None,
        })
    );
    assert_eq!(
        risk.hybrid_stop_loss,
        Some(HybridStopLoss {
            mode: HybridMode::ProtectProfit,
            activation_decay_percent: percent(400_000_000),
            base_sl: ParamOr::Literal(900_000),
            hard_sl: ParamOr::Literal(980_000),
            scaling_factor: None,
            trail_down_with_profit: false,
            trail_distance_paise: None,
        })
    );
}

#[test]
fn an_overall_risk_saved_before_its_keys_were_built_keeps_only_its_stop() {
    let mut doc = example_a();
    let risk = doc["overall_risk"].as_object_mut().unwrap();
    for key in [
        "target",
        "trailing",
        "lock_and_trail",
        "daily_limits",
        "hybrid_stop_loss",
    ] {
        risk.remove(key);
    }
    let validation = validate(&doc.to_string());
    assert!(validation.valid(), "{:?}", validation.issues);
    let read = overall_of(&validation);
    assert!(read.stop_loss.is_some());
    assert_eq!((read.target, read.trailing), (None, None));
    assert_eq!(read.lock_and_trail, None);
    assert_eq!(read.daily_limits, None);
    assert_eq!(read.hybrid_stop_loss, None);
}

#[test]
fn a_positive_mtm_stop_is_refused_since_it_would_square_off_at_once() {
    let five_thousand = with_overall(|risk| {
        risk["stop_loss"] = json!({ "type": "mtm", "value_paise": 500_000 });
    });
    let found = five_thousand
        .issues
        .iter()
        .find(|issue| issue.path == "/overall_risk/stop_loss/value_paise")
        .unwrap();
    assert_eq!(found.code, "E_TYPE");
    assert_eq!(
        found.message,
        "an mtm stop is the loss to stop at, so 0 or below: above 0 it fires as soon as the strategy enters"
    );
    for loss in [0, -500_000] {
        let fine = with_overall(|risk| {
            risk["stop_loss"] = json!({ "type": "mtm", "value_paise": loss });
        });
        assert!(fine.valid(), "{:?}", fine.issues);
    }
}

#[test]
fn a_level_that_cannot_mean_a_loss_or_a_profit_is_refused_where_it_stands() {
    let flat = with_overall(|risk| {
        risk["stop_loss"] = json!({ "type": "premium_pct", "value": 0 });
    });
    assert!(issue(&flat, "E_TYPE", "/overall_risk/stop_loss/value"));
    let no_profit = with_overall(|risk| {
        risk["target"] = json!({ "type": "mtm", "value_paise": 0 });
    });
    assert!(issue(
        &no_profit,
        "E_TYPE",
        "/overall_risk/target/value_paise"
    ));
    let no_stop = with_overall(|risk| {
        risk["stop_loss"] = Value::Null;
        risk["trailing"] = json!({ "x_paise": 1, "y_paise": 1 });
    });
    assert!(issue(&no_stop, "E_TYPE", "/overall_risk/trailing"));
    let zero_step = with_overall(|risk| {
        risk["trailing"] = json!({ "x_paise": 0, "y_paise": 1 });
    });
    assert!(issue(
        &zero_step,
        "E_TYPE",
        "/overall_risk/trailing/x_paise"
    ));
    let over = with_overall(|risk| {
        risk["lock_and_trail"] = json!({
            "lock_at_paise": 100, "lock_profit_paise": 200,
            "trail_every_paise": 1, "trail_by_paise": 1
        });
    });
    assert!(issue(
        &over,
        "E_TYPE",
        "/overall_risk/lock_and_trail/lock_profit_paise"
    ));
    let no_limit = with_overall(|risk| {
        risk["daily_limits"] = json!({ "max_loss_paise": 0, "max_profit_paise": null });
    });
    assert!(issue(
        &no_limit,
        "E_TYPE",
        "/overall_risk/daily_limits/max_loss_paise"
    ));
}

#[test]
fn a_hybrid_stop_keeps_its_percent_in_range_and_waits_on_its_trail_down() {
    let beyond = with_overall(|risk| {
        risk["hybrid_stop_loss"] = hybrid();
        risk["hybrid_stop_loss"]["activation_decay_percent"] = json!(101);
    });
    assert!(issue(
        &beyond,
        "E_TYPE",
        "/overall_risk/hybrid_stop_loss/activation_decay_percent"
    ));
    let mode = with_overall(|risk| {
        risk["hybrid_stop_loss"] = hybrid();
        risk["hybrid_stop_loss"]["mode"] = json!("time_based");
    });
    assert!(issue(
        &mode,
        "E_TYPE",
        "/overall_risk/hybrid_stop_loss/mode"
    ));
    let at = "/overall_risk/hybrid_stop_loss/trail_down_with_profit";
    let word = with_overall(|risk| {
        risk["hybrid_stop_loss"] = hybrid();
        risk["hybrid_stop_loss"]["trail_down_with_profit"] = json!("no");
    });
    assert!(issue(&word, "E_TYPE", at));
}

#[test]
fn a_setting_a_hybrid_mode_needs_and_the_strategy_leaves_out_is_refused_at_its_key() {
    let cut = with_overall(|risk| {
        risk["hybrid_stop_loss"] = hybrid();
        risk["hybrid_stop_loss"]["mode"] = json!("cut_loss");
    });
    let at = "/overall_risk/hybrid_stop_loss/scaling_factor";
    assert!(issue(&cut, "E_TYPE", at));
    let trailing = with_overall(|risk| {
        risk["hybrid_stop_loss"] = hybrid();
        risk["hybrid_stop_loss"]["trail_down_with_profit"] = json!(true);
    });
    let at = "/overall_risk/hybrid_stop_loss/trail_distance_paise";
    assert!(issue(&trailing, "E_TYPE", at));
}

#[test]
fn both_hybrid_modes_read_with_their_settings_and_the_old_name_does_not() {
    let both = with_overall(|risk| {
        risk["hybrid_stop_loss"] = hybrid();
        risk["hybrid_stop_loss"]["mode"] = json!("cut_loss");
        risk["hybrid_stop_loss"]["scaling_factor"] = json!(10_000);
        risk["hybrid_stop_loss"]["trail_down_with_profit"] = json!(true);
        risk["hybrid_stop_loss"]["trail_distance_paise"] = json!(30_000);
    });
    assert!(both.valid(), "{:?}", both.issues);
    let read = both.document.unwrap().overall_risk.unwrap();
    let hybrid_read = read.hybrid_stop_loss.unwrap();
    assert_eq!(hybrid_read.mode, HybridMode::CutLoss);
    assert_eq!(hybrid_read.scaling_factor, Some(ParamOr::Literal(10_000)));
    assert_eq!(
        hybrid_read.trail_distance_paise,
        Some(ParamOr::Literal(30_000))
    );
    let old = with_overall(|risk| {
        risk["hybrid_stop_loss"] = hybrid();
        risk["hybrid_stop_loss"]["mode"] = json!("decay_based");
    });
    assert!(issue(&old, "E_TYPE", "/overall_risk/hybrid_stop_loss/mode"));
}

#[test]
fn a_parameter_stands_for_any_overall_number_and_the_run_reads_its_value() {
    let validation = edited(|doc| {
        doc["parameters"]["take"] = json!({ "value": 60 });
        doc["parameters"]["loss"] = json!({ "value": 800_000 });
        doc["overall_risk"]["target"] =
            json!({ "type": "premium_pct", "value": { "param": "take" } });
        doc["overall_risk"]["daily_limits"] =
            json!({ "max_loss_paise": { "param": "loss" }, "max_profit_paise": null });
    });
    assert!(validation.valid(), "{:?}", validation.issues);
    let document = validation.document.unwrap();
    let values = crate::spec::read_params::defaults(&document.parameters);
    let resolved = crate::spec::resolve::resolve(&document, &values).unwrap();
    let risk = resolved.overall_risk.unwrap();
    assert_eq!(
        risk.target,
        Some(OverallLevel::PremiumPct {
            value: ParamOr::Literal(Percent(600_000_000))
        })
    );
    assert_eq!(
        risk.daily_limits.unwrap().max_loss_paise,
        Some(ParamOr::Literal(800_000))
    );
}

#[test]
fn the_schema_requires_only_what_a_document_saved_earlier_always_held() {
    let schema = schema();
    let required: BTreeSet<&str> = schema["$defs"]["OverallRisk"]["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|key| key.as_str().unwrap())
        .collect();
    assert_eq!(required, ["check_on", "stop_loss"].into());
    let levels = schema["$defs"]["OverallLevel"]["oneOf"].as_array().unwrap();
    let tags: Vec<&str> = levels
        .iter()
        .map(|level| level["properties"]["type"]["const"].as_str().unwrap())
        .collect();
    assert_eq!(tags, ["mtm", "premium_pct"]);
    assert!(schema["$defs"]["HybridStopLoss"]["properties"]["base_sl"].is_object());
}
