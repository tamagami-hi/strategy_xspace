use super::*;
use crate::spec::document::{Selection, StrikeRule};
use crate::spec::read_params::defaults;
use crate::spec::resolve::resolve;
use crate::spec::schema::schema;
use crate::spec::support::{edited, example_a, found};
use crate::spec::validate::{Validation, validate};
use crate::spec::values::ParamOr;
use serde_json::Value;

const AT: &str = "/legs/0/strike/min_premium_paise";

fn every_rule() -> [Value; 10] {
    [
        json!({ "type": "strike_type", "selection": "ATM" }),
        json!({ "type": "premium_range", "lower_paise": 1_000, "upper_paise": 9_000 }),
        json!({ "type": "closest_premium", "target_paise": 4_000 }),
        json!({ "type": "premium_gte", "threshold_paise": 4_000 }),
        json!({ "type": "premium_lte", "threshold_paise": 9_000 }),
        json!({ "type": "straddle_width", "multiplier": 0.5, "direction": "up" }),
        json!({ "type": "closest_delta", "target": 0.3 }),
        json!({ "type": "delta_range", "lower": 0.2, "upper": 0.4 }),
        json!({ "type": "exact_strike", "strike_paise": 2_500_000 }),
        json!({
            "type": "chain_pick", "mode": "offset", "steps": 2,
            "picked_on": "2026-10-26T09:20:15"
        }),
    ]
}

fn floored(rule: &Value, floor: Value) -> Value {
    let mut rule = rule.clone();
    rule["min_premium_paise"] = floor;
    rule
}

fn with_strike(rule: Value) -> Validation {
    edited(|doc| doc["legs"][0]["strike"] = rule)
}

fn strike_of(rule: Value) -> LegStrike {
    let validation = with_strike(rule);
    let document = validation.document.unwrap_or_else(|| {
        panic!("{:?}", validation.issues);
    });
    document.legs[0].strike.clone().unwrap()
}

#[test]
fn every_option_strike_rule_reads_a_minimum_premium_and_none_when_absent_or_null() {
    for rule in every_rule() {
        let bare = strike_of(rule.clone());
        assert_eq!(bare.min_premium_paise, None, "{rule}");
        assert_eq!(strike_of(floored(&rule, Value::Null)), bare, "{rule}");
        assert_eq!(
            strike_of(floored(&rule, json!(3_000))),
            LegStrike {
                rule: bare.rule.clone(),
                min_premium_paise: Some(ParamOr::Literal(3_000)),
            },
            "{rule}"
        );
    }
}

#[test]
fn a_minimum_premium_serialises_inside_its_strike_and_none_leaves_no_key() {
    for rule in every_rule() {
        let text = floored(&rule, json!(3_000));
        assert_eq!(serde_json::to_value(strike_of(text.clone())).unwrap(), text);
        let none = strike_of(floored(&rule, Value::Null));
        assert_eq!(serde_json::to_value(none).unwrap(), rule);
    }
}

#[test]
fn a_minimum_premium_of_nothing_below_nothing_or_a_fraction_is_refused_where_it_stands() {
    let atm = json!({ "type": "strike_type", "selection": "ATM" });
    for floor in [json!(0), json!(-100), json!(12.5), json!("30")] {
        let validation = with_strike(floored(&atm, floor.clone()));
        assert!(
            found(&validation, "E_TYPE", AT),
            "{floor}: {:?}",
            validation.issues
        );
        assert!(validation.document.is_none());
    }
}

#[test]
fn a_minimum_premium_takes_a_parameter_and_every_swept_value_is_held_to_one_paisa() {
    let mut doc = example_a();
    doc["parameters"]["floor"] =
        json!({ "value": 3_000, "sweep": { "from": 1_000, "to": 3_000, "step": 1_000 } });
    doc["legs"][0]["strike"] = json!({
        "type": "closest_delta", "target": 0.3, "min_premium_paise": { "param": "floor" }
    });
    let validation = validate(&doc.to_string());
    assert!(validation.valid(), "{:?}", validation.issues);
    let document = validation.document.unwrap();
    let resolved = resolve(&document, &defaults(&document.parameters)).unwrap();
    let strike = resolved.legs[0].strike.as_ref().unwrap();
    assert_eq!(strike.min_premium_paise, Some(ParamOr::Literal(3_000)));
    doc["parameters"]["floor"]["sweep"] = json!({ "from": 0, "to": 3_000, "step": 1_000 });
    let validation = validate(&doc.to_string());
    assert!(
        found(&validation, "E_PARAM_TYPE", "/parameters/floor/sweep"),
        "{:?}",
        validation.issues
    );
    let message = &validation.issues[0].message;
    assert!(
        message.contains("the value 0 gives /legs/0/strike/min_premium_paise"),
        "{message}"
    );
}

#[test]
fn a_minimum_premium_above_every_price_its_rule_can_choose_is_refused() {
    let never = [
        json!({ "type": "premium_lte", "threshold_paise": 2_999, "min_premium_paise": 3_000 }),
        json!({
            "type": "premium_range", "lower_paise": 1_000, "upper_paise": 2_999,
            "min_premium_paise": 3_000
        }),
        json!({
            "type": "closest_premium", "target_paise": 2_000, "max_deviation_paise": 999,
            "min_premium_paise": 3_000
        }),
    ];
    for rule in never {
        let validation = with_strike(rule.clone());
        assert!(
            found(&validation, "E_TYPE", AT),
            "{rule}: {:?}",
            validation.issues
        );
    }
    let met = [
        json!({ "type": "premium_lte", "threshold_paise": 3_000, "min_premium_paise": 3_000 }),
        json!({
            "type": "premium_range", "lower_paise": 1_000, "upper_paise": 3_000,
            "min_premium_paise": 3_000
        }),
        json!({
            "type": "closest_premium", "target_paise": 2_000, "max_deviation_paise": 1_000,
            "min_premium_paise": 3_000
        }),
        json!({ "type": "closest_premium", "target_paise": 2_000, "min_premium_paise": 3_000 }),
    ];
    for rule in met {
        let validation = with_strike(rule.clone());
        assert!(validation.valid(), "{rule}: {:?}", validation.issues);
    }
}

#[test]
fn the_schema_offers_a_minimum_premium_on_every_strike_rule_and_requires_it_on_none() {
    let schema = schema();
    let variants = schema["$defs"]["StrikeRule"]["oneOf"].as_array().unwrap();
    assert_eq!(variants.len(), 10);
    for variant in variants {
        assert!(
            variant["properties"]["min_premium_paise"].is_object(),
            "{variant}"
        );
        let required = variant["required"].as_array().unwrap();
        assert!(!required.contains(&json!("min_premium_paise")), "{variant}");
    }
}

#[test]
fn a_price_under_the_minimum_names_its_strike_price_and_floor_and_one_at_it_passes() {
    let strike = LegStrike {
        rule: StrikeRule::StrikeType {
            selection: Selection::Atm,
        },
        min_premium_paise: Some(ParamOr::Literal(3_000)),
    };
    let floor = Floor {
        strike_paise: 2_480_000,
        price_paise: 2_999,
        min_premium_paise: 3_000,
    };
    assert_eq!(
        above_floor(&strike, 2_480_000, 2_999),
        Err(Unresolved::UnderMinPremium(floor))
    );
    assert_eq!(above_floor(&strike, 2_480_000, 3_000), Ok(()));
    assert_eq!(above_floor(&strike.unfloored(), 2_480_000, 1), Ok(()));
    assert_eq!(
        Unresolved::UnderMinPremium(floor).name(),
        "under_min_premium"
    );
    assert_eq!(
        floor.detail(),
        json!({ "strike_paise": 2_480_000, "price_paise": 2_999, "min_premium_paise": 3_000 })
    );
}
