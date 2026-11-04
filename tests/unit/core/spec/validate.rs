use super::*;
use crate::spec::support::{EXAMPLE_A, codes, edited, found};
use serde_json::json;

fn only(validation: &Validation) -> Vec<(String, String)> {
    codes(validation)
}

#[test]
fn example_a_is_valid_with_no_issue() {
    let validation = validate(EXAMPLE_A);
    assert_eq!(validation.issues, []);
    assert!(validation.valid());
    assert!(validation.document.is_some());
}

#[test]
fn text_that_is_not_json_is_e_type_at_the_root_naming_the_byte() {
    let validation = validate("{\"schema_version\": 1,");
    assert_eq!(only(&validation), [("E_TYPE".to_string(), String::new())]);
    assert_eq!(
        validation.issues[0].message,
        "not JSON: expected a key at byte 21"
    );
    assert!(!validation.valid());
}

#[test]
fn a_session_must_start_before_it_ends() {
    let validation =
        edited(|doc| doc["session"] = json!({ "start": "15:30:00", "end": "09:15:00" }));
    assert!(found(&validation, "E_SESSION", "/session"));
}

#[test]
fn times_are_ordered_inside_the_session() {
    let late = edited(|doc| doc["timing"]["entry"] = json!({ "at": "15:15:00" }));
    assert_eq!(
        only(&late),
        [("E_TIME_ORDER".to_string(), "/timing/entry/at".to_string())]
    );
    let reversed =
        edited(|doc| doc["timing"]["entry"] = json!({ "between": ["10:30:00", "09:20:00"] }));
    assert!(found(&reversed, "E_TIME_ORDER", "/timing/entry/between"));
    let outside = edited(|doc| {
        doc["timing"]["entry"] = json!({ "at": "09:10:00" });
        doc["timing"]["no_reentry_after"] = json!("15:30:00");
    });
    assert_eq!(
        only(&outside),
        [
            ("E_TIME_ORDER".to_string(), "/timing/entry/at".to_string()),
            (
                "E_TIME_ORDER".to_string(),
                "/timing/no_reentry_after".to_string()
            ),
        ]
    );
    let no_exit = edited(|doc| doc["timing"]["exit_time"] = json!(null));
    assert!(found(&no_exit, "E_TIME_ORDER", "/timing/exit_time"));
}

#[test]
fn a_time_parameter_is_ordered_at_its_value() {
    let validation = edited(|doc| {
        doc["parameters"]["entry_time"] = json!({ "value": "15:20:00", "sweep": null });
        doc["timing"]["entry"] = json!({ "at": { "param": "entry_time" } });
    });
    assert!(found(&validation, "E_TIME_ORDER", "/timing/entry/at"));
}

#[test]
fn a_waiting_entry_with_at_is_e_entry_window() {
    let validation =
        edited(|doc| doc["legs"][0]["momentum"] = json!({ "type": "pct_up", "value": 10 }));
    assert_eq!(
        only(&validation),
        [("E_ENTRY_WINDOW".to_string(), "/legs/0/momentum".to_string())]
    );
    let ranged = edited(|doc| {
        doc["legs"][0]["momentum"] = json!({ "type": "pct_up", "value": 10 });
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", "10:30:00"] });
    });
    assert!(ranged.valid(), "{:?}", ranged.issues);
}

#[test]
fn legs_are_one_to_ten_with_ids_named_once() {
    let none = edited(|doc| doc["legs"] = json!([]));
    assert!(found(&none, "E_NO_LEGS", "/legs"));
    let many = edited(|doc| {
        let leg = doc["legs"][0].clone();
        doc["legs"] = json!(
            (0..11)
                .map(|n| {
                    let mut leg = leg.clone();
                    leg["id"] = json!(format!("leg{n}"));
                    leg
                })
                .collect::<Vec<_>>()
        );
    });
    assert_eq!(
        only(&many),
        [("E_TOO_MANY_LEGS".to_string(), "/legs".to_string())]
    );
    let twice = edited(|doc| doc["legs"][1]["id"] = json!("ce_short"));
    assert_eq!(
        only(&twice),
        [("E_LEG_ID".to_string(), "/legs/1/id".to_string())]
    );
    let empty = edited(|doc| doc["legs"][0]["id"] = json!(""));
    assert!(found(&empty, "E_LEG_ID", "/legs/0/id"));
}

#[test]
fn an_option_leg_on_a_stock_is_e_stock_option() {
    let validation = edited(|doc| doc["underlying"] = json!({ "type": "stock", "symbol": "M&M" }));
    assert_eq!(
        only(&validation),
        [
            (
                "E_STOCK_OPTION".to_string(),
                "/legs/0/instrument".to_string()
            ),
            (
                "E_STOCK_OPTION".to_string(),
                "/legs/1/instrument".to_string()
            ),
        ]
    );
}

#[test]
fn the_slippage_percentage_is_never_negative_and_unset_is_a_warning() {
    let negative = edited(|doc| doc["slippage"]["pct_of_premium"] = json!(-0.5));
    assert_eq!(
        only(&negative),
        [(
            "E_SLIPPAGE".to_string(),
            "/slippage/pct_of_premium".to_string()
        )]
    );
    let unset = edited(|doc| doc["slippage"]["pct_of_premium"] = json!(null));
    assert_eq!(
        only(&unset),
        [(
            "W_SLIPPAGE_UNSET".to_string(),
            "/slippage/pct_of_premium".to_string()
        )]
    );
    assert!(unset.valid());
    assert!(unset.document.is_some());
}

#[test]
fn a_negative_percentage_of_the_entry_is_refused() {
    let validation = edited(|doc| {
        doc["legs"][1]["risk"]["target"] = json!({ "type": "pct", "value": -5 });
        doc["legs"][0]["momentum"] = json!({ "type": "pct_down", "value": -1 });
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", "10:30:00"] });
    });
    assert_eq!(
        only(&validation),
        [
            ("E_TYPE".to_string(), "/legs/0/momentum".to_string()),
            ("E_TYPE".to_string(), "/legs/1/risk/target".to_string()),
        ]
    );
}

fn equity_leg(doc: &mut serde_json::Value) {
    doc["underlying"] = json!({ "type": "stock", "symbol": "M&M" });
    doc["legs"].as_array_mut().unwrap().truncate(1);
    doc["legs"][0]["instrument"] = json!({ "type": "equity" });
    doc["legs"][0]["strike"] = serde_json::Value::Null;
}

#[test]
fn a_dte_filter_on_an_equity_only_strategy_saves_with_a_warning_at_the_filter() {
    let validation = edited(equity_leg);
    assert!(validation.valid(), "{:?}", validation.issues);
    assert!(found(&validation, "W_DTE_NO_EXPIRY", "/filters/dte"));
    let free = edited(|doc| {
        equity_leg(doc);
        doc["filters"]["dte"] = serde_json::Value::Null;
    });
    assert!(!found(&free, "W_DTE_NO_EXPIRY", "/filters/dte"));
    let future = edited(|doc| {
        equity_leg(doc);
        doc["legs"][0]["instrument"] = json!({ "type": "future", "slot": "current" });
    });
    assert!(!found(&future, "W_DTE_NO_EXPIRY", "/filters/dte"));
}
