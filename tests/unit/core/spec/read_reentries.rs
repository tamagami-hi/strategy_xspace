use crate::spec::read_params::defaults;
use crate::spec::resolve::resolve;
use crate::spec::schema::schema;
use crate::spec::series::{Series, columns, series};
use crate::spec::support::{edited, example_a};
use crate::spec::validate::{Validation, validate};
use serde_json::{Value, json};

fn issue(validation: &Validation, code: &str, path: &str) -> bool {
    validation
        .issues
        .iter()
        .any(|issue| issue.code == code && issue.path == path)
}

fn written(validation: &Validation) -> Value {
    let document = validation.document.as_ref().unwrap_or_else(|| {
        panic!("{:?}", validation.issues);
    });
    serde_json::to_value(document).unwrap()
}

fn lazy_leg(id: &str) -> Value {
    let mut leg = example_a()["legs"][1].clone();
    leg["id"] = json!(id);
    leg["risk"]["stop_loss"] = Value::Null;
    leg["reentry"] = Value::Null;
    leg
}

fn with_hedge(edit: impl FnOnce(&mut Value)) -> Validation {
    edited(|doc| {
        doc["lazy_legs"] = json!([lazy_leg("hedge")]);
        doc["legs"][0]["on_stop_loss"] = json!({ "open_lazy": ["hedge"] });
        edit(doc);
    })
}

#[test]
fn every_re_entry_type_reads_and_writes_back_as_it_was_given() {
    for kind in [
        "re_asap",
        "re_asap_reverse",
        "re_cost",
        "re_cost_reverse",
        "re_momentum",
        "re_momentum_reverse",
    ] {
        let reentry = json!({ "on": "both", "type": kind, "max_count": 2 });
        let validation = edited(|doc| doc["legs"][0]["reentry"] = reentry.clone());
        assert_eq!(written(&validation)["legs"][0]["reentry"], reentry);
    }
}

#[test]
fn a_re_entry_of_no_known_type_names_the_six_it_could_be() {
    let validation = edited(|doc| doc["legs"][0]["reentry"]["type"] = json!("re_soon"));
    let messages: Vec<&str> = validation
        .issues
        .iter()
        .map(|issue| issue.message.as_str())
        .collect();
    assert_eq!(
        messages,
        [
            "re_soon is not one of re_asap, re_asap_reverse, re_cost, re_cost_reverse, re_momentum, re_momentum_reverse"
        ]
    );
}

#[test]
fn a_lazy_leg_reads_in_the_shape_of_a_leg_and_a_leg_s_events_name_it() {
    let validation = with_hedge(|doc| {
        doc["legs"][1]["on_target"] = json!({ "open_lazy": ["hedge"] });
    });
    let value = written(&validation);
    assert_eq!(value["lazy_legs"][0]["id"], "hedge");
    assert_eq!(
        value["lazy_legs"][0]["strike"],
        json!({ "type": "strike_type", "selection": "ATM" })
    );
    assert_eq!(
        value["legs"][0]["on_stop_loss"],
        json!({ "open_lazy": ["hedge"] })
    );
    assert_eq!(
        value["legs"][1]["on_target"],
        json!({ "open_lazy": ["hedge"] })
    );
    assert_eq!(value["legs"][1]["on_stop_loss"], json!({ "open_lazy": [] }));
}

#[test]
fn an_event_naming_no_lazy_leg_is_an_unknown_id_where_it_stands() {
    let validation = with_hedge(|doc| {
        doc["legs"][1]["on_target"] = json!({ "open_lazy": ["ce_short"] });
    });
    assert!(
        issue(&validation, "E_LEG_ID", "/legs/1/on_target/open_lazy/0"),
        "{:?}",
        validation.issues
    );
    assert!(validation.document.is_none());
}

#[test]
fn a_leg_id_is_named_once_across_legs_and_lazy_legs() {
    let validation = edited(|doc| doc["lazy_legs"] = json!([lazy_leg("ce_short")]));
    assert!(
        issue(&validation, "E_LEG_ID", "/lazy_legs/0/id"),
        "{:?}",
        validation.issues
    );
}

#[test]
fn ten_legs_is_the_limit_with_the_lazy_ones_counted() {
    let of = |legs: usize, lazy: usize| {
        edited(|doc| {
            let lazy_legs: Vec<Value> = (0..lazy).map(|n| lazy_leg(&format!("z{n}"))).collect();
            let list: Vec<Value> = (0..legs).map(|n| lazy_leg(&format!("a{n}"))).collect();
            doc["legs"] = json!(list);
            doc["lazy_legs"] = json!(lazy_legs);
        })
    };
    assert!(issue(&of(6, 5), "E_TOO_MANY_LEGS", "/legs"));
    let ten = of(6, 4);
    assert!(ten.valid(), "{:?}", ten.issues);
}

#[test]
fn no_legs_is_refused_only_when_there_is_no_lazy_leg_either() {
    let none = edited(|doc| doc["legs"] = json!([]));
    assert!(issue(&none, "E_NO_LEGS", "/legs"));
    let lazy = edited(|doc| {
        doc["legs"] = json!([]);
        doc["lazy_legs"] = json!([lazy_leg("hedge")]);
    });
    assert!(lazy.valid(), "{:?}", lazy.issues);
}

#[test]
fn a_lazy_leg_is_checked_as_a_leg_at_its_own_path_but_may_wait_on_momentum() {
    let wrong = edited(|doc| {
        let mut leg = lazy_leg("hedge");
        leg["instrument"] = json!({ "type": "future", "slot": "current" });
        doc["lazy_legs"] = json!([leg]);
    });
    assert!(
        issue(&wrong, "E_STRIKE_FOR_NON_OPTION", "/lazy_legs/0/strike"),
        "{:?}",
        wrong.issues
    );
    let waits = edited(|doc| {
        let mut leg = lazy_leg("hedge");
        leg["momentum"] = json!({ "type": "points_up", "value": 500 });
        doc["lazy_legs"] = json!([leg]);
    });
    assert!(waits.valid(), "{:?}", waits.issues);
}

#[test]
fn an_overall_re_entry_reads_and_needs_an_overall_rule_to_follow() {
    let rule = json!({ "on": "stop_loss", "type": "re_asap_reverse", "max_count": 1 });
    let validation = edited(|doc| doc["overall_reentry"] = rule.clone());
    assert_eq!(written(&validation)["overall_reentry"], rule);
    let alone = edited(|doc| {
        doc["overall_risk"] = Value::Null;
        doc["overall_reentry"] = rule.clone();
    });
    assert!(
        issue(&alone, "E_TYPE", "/overall_reentry"),
        "{:?}",
        alone.issues
    );
}

#[test]
fn a_parameter_stands_in_a_lazy_leg_and_in_the_overall_re_entry() {
    let validation = edited(|doc| {
        doc["parameters"]["times"] = json!({ "value": 2 });
        doc["parameters"]["size"] = json!({ "value": 3 });
        let mut leg = lazy_leg("hedge");
        leg["lots"] = json!({ "param": "size" });
        doc["lazy_legs"] = json!([leg]);
        doc["overall_reentry"] =
            json!({ "on": "both", "type": "re_asap", "max_count": { "param": "times" } });
    });
    assert!(validation.valid(), "{:?}", validation.issues);
    let document = validation.document.unwrap();
    let resolved = resolve(&document, &defaults(&document.parameters)).unwrap();
    let value = serde_json::to_value(&resolved).unwrap();
    assert_eq!(value["overall_reentry"]["max_count"], 2);
    assert_eq!(value["lazy_legs"][0]["lots"], 3);
}

#[test]
fn a_document_saved_before_lazy_legs_and_overall_re_entry_has_none_of_them() {
    let mut doc = example_a();
    for leg in 0..2 {
        let keys = doc["legs"][leg].as_object_mut().unwrap();
        keys.remove("on_stop_loss");
        keys.remove("on_target");
    }
    let keys = doc.as_object_mut().unwrap();
    keys.remove("lazy_legs");
    keys.remove("overall_reentry");
    let validation = validate(&doc.to_string());
    assert!(validation.valid(), "{:?}", validation.issues);
    let document = validation.document.unwrap();
    assert!(document.lazy_legs.is_empty());
    assert_eq!(document.overall_reentry, None);
    for leg in &document.legs {
        assert!(leg.on_stop_loss.open_lazy.is_empty());
        assert!(leg.on_target.open_lazy.is_empty());
    }
}

#[test]
fn a_lazy_leg_s_check_on_shows_in_the_series_and_its_columns_are_opened() {
    let validation = edited(|doc| {
        let mut leg = lazy_leg("hedge");
        leg["risk"]["check_on"] = json!({ "type": "candle_close", "timeframe": "5m" });
        doc["lazy_legs"] = json!([leg]);
    });
    let document = validation.document.unwrap();
    let found = series(&document);
    assert!(
        found.iter().any(|one| matches!(one, Series::Bars(_))),
        "{found:?}"
    );
    let only_lazy = edited(|doc| {
        doc["legs"] = json!([]);
        doc["lazy_legs"] = json!([lazy_leg("hedge")]);
    });
    assert!(!columns(&only_lazy.document.unwrap()).is_empty());
}

#[test]
fn the_schema_shows_lazy_legs_as_legs_and_the_six_re_entry_types() {
    let schema = schema();
    let kinds = &schema["$defs"]["ReentryKind"]["enum"];
    assert_eq!(kinds.as_array().map(Vec::len), Some(6));
    let lazy = &schema["properties"]["lazy_legs"];
    assert_eq!(lazy["items"]["$ref"], "#/$defs/Leg");
    let events = &schema["$defs"]["Leg"]["properties"]["on_stop_loss"];
    assert_eq!(events["$ref"], "#/$defs/OnEvent");
    assert!(schema["$defs"]["OnEvent"]["properties"]["open_lazy"].is_object());
    let required = schema["required"].as_array().unwrap();
    assert!(!required.iter().any(|key| key == "lazy_legs"));
}
