use super::*;
use crate::spec::support::example_a;
use crate::spec::validate::validate;
use crate::spec::values::ParamOr;
use serde_json::{Value, json};

fn read(edit: impl FnOnce(&mut Value)) -> Document {
    let mut doc = example_a();
    edit(&mut doc);
    let validation = validate(&doc.to_string());
    validation
        .document
        .unwrap_or_else(|| panic!("{:?}", validation.issues))
}

fn bought(id: &str, side: &str) -> Value {
    let mut leg = example_a()["legs"][0].clone();
    leg["id"] = json!(id);
    leg["action"] = json!("buy");
    leg["instrument"]["side"] = json!(side);
    leg["risk"]["stop_loss"] = Value::Null;
    leg["reentry"] = Value::Null;
    leg
}

#[test]
fn a_hedge_is_a_bought_leg_opened_with_a_sold_leg_of_the_same_entry() {
    let fly = read(|doc| {
        let wings = [bought("ce_wing", "CE"), bought("pe_wing", "PE")];
        doc["legs"].as_array_mut().unwrap().extend(wings);
    });
    assert_eq!(hedges(&fly), ["ce_wing", "pe_wing"]);
    assert!(is_hedge(&fly, "pe_wing"));
    assert!(!is_hedge(&fly, "ce_short"));
    let alone = read(|doc| doc["legs"] = json!([bought("ce_long", "CE")]));
    assert_eq!(hedges(&alone), [] as [&str; 0]);
    let lazy = read(|doc| {
        doc["lazy_legs"] = json!([bought("pe_later", "PE")]);
        doc["legs"][0]["on_stop_loss"] = json!({ "open_lazy": ["pe_later"] });
    });
    assert_eq!(hedges(&lazy), [] as [&str; 0]);
}

#[test]
fn with_sides_a_hedge_is_bought_beside_a_sold_leg_of_its_own_side() {
    let sides = read(|doc| {
        let legs = doc["legs"].as_array_mut().unwrap();
        legs.extend([bought("ce_wing", "CE"), bought("pe_long", "PE")]);
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", "15:00:00"] });
        doc["entry"] = json!({
            "type": "condition_sides", "max_entries": 2,
            "sides": [
                { "expr": "spot > 25000", "open": ["ce_short", "ce_wing"] },
                { "expr": "spot < 24000", "open": ["pe_short"] },
                { "expr": "spot < 23000", "open": ["pe_long"] }
            ]
        });
    });
    assert_eq!(hedges(&sides), ["ce_wing"]);
}

fn warned(document: Value) -> Vec<(String, String)> {
    let validation = validate(&document.to_string());
    let warnings = validation.issues.iter().filter(|issue| issue.is_warning());
    warnings
        .map(|issue| (issue.code.to_string(), issue.path.clone()))
        .collect()
}

#[test]
fn skip_leg_on_a_document_with_a_hedge_is_a_warning() {
    let mut fly = example_a();
    let wings = [bought("ce_wing", "CE"), bought("pe_wing", "PE")];
    fly["legs"].as_array_mut().unwrap().extend(wings);
    let skipping = |mut doc: Value| {
        doc["on_unresolved_leg"] = json!("skip_leg");
        doc
    };
    let hedge = (
        "W_SKIP_LEG_HEDGE".to_string(),
        "/on_unresolved_leg".to_string(),
    );
    assert!(warned(skipping(fly.clone())).contains(&hedge));
    assert!(!warned(fly).contains(&hedge));
    assert!(!warned(skipping(example_a())).contains(&hedge));
}

#[test]
fn an_unfilled_entry_cancel_is_optional_whole_seconds_above_zero() {
    let mut doc = example_a();
    doc["unfilled_entry_cancel_seconds"] = json!(30);
    let read = validate(&doc.to_string());
    let document = read.document.unwrap_or_else(|| panic!("{:?}", read.issues));
    assert_eq!(
        document.unfilled_entry_cancel_seconds,
        Some(ParamOr::Literal(30))
    );
    let written = serde_json::to_value(&document).unwrap();
    assert_eq!(written["unfilled_entry_cancel_seconds"], json!(30));
    let plain = validate(&example_a().to_string()).document.unwrap();
    assert_eq!(plain.unfilled_entry_cancel_seconds, None);
    let written = serde_json::to_value(&plain).unwrap();
    assert!(written.get("unfilled_entry_cancel_seconds").is_none());
    doc["unfilled_entry_cancel_seconds"] = json!(0);
    let zero = validate(&doc.to_string());
    assert!(!zero.valid());
    let at = "/unfilled_entry_cancel_seconds";
    assert!(
        zero.issues.iter().any(|issue| issue.path == at),
        "{:?}",
        zero.issues
    );
}
