use crate::spec::document::{Entry, OverallLevel};
use crate::spec::read_params::defaults;
use crate::spec::resolve::resolve;
use crate::spec::schema::schema;
use crate::spec::support::edited;
use crate::spec::validate::Validation;
use crate::spec::values::{ParamOr, ParamValue, Percent};
use serde_json::{Value, json};

const PER_PERCENT: i64 = 10_000_000;

fn issue(validation: &Validation, code: &str, path: &str) -> bool {
    validation
        .issues
        .iter()
        .any(|issue| issue.code == code && issue.path == path)
}

fn sides(books: Option<&str>, stops: [Option<Value>; 2]) -> Value {
    let [put, call] = stops;
    let mut put_side = json!({ "expr": "spot < 24960", "open": ["pe_short"] });
    let mut call_side = json!({ "expr": "spot > 25050", "open": ["ce_short"] });
    for (side, stop) in [(&mut put_side, put), (&mut call_side, call)] {
        if let Some(stop) = stop {
            side["stop_loss"] = stop;
        }
    }
    let mut entry = json!({
        "type": "condition_sides", "max_entries": 2, "sides": [put_side, call_side]
    });
    if let Some(books) = books {
        entry["books"] = json!(books);
    }
    entry
}

fn premium(value: i64) -> Value {
    json!({ "type": "premium_pct", "value": value })
}

fn with_entry(entry: Value, edit: impl FnOnce(&mut Value)) -> Validation {
    edited(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:30:00", "12:00:00"] });
        doc["entry"] = entry;
        edit(doc);
    })
}

fn stops_of(validation: Validation) -> Vec<Option<OverallLevel>> {
    let document = validation.document.unwrap();
    let Entry::ConditionSides { sides, .. } = &document.entry else {
        panic!("{:?}", document.entry);
    };
    sides.iter().map(|side| side.stop_loss.clone()).collect()
}

#[test]
fn a_side_s_own_stop_reads_as_the_overall_stop_does_and_writes_back() {
    let mtm = json!({ "type": "mtm", "value_paise": -90_000 });
    let entry = sides(Some("per_side"), [Some(premium(50)), Some(mtm)]);
    let validation = with_entry(entry.clone(), |_| {});
    assert!(validation.valid(), "{:?}", validation.issues);
    let written = serde_json::to_value(validation.document.as_ref().unwrap()).unwrap();
    assert_eq!(written["entry"], entry);
    assert_eq!(
        stops_of(validation),
        [
            Some(OverallLevel::PremiumPct {
                value: ParamOr::Literal(Percent(50 * PER_PERCENT))
            }),
            Some(OverallLevel::Mtm {
                value_paise: ParamOr::Literal(-90_000)
            }),
        ]
    );
}

#[test]
fn a_side_without_a_stop_or_with_a_null_one_keeps_the_overall_stop_and_writes_none() {
    let entry = sides(Some("per_side"), [Some(premium(50)), Some(Value::Null)]);
    let validation = with_entry(entry, |_| {});
    assert!(validation.valid(), "{:?}", validation.issues);
    let written = serde_json::to_value(validation.document.as_ref().unwrap()).unwrap();
    let call = written["entry"]["sides"][1].as_object().unwrap();
    assert!(!call.contains_key("stop_loss"), "{call:?}");
    assert_eq!(stops_of(validation)[1], None);
    let none = with_entry(sides(Some("per_side"), [None, None]), |_| {});
    assert_eq!(stops_of(none), [None, None]);
}

#[test]
fn a_side_s_own_stop_under_one_shared_book_or_on_one_side_is_per_side_only() {
    for books in [None, Some("shared")] {
        let entry = sides(books, [None, Some(premium(75))]);
        let validation = with_entry(entry, |_| {});
        assert!(
            issue(&validation, "E_PER_SIDE_ONLY", "/entry/sides/1/stop_loss"),
            "{:?}",
            validation.issues
        );
        assert!(!issue(
            &validation,
            "E_PER_SIDE_ONLY",
            "/entry/sides/0/stop_loss"
        ));
        assert!(!validation.valid());
    }
    let mut alone = sides(Some("per_side"), [Some(premium(50)), None]);
    alone["sides"].as_array_mut().unwrap().truncate(1);
    let one = with_entry(alone, |doc| {
        doc["legs"]
            .as_array_mut()
            .unwrap()
            .retain(|leg| leg["id"] == "pe_short");
    });
    assert!(
        issue(&one, "E_PER_SIDE_ONLY", "/entry/sides/0/stop_loss"),
        "{:?}",
        one.issues
    );
    assert_eq!(one.issues.len(), 1, "{:?}", one.issues);
}

#[test]
fn a_side_s_own_stop_needs_an_overall_risk_to_judge_it_and_a_positive_percentage() {
    let entry = sides(Some("per_side"), [Some(premium(50)), None]);
    let unjudged = with_entry(entry.clone(), |doc| doc["overall_risk"] = Value::Null);
    assert!(
        issue(&unjudged, "E_TYPE", "/entry/sides/0/stop_loss"),
        "{:?}",
        unjudged.issues
    );
    let zero = with_entry(sides(Some("per_side"), [Some(premium(0)), None]), |_| {});
    assert!(
        issue(&zero, "E_TYPE", "/entry/sides/0/stop_loss/value"),
        "{:?}",
        zero.issues
    );
    let unknown = with_entry(entry, |doc| {
        doc["entry"]["sides"][0]["stop_loss"] = json!({ "type": "pct", "value": 50 });
    });
    assert!(
        issue(&unknown, "E_TYPE", "/entry/sides/0/stop_loss/type"),
        "{:?}",
        unknown.issues
    );
}

#[test]
fn a_parameter_sets_a_side_s_own_stop() {
    let validation = with_entry(sides(Some("per_side"), [None, None]), |doc| {
        doc["parameters"]["call_stop"] =
            json!({ "value": 75, "sweep": { "values": [50, 75, 100] } });
        doc["entry"]["sides"][1]["stop_loss"] =
            json!({ "type": "premium_pct", "value": { "param": "call_stop" } });
    });
    assert!(validation.valid(), "{:?}", validation.issues);
    let document = validation.document.unwrap();
    let mut values = defaults(&document.parameters);
    values.insert("call_stop".to_string(), ParamValue::Number("100".into()));
    let fixed = resolve(&document, &values).unwrap();
    let Entry::ConditionSides { sides, .. } = &fixed.entry else {
        panic!("{:?}", fixed.entry);
    };
    assert_eq!(
        sides[1].stop_loss,
        Some(OverallLevel::PremiumPct {
            value: ParamOr::Literal(Percent(100 * PER_PERCENT))
        })
    );
    assert_eq!(sides[0].stop_loss, None);
}

#[test]
fn the_schema_lists_a_side_s_own_stop_as_optional() {
    let schema = schema();
    let side = &schema["$defs"]["EntrySide"];
    assert!(side["properties"]["stop_loss"].is_object(), "{side}");
    assert_eq!(side["required"], json!(["expr", "open"]));
}

#[test]
fn a_side_s_positive_mtm_stop_is_refused_as_the_overall_one_is() {
    let profit = json!({ "type": "mtm", "value_paise": 90_000 });
    let validation = with_entry(sides(Some("per_side"), [None, Some(profit)]), |_| {});
    assert!(
        issue(
            &validation,
            "E_TYPE",
            "/entry/sides/1/stop_loss/value_paise"
        ),
        "{:?}",
        validation.issues
    );
}
