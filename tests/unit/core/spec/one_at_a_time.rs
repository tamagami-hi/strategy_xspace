use crate::spec::document::{OneAtATime, OneAtATimePick};
use crate::spec::read_params::defaults;
use crate::spec::resolve::resolve;
use crate::spec::schema::schema;
use crate::spec::support::{edited, example_a, found};
use crate::spec::validate::{Validation, validate};
use crate::spec::values::ParamOr;
use serde_json::{Value, json};

type Edit = Box<dyn Fn(&mut Value)>;

fn one(edit: impl FnOnce(&mut Value)) -> Validation {
    edited(|doc| {
        for leg in 0..2 {
            doc["legs"][leg]["reentry"] = Value::Null;
        }
        doc["one_at_a_time"] = json!({ "pick": "highest_premium", "max_entries": 10 });
        edit(doc);
    })
}

#[test]
fn one_position_at_a_time_reads_its_pick_and_its_cap_and_is_none_when_absent_or_null() {
    let validation = one(|_| {});
    assert!(validation.valid(), "{:?}", validation.issues);
    let read = validation.document.unwrap().one_at_a_time;
    let expected = OneAtATime {
        pick: OneAtATimePick::HighestPremium,
        max_entries: ParamOr::Literal(10),
    };
    assert_eq!(read, Some(expected.clone()));
    let text = serde_json::to_value(&expected).unwrap();
    assert_eq!(
        text,
        json!({ "pick": "highest_premium", "max_entries": 10 })
    );
    for absent in [Value::Null, json!("gone")] {
        let validation = one(|doc| match absent {
            Value::Null => doc["one_at_a_time"] = Value::Null,
            _ => drop(doc.as_object_mut().unwrap().remove("one_at_a_time")),
        });
        let document = validation.document.unwrap();
        assert_eq!(document.one_at_a_time, None);
        let written = serde_json::to_value(&document).unwrap();
        assert!(written.get("one_at_a_time").is_none());
    }
}

#[test]
fn an_unknown_pick_a_cap_of_nothing_or_an_unknown_key_is_refused_where_it_stands() {
    let cases = [
        (
            json!({ "pick": "lowest_premium", "max_entries": 2 }),
            "E_TYPE",
            "/one_at_a_time/pick",
        ),
        (
            json!({ "pick": "highest_premium", "max_entries": 0 }),
            "E_TYPE",
            "/one_at_a_time/max_entries",
        ),
        (
            json!({ "pick": "highest_premium" }),
            "E_TYPE",
            "/one_at_a_time/max_entries",
        ),
        (
            json!({ "pick": "highest_premium", "max_entries": 2, "sides": 1 }),
            "E_UNKNOWN_FIELD",
            "/one_at_a_time/sides",
        ),
    ];
    for (rule, code, path) in cases {
        let validation = one(|doc| doc["one_at_a_time"] = rule.clone());
        assert!(
            found(&validation, code, path),
            "{rule}: {:?}",
            validation.issues
        );
        assert!(validation.document.is_none());
    }
}

#[test]
fn a_cap_takes_a_parameter_resolved_for_a_run_and_a_swept_zero_is_refused() {
    let mut doc = example_a();
    for leg in 0..2 {
        doc["legs"][leg]["reentry"] = Value::Null;
    }
    doc["parameters"]["most"] = json!({ "value": 3, "sweep": { "from": 1, "to": 3, "step": 1 } });
    doc["one_at_a_time"] = json!({ "pick": "highest_premium", "max_entries": { "param": "most" } });
    let validation = validate(&doc.to_string());
    assert!(validation.valid(), "{:?}", validation.issues);
    let document = validation.document.unwrap();
    let resolved = resolve(&document, &defaults(&document.parameters)).unwrap();
    let cap = resolved.one_at_a_time.map(|rule| rule.max_entries);
    assert_eq!(cap, Some(ParamOr::Literal(3)));
    doc["parameters"]["most"]["sweep"] = json!({ "from": 0, "to": 3, "step": 1 });
    let validation = validate(&doc.to_string());
    assert!(
        found(&validation, "E_PARAM_TYPE", "/parameters/most/sweep"),
        "{:?}",
        validation.issues
    );
}

#[test]
fn a_leg_s_reentry_or_momentum_a_lazy_leg_a_waiting_entry_or_an_overall_reentry_is_refused() {
    let lazy = || {
        let mut leg = example_a()["legs"][1].clone();
        leg["id"] = json!("lazy_pe");
        leg["reentry"] = Value::Null;
        leg
    };
    let cases: [(Edit, &str); 5] = [
        (
            Box::new(|doc| {
                doc["legs"][1]["reentry"] =
                    json!({ "on": "stop_loss", "type": "re_asap", "max_count": 1 })
            }),
            "/legs/1/reentry",
        ),
        (
            Box::new(|doc| {
                doc["timing"]["entry"] = json!({ "between": ["09:20:00", "10:00:00"] });
                doc["legs"][0]["momentum"] = json!({ "type": "points_down", "value": 500 });
            }),
            "/legs/0/momentum",
        ),
        (
            Box::new(move |doc| doc["lazy_legs"] = json!([lazy()])),
            "/lazy_legs",
        ),
        (
            Box::new(|doc| {
                doc["timing"]["entry"] = json!({ "between": ["09:20:00", "14:00:00"] });
                doc["entry"] =
                    json!({ "type": "condition", "expr": "time >= 10:00:00", "max_entries": 1 });
            }),
            "/entry",
        ),
        (
            Box::new(|doc| {
                doc["overall_reentry"] =
                    json!({ "on": "stop_loss", "type": "re_asap", "max_count": 1 })
            }),
            "/overall_reentry",
        ),
    ];
    for (edit, path) in cases {
        let validation = one(|doc| edit(doc));
        assert!(
            found(&validation, "E_TYPE", path),
            "{path}: {:?}",
            validation.issues
        );
        assert!(validation.document.is_none(), "{path}");
        let without = edited(|doc| {
            for leg in 0..2 {
                doc["legs"][leg]["reentry"] = Value::Null;
            }
            edit(doc);
        });
        assert!(
            !found(&without, "E_TYPE", path),
            "{path}: {:?}",
            without.issues
        );
    }
    let range = one(|doc| doc["timing"]["entry"] = json!({ "between": ["09:20:00", "10:00:00"] }));
    assert!(range.valid(), "{:?}", range.issues);
}

#[test]
fn the_schema_offers_one_at_a_time_as_optional_with_its_pick_open_to_a_parameter() {
    let schema = schema();
    assert!(schema["properties"]["one_at_a_time"].is_object());
    let required = schema["required"].as_array().unwrap();
    assert!(!required.contains(&json!("one_at_a_time")));
    let rule = &schema["$defs"]["OneAtATime"];
    assert_eq!(rule["required"], json!(["max_entries", "pick"]));
    let pick = schema["$defs"]["OneAtATimePick"].to_string();
    assert!(
        pick.contains("highest_premium") && pick.contains("param"),
        "{pick}"
    );
}
