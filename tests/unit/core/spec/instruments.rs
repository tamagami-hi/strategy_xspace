use crate::spec::read_params::defaults;
use crate::spec::resolve::resolve;
use crate::spec::schema::schema;
use crate::spec::support::{example_a, found};
use crate::spec::underlying::traded;
use crate::spec::validate::validate;
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn document(instrument: Value, stock: bool) -> Value {
    let mut document = example_a();
    document["legs"].as_array_mut().unwrap().truncate(1);
    document["legs"][0]["instrument"] = instrument;
    document["legs"][0]["strike"] = Value::Null;
    if stock {
        document["underlying"] = json!({ "type": "stock", "symbol": "M&M" });
    }
    document
}

#[test]
fn future_slots_round_trip_exactly_for_index_and_stock_underlyings() {
    for stock in [false, true] {
        for slot in ["current", "mid", "far"] {
            let instrument = json!({ "type": "future", "slot": slot });
            let input = document(instrument.clone(), stock);
            let validation = validate(&input.to_string());
            assert!(validation.valid(), "{slot}: {:?}", validation.issues);
            let parsed = validation.document.unwrap();
            let resolved = resolve(&parsed, &defaults(&parsed.parameters)).unwrap();
            let encoded = serde_json::to_value(&resolved).unwrap();
            assert_eq!(encoded["schema_version"], 1);
            assert_eq!(encoded["legs"][0]["instrument"], instrument);
            assert_eq!(encoded["legs"][0]["strike"], Value::Null);
            assert!(validate(&encoded.to_string()).valid());
        }
    }
}

#[test]
fn an_equity_leg_round_trips_on_its_stock_without_a_strike() {
    let input = document(json!({ "type": "equity" }), true);
    let validation = validate(&input.to_string());
    assert!(validation.valid(), "{:?}", validation.issues);
    let parsed = validation.document.unwrap();
    let resolved = resolve(&parsed, &defaults(&parsed.parameters)).unwrap();
    let encoded = serde_json::to_value(&resolved).unwrap();
    assert_eq!(encoded["underlying"], input["underlying"]);
    assert_eq!(
        encoded["legs"][0]["instrument"],
        json!({ "type": "equity" })
    );
    assert_eq!(encoded["legs"][0]["strike"], Value::Null);
    assert!(validate(&encoded.to_string()).valid());
}

#[test]
fn a_future_requires_its_exact_named_slot_and_refuses_extra_fields() {
    for slot in [json!("next"), json!("CURRENT"), json!(0), Value::Null] {
        let input = document(json!({ "type": "future", "slot": slot }), false);
        let validation = validate(&input.to_string());
        assert!(found(&validation, "E_TYPE", "/legs/0/instrument/slot"));
    }
    let input = document(json!({ "type": "future" }), false);
    assert!(found(
        &validate(&input.to_string()),
        "E_TYPE",
        "/legs/0/instrument/slot"
    ));
    let input = document(
        json!({ "type": "future", "slot": "current", "expiry": "2026-11-24" }),
        false,
    );
    assert!(found(
        &validate(&input.to_string()),
        "E_UNKNOWN_FIELD",
        "/legs/0/instrument/expiry"
    ));
    let input = document(json!({ "type": "equity", "side": "CE" }), true);
    assert!(found(
        &validate(&input.to_string()),
        "E_UNKNOWN_FIELD",
        "/legs/0/instrument/side"
    ));
}

#[test]
fn a_strike_on_a_future_or_equity_is_the_named_semantic_error() {
    for instrument in [
        json!({ "type": "future", "slot": "far" }),
        json!({ "type": "equity" }),
    ] {
        let mut input = document(instrument, true);
        input["legs"][0]["strike"] = json!({ "type": "exact_strike", "strike_paise": 2500000 });
        let validation = validate(&input.to_string());
        assert!(found(
            &validation,
            "E_STRIKE_FOR_NON_OPTION",
            "/legs/0/strike"
        ));
        assert!(!validation.valid());
    }
}

#[test]
fn equity_on_an_index_is_refused_at_its_instrument() {
    let input = document(json!({ "type": "equity" }), false);
    let validation = validate(&input.to_string());
    assert!(found(&validation, "E_TYPE", "/legs/0/instrument"));
    assert!(!validation.valid());
}

#[test]
fn matrix_legs_still_require_the_strike_key_even_when_its_value_is_null() {
    for instrument in [
        json!({ "type": "future", "slot": "current" }),
        json!({ "type": "equity" }),
    ] {
        let mut input = document(instrument, true);
        input["legs"][0].as_object_mut().unwrap().remove("strike");
        let validation = validate(&input.to_string());
        assert!(found(&validation, "E_TYPE", "/legs/0/strike"));
        assert!(!validation.valid());
    }
}

#[test]
fn a_matrix_leg_keeps_exact_lots_parameters_and_risk_resolution() {
    for instrument in [
        json!({ "type": "future", "slot": "mid" }),
        json!({ "type": "equity" }),
    ] {
        let mut input = document(instrument, true);
        input["parameters"]["units"] = json!({ "value": 3, "sweep": null });
        input["legs"][0]["lots"] = json!({ "param": "units" });
        let validation = validate(&input.to_string());
        assert!(validation.valid(), "{:?}", validation.issues);
        let parsed = validation.document.unwrap();
        let resolved = resolve(&parsed, &defaults(&parsed.parameters)).unwrap();
        let encoded = serde_json::to_value(&resolved).unwrap();
        assert_eq!(encoded["legs"][0]["lots"], 3);
        assert_eq!(encoded["legs"][0]["risk"]["stop_loss"]["value"], 25);
        assert_eq!(encoded["legs"][0]["strike"], Value::Null);
    }
}

#[test]
fn catalogue_requirements_are_the_instruments_actually_traded() {
    for (instrument, expected) in [
        (json!({ "type": "future", "slot": "current" }), "futures"),
        (json!({ "type": "equity" }), "equity"),
    ] {
        let input = document(instrument, true);
        let validation = validate(&input.to_string());
        assert!(validation.valid(), "{:?}", validation.issues);
        let parsed = validation.document.unwrap();
        assert_eq!(traded(&parsed), BTreeSet::from([expected]));
    }
}

#[test]
fn only_index_futures_warn_about_the_archive_start_date() {
    for stock in [false, true] {
        let input = document(json!({ "type": "future", "slot": "current" }), stock);
        let validation = validate(&input.to_string());
        assert!(validation.valid(), "{:?}", validation.issues);
        assert_eq!(
            found(&validation, "W_FUTURES_FROM", "/legs/0/instrument"),
            !stock
        );
    }
}

#[test]
fn the_instrument_schema_lists_all_three_types_and_the_exact_future_slots() {
    let schema = schema();
    let variants = schema["$defs"]["Instrument"]["oneOf"].as_array();
    assert_eq!(variants.map(Vec::len), Some(3));
    let variants = variants.unwrap();
    for (kind, expected) in [
        ("option", vec!["side", "type"]),
        ("future", vec!["slot", "type"]),
        ("equity", vec!["type"]),
    ] {
        let variant = variants
            .iter()
            .find(|value| value["properties"]["type"]["const"] == kind)
            .unwrap();
        assert_eq!(variant["additionalProperties"], false);
        assert_eq!(variant["required"], json!(expected));
    }
    assert_eq!(
        schema["$defs"]["FutureSlot"]["anyOf"][0]["enum"],
        json!(["current", "mid", "far"])
    );
    let strike = &schema["$defs"]["Leg"]["properties"]["strike"];
    assert!(
        strike["anyOf"]
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value["type"] == "null")
    );
    assert!(
        schema["$defs"]["Leg"]["required"]
            .as_array()
            .unwrap()
            .contains(&json!("strike"))
    );
}
