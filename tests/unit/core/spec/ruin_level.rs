use crate::spec::schema::schema;
use crate::spec::support::{edited, found};
use crate::spec::values::{ParamOr, Ratio};
use serde_json::{Value, json};

#[test]
fn a_strategy_may_set_its_own_ruin_level_as_a_fraction_of_capital() {
    for (value, ppb) in [(json!(0.25), 250_000_000), (json!(1), 1_000_000_000)] {
        let validation = edited(|doc| doc["ruin_level"] = value);
        assert!(validation.valid(), "{:?}", validation.issues);
        let level = validation.document.unwrap().ruin_level;
        assert_eq!(level, Some(ParamOr::Literal(Ratio(ppb))));
    }
}

#[test]
fn a_document_without_a_ruin_level_stays_valid_and_names_none() {
    for change in [Value::Null, json!("absent")] {
        let validation = edited(|doc| {
            if change.is_null() {
                doc["ruin_level"] = Value::Null;
            }
        });
        assert!(validation.valid(), "{:?}", validation.issues);
        let document = validation.document.unwrap();
        assert_eq!(document.ruin_level, None);
        assert!(
            serde_json::to_value(&document)
                .unwrap()
                .get("ruin_level")
                .is_none()
        );
    }
}

#[test]
fn a_ruin_level_outside_the_capital_is_refused_at_its_key() {
    for value in [json!(0), json!(1.5), json!(-0.1), json!("half")] {
        let validation = edited(|doc| doc["ruin_level"] = value.clone());
        assert!(
            found(&validation, "E_TYPE", "/ruin_level"),
            "{value}: {:?}",
            validation.issues
        );
    }
}

#[test]
fn a_ruin_level_may_be_a_parameter_and_is_checked_at_its_value() {
    let swept = edited(|doc| {
        doc["ruin_level"] = json!({ "param": "ruin" });
        doc["parameters"]["ruin"] = json!({ "value": 0.5 });
    });
    assert!(swept.valid(), "{:?}", swept.issues);
    let outside = edited(|doc| {
        doc["ruin_level"] = json!({ "param": "ruin" });
        doc["parameters"]["ruin"] = json!({ "value": 2 });
    });
    assert!(
        found(&outside, "E_TYPE", "/ruin_level"),
        "{:?}",
        outside.issues
    );
}

#[test]
fn the_schema_shows_the_ruin_level_as_optional_with_no_default() {
    let schema = schema();
    let required = schema["required"].as_array().unwrap();
    assert!(!required.contains(&json!("ruin_level")));
    let property = &schema["properties"]["ruin_level"];
    assert!(!property.is_null());
    assert!(property.get("default").is_none());
}
