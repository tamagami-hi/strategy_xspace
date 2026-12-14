use crate::spec::document::DteBasis;
use crate::spec::schema::schema;
use crate::spec::support::{edited, found};
use serde_json::json;

#[test]
fn a_strategy_chooses_calendar_or_session_dte() {
    for (value, basis) in [
        (json!("calendar"), DteBasis::Calendar),
        (json!("session"), DteBasis::Session),
    ] {
        let validation = edited(|doc| doc["dte_basis"] = value);
        assert!(validation.valid(), "{:?}", validation.issues);
        assert_eq!(validation.document.unwrap().dte_basis, Some(basis));
    }
}

#[test]
fn a_document_without_a_dte_basis_reads_calendar_dte_and_writes_none() {
    let validation = edited(|_| {});
    assert!(validation.valid(), "{:?}", validation.issues);
    let document = validation.document.unwrap();
    assert_eq!(document.dte_basis, None);
    assert_eq!(document.dte_basis(), DteBasis::Calendar);
    let written = serde_json::to_value(&document).unwrap();
    assert!(written.get("dte_basis").is_none());
}

#[test]
fn a_dte_basis_outside_its_two_is_refused_at_its_key() {
    for value in [json!("weeks"), json!(1)] {
        let validation = edited(|doc| doc["dte_basis"] = value.clone());
        assert!(
            found(&validation, "E_TYPE", "/dte_basis"),
            "{value}: {:?}",
            validation.issues
        );
    }
}

#[test]
fn a_dte_basis_may_be_a_parameter() {
    let swept = edited(|doc| {
        doc["dte_basis"] = json!({ "param": "basis" });
        doc["parameters"]["basis"] = json!({ "value": "session" });
    });
    assert!(swept.valid(), "{:?}", swept.issues);
}

#[test]
fn the_schema_shows_the_dte_basis_as_optional_with_no_default() {
    let schema = schema();
    let required = schema["required"].as_array().unwrap();
    assert!(!required.contains(&json!("dte_basis")));
    let property = &schema["properties"]["dte_basis"];
    assert!(!property.is_null());
    assert!(property.get("default").is_none());
}
