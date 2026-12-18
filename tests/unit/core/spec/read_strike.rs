use crate::spec::document::{ChainPick, Direction, StrikeRule};
use crate::spec::schema::schema;
use crate::spec::support::example_a;
use crate::spec::validate::{Validation, validate};
use crate::spec::values::{ParamOr, Ratio};
use serde_json::{Value, json};

fn with_strike(rule: Value) -> Validation {
    let mut doc = example_a();
    doc["legs"][0]["strike"] = rule;
    validate(&doc.to_string())
}

fn rule_of(validation: &Validation) -> StrikeRule {
    let found = validation.document.as_ref().unwrap_or_else(|| {
        panic!("{:?}", validation.issues);
    });
    found.legs[0].strike.clone().unwrap().rule
}

fn issue(validation: &Validation, code: &str, path: &str) -> bool {
    validation
        .issues
        .iter()
        .any(|issue| issue.code == code && issue.path == path)
}

#[test]
fn every_strike_rule_reads_with_its_own_fields() {
    let literal = |value| ParamOr::Literal(value);
    let cases = [
        (
            json!({ "type": "premium_range", "lower_paise": 100, "upper_paise": 200 }),
            StrikeRule::PremiumRange {
                lower_paise: literal(100),
                upper_paise: literal(200),
            },
        ),
        (
            json!({ "type": "closest_premium", "target_paise": 150 }),
            StrikeRule::ClosestPremium {
                target_paise: literal(150),
                max_deviation_paise: None,
            },
        ),
        (
            json!({ "type": "closest_premium", "target_paise": 150, "max_deviation_paise": 0 }),
            StrikeRule::ClosestPremium {
                target_paise: literal(150),
                max_deviation_paise: Some(literal(0)),
            },
        ),
        (
            json!({ "type": "premium_gte", "threshold_paise": 150 }),
            StrikeRule::PremiumGte {
                threshold_paise: literal(150),
            },
        ),
        (
            json!({ "type": "premium_lte", "threshold_paise": 150 }),
            StrikeRule::PremiumLte {
                threshold_paise: literal(150),
            },
        ),
        (
            json!({ "type": "straddle_width", "multiplier": 0.5, "direction": "down" }),
            StrikeRule::StraddleWidth {
                multiplier: ParamOr::Literal(Ratio(500_000_000)),
                direction: Direction::Down,
            },
        ),
        (
            json!({ "type": "closest_delta", "target": 0.25 }),
            StrikeRule::ClosestDelta {
                target: ParamOr::Literal(Ratio(250_000_000)),
            },
        ),
        (
            json!({ "type": "delta_range", "lower": 0.2, "upper": 0.3 }),
            StrikeRule::DeltaRange {
                lower: ParamOr::Literal(Ratio(200_000_000)),
                upper: ParamOr::Literal(Ratio(300_000_000)),
            },
        ),
        (
            json!({
                "type": "chain_pick", "mode": "offset", "steps": -2,
                "picked_on": "2026-10-26T09:20:15"
            }),
            StrikeRule::ChainPick {
                pick: ChainPick::Offset { steps: literal(-2) },
                picked_on: "2026-10-26T09:20:15".to_string(),
            },
        ),
        (
            json!({
                "type": "chain_pick", "mode": "exact", "strike_paise": 2_500_000,
                "picked_on": "2026-10-26T09:20:15"
            }),
            StrikeRule::ChainPick {
                pick: ChainPick::Exact {
                    strike_paise: literal(2_500_000),
                },
                picked_on: "2026-10-26T09:20:15".to_string(),
            },
        ),
    ];
    for (text, expected) in cases {
        assert_eq!(rule_of(&with_strike(text)), expected);
    }
}

#[test]
fn a_strike_rule_serialises_to_the_json_it_was_read_from() {
    let texts = [
        json!({ "type": "closest_premium", "target_paise": 500 }),
        json!({ "type": "closest_premium", "target_paise": 500, "max_deviation_paise": 200 }),
        json!({ "type": "straddle_width", "multiplier": 0.125, "direction": "up" }),
        json!({ "type": "delta_range", "lower": 0.2, "upper": 1 }),
        json!({
            "type": "chain_pick", "mode": "offset", "steps": 3,
            "picked_on": "2026-10-26T09:20:15"
        }),
    ];
    for text in texts {
        let rule = rule_of(&with_strike(text.clone()));
        assert_eq!(serde_json::to_value(&rule).unwrap(), text);
    }
}

#[test]
fn a_range_upside_down_or_a_delta_above_one_is_refused_where_it_stands() {
    let path = "/legs/0/strike";
    let cases = [
        (
            json!({ "type": "premium_range", "lower_paise": 200, "upper_paise": 100 }),
            "/lower_paise",
        ),
        (
            json!({ "type": "delta_range", "lower": 0.4, "upper": 0.3 }),
            "/lower",
        ),
        (
            json!({ "type": "delta_range", "lower": 0.4, "upper": 1.5 }),
            "/upper",
        ),
        (
            json!({ "type": "closest_delta", "target": 1.01 }),
            "/target",
        ),
    ];
    for (rule, key) in cases {
        let at = format!("{path}{key}");
        let validation = with_strike(rule);
        assert!(issue(&validation, "E_TYPE", &at), "{:?}", validation.issues);
        assert!(validation.document.is_none());
    }
}

#[test]
fn a_negative_number_too_many_places_or_a_premium_of_nothing_is_refused_at_reading() {
    let cases = [
        (
            json!({ "type": "straddle_width", "multiplier": -1, "direction": "up" }),
            "/legs/0/strike/multiplier",
        ),
        (
            json!({ "type": "closest_delta", "target": 0.1234567891 }),
            "/legs/0/strike/target",
        ),
        (
            json!({ "type": "premium_gte", "threshold_paise": 0 }),
            "/legs/0/strike/threshold_paise",
        ),
        (
            json!({ "type": "straddle_width", "multiplier": 1, "direction": "left" }),
            "/legs/0/strike/direction",
        ),
    ];
    for (rule, path) in cases {
        let validation = with_strike(rule);
        assert!(
            issue(&validation, "E_TYPE", path),
            "{:?}",
            validation.issues
        );
    }
}

#[test]
fn a_chain_pick_takes_only_its_mode_s_field_and_a_real_moment() {
    let refused = with_strike(json!({
        "type": "chain_pick", "mode": "offset", "steps": 1, "strike_paise": 2_500_000,
        "picked_on": "2026-10-26T09:20:15"
    }));
    assert!(issue(
        &refused,
        "E_UNKNOWN_FIELD",
        "/legs/0/strike/strike_paise"
    ));
    let bad_moment = with_strike(json!({
        "type": "chain_pick", "mode": "offset", "steps": 1, "picked_on": "2026-13-26T09:20:15"
    }));
    assert!(issue(&bad_moment, "E_TYPE", "/legs/0/strike/picked_on"));
    let missing = with_strike(json!({
        "type": "chain_pick", "mode": "exact", "picked_on": "2026-10-26T09:20:15"
    }));
    assert!(issue(&missing, "E_TYPE", "/legs/0/strike/strike_paise"));
}

#[test]
fn a_parameter_stands_for_a_premium_or_a_multiplier_and_its_type_is_checked() {
    let mut doc = example_a();
    doc["parameters"]["width"] = json!({ "value": 0.5 });
    doc["parameters"]["floor"] = json!({ "value": 500 });
    doc["legs"][0]["strike"] = json!({
        "type": "straddle_width", "multiplier": { "param": "width" }, "direction": "up"
    });
    doc["legs"][1]["strike"] = json!({
        "type": "premium_gte", "threshold_paise": { "param": "floor" }
    });
    let validation = validate(&doc.to_string());
    assert!(validation.valid(), "{:?}", validation.issues);
    doc["parameters"]["floor"] = json!({ "value": 0.5 });
    let validation = validate(&doc.to_string());
    assert!(
        issue(&validation, "E_PARAM_TYPE", "/parameters/floor/value"),
        "{:?}",
        validation.issues
    );
}

#[test]
fn the_schema_lists_every_strike_rule_with_its_fields_required() {
    let schema = schema();
    let variants = schema["$defs"]["StrikeRule"]["oneOf"].as_array().unwrap();
    let tags: Vec<&str> = variants
        .iter()
        .map(|variant| variant["properties"]["type"]["const"].as_str().unwrap())
        .collect();
    assert_eq!(
        tags,
        [
            "strike_type",
            "premium_range",
            "closest_premium",
            "premium_gte",
            "premium_lte",
            "straddle_width",
            "closest_delta",
            "delta_range",
            "exact_strike",
            "chain_pick",
        ]
    );
    let required = |tag: &str| {
        let variant = variants
            .iter()
            .find(|variant| variant["properties"]["type"]["const"] == tag)
            .unwrap();
        variant["required"].clone()
    };
    assert_eq!(
        required("premium_range"),
        json!(["lower_paise", "type", "upper_paise"])
    );
    assert_eq!(schema["$defs"]["Ratio"]["minimum"], 0);
}
