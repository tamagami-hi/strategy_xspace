use super::*;
use crate::spec::support::example_a;
use crate::spec::validate::validate;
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
