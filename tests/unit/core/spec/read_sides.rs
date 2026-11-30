use crate::spec::support::edited;
use crate::spec::validate::Validation;
use serde_json::{Value, json};

const FALLING: &str = "spot < ago(spot, 15m)";
const RISING: &str = "spot > ago(spot, 15m)";

fn issue(validation: &Validation, code: &str, path: &str) -> bool {
    validation
        .issues
        .iter()
        .any(|issue| issue.code == code && issue.path == path)
}

fn sides() -> Value {
    json!({
        "type": "condition_sides", "max_entries": 2,
        "sides": [
            { "expr": FALLING, "open": ["pe_short"] },
            { "expr": RISING, "open": ["ce_short"] }
        ]
    })
}

fn with_sides(edit: impl FnOnce(&mut Value)) -> Validation {
    edited(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:30:00", "12:00:00"] });
        doc["entry"] = sides();
        edit(doc);
    })
}

#[test]
fn a_sides_entry_reads_and_writes_back_as_it_was_given() {
    let validation = with_sides(|_| {});
    assert!(validation.valid(), "{:?}", validation.issues);
    let written = serde_json::to_value(validation.document.unwrap()).unwrap();
    assert_eq!(written["entry"], sides());
}

#[test]
fn a_leg_no_side_opens_is_refused_at_the_leg() {
    let validation = with_sides(|doc| doc["entry"]["sides"][1]["open"] = json!(["pe_short"]));
    assert!(
        issue(&validation, "E_LEG_NO_SIDE", "/legs/0"),
        "{:?}",
        validation.issues
    );
    assert!(issue(
        &validation,
        "E_LEG_TWO_SIDES",
        "/entry/sides/1/open/0"
    ));
}

#[test]
fn a_leg_two_sides_open_is_refused_where_the_second_names_it() {
    let validation = with_sides(|doc| {
        doc["entry"]["sides"][0]["open"] = json!(["pe_short", "ce_short"]);
    });
    assert!(
        issue(&validation, "E_LEG_TWO_SIDES", "/entry/sides/1/open/0"),
        "{:?}",
        validation.issues
    );
    assert!(!validation.issues.iter().any(|i| i.code == "E_LEG_NO_SIDE"));
}

#[test]
fn a_side_opens_legs_of_legs_and_at_least_one() {
    let unknown = with_sides(|doc| doc["entry"]["sides"][0]["open"] = json!(["nobody"]));
    assert!(issue(&unknown, "E_LEG_ID", "/entry/sides/0/open/0"));
    let lazy = with_sides(|doc| {
        let mut later = doc["legs"][1].clone();
        later["id"] = json!("pe_later");
        doc["lazy_legs"] = json!([later]);
        doc["entry"]["sides"][0]["open"] = json!(["pe_short", "pe_later"]);
    });
    assert!(
        issue(&lazy, "E_LEG_ID", "/entry/sides/0/open/1"),
        "{:?}",
        lazy.issues
    );
    let empty = with_sides(|doc| doc["entry"]["sides"][0]["open"] = json!([]));
    assert!(issue(&empty, "E_TYPE", "/entry/sides/0/open"));
    let none = with_sides(|doc| doc["entry"]["sides"] = json!([]));
    assert!(issue(&none, "E_TYPE", "/entry/sides"), "{:?}", none.issues);
}

#[test]
fn a_sides_entry_waits_in_a_range_and_refuses_a_leg_s_momentum() {
    let at = with_sides(|doc| doc["timing"]["entry"] = json!({ "at": "09:30:00" }));
    assert!(issue(&at, "E_ENTRY_WINDOW", "/entry"), "{:?}", at.issues);
    let momentum = with_sides(|doc| {
        doc["legs"][0]["momentum"] = json!({ "type": "points_up", "value": 5 });
    });
    assert!(issue(&momentum, "E_ENTRY_KIND", "/legs/0/momentum"));
}

#[test]
fn each_side_s_expression_is_a_condition_checked_at_its_own_path() {
    let number = with_sides(|doc| doc["entry"]["sides"][1]["expr"] = json!("spot + 5"));
    assert!(
        issue(&number, "E_EXPR_TYPE", "/entry/sides/1/expr"),
        "{:?}",
        number.issues
    );
    let broken = with_sides(|doc| doc["entry"]["sides"][0]["expr"] = json!("spot <"));
    assert!(issue(&broken, "E_EXPR_PARSE", "/entry/sides/0/expr"));
    let unknown = with_sides(|doc| doc["entry"]["sides"][0]["nope"] = json!(1));
    assert!(issue(&unknown, "E_UNKNOWN_FIELD", "/entry/sides/0/nope"));
    let none = with_sides(|doc| doc["entry"]["max_entries"] = json!(0));
    assert!(issue(&none, "E_TYPE", "/entry/max_entries"));
}

#[test]
fn a_parameter_sets_a_side_s_numbers_and_its_sweep_is_checked_against_them() {
    let factor = "straddle(\"atm\") > param(\"k\") * lowest(straddle(\"atm\"), 30m)";
    let swept = with_sides(|doc| {
        doc["parameters"]["k"] = json!({ "value": 1.1, "sweep": { "values": [1.05, 1.1, 1.2] } });
        doc["parameters"]["most"] = json!({ "value": 2 });
        doc["entry"]["sides"][1]["expr"] = json!(factor);
        doc["entry"]["max_entries"] = json!({ "param": "most" });
    });
    assert!(swept.valid(), "{:?}", swept.issues);
    let average = "spot > sma(spot, param(\"fast\"))";
    let refused = with_sides(|doc| {
        doc["parameters"]["fast"] = json!({ "value": 5, "sweep": { "values": [5, 0] } });
        doc["entry"]["sides"][1]["expr"] = json!(average);
    });
    assert!(
        issue(&refused, "E_PARAM_TYPE", "/parameters/fast/sweep"),
        "{:?}",
        refused.issues
    );
}
