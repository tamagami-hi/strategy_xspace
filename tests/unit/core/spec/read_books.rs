use crate::spec::document::{Books, Entry};
use crate::spec::read_params::defaults;
use crate::spec::resolve::resolve;
use crate::spec::schema::schema;
use crate::spec::support::edited;
use crate::spec::validate::Validation;
use crate::spec::values::{ParamOr, ParamValue};
use serde_json::{Value, json};

const LADDER: &str = "spot > 25100";

fn issue(validation: &Validation, code: &str, path: &str) -> bool {
    validation
        .issues
        .iter()
        .any(|issue| issue.code == code && issue.path == path)
}

fn per_side() -> Value {
    json!({
        "type": "condition_sides", "max_entries": 2, "books": "per_side",
        "sides": [
            {
                "expr": "spot < 24960", "open": ["pe_short"], "max_entries": 1,
                "exit_conditions": [{ "expr": LADDER, "exit": "all" }]
            },
            { "expr": "spot > 25050", "open": ["ce_short"], "max_entries": 1 }
        ]
    })
}

fn with_entry(entry: Value, edit: impl FnOnce(&mut Value)) -> Validation {
    edited(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:30:00", "12:00:00"] });
        doc["entry"] = entry;
        edit(doc);
    })
}

#[test]
fn a_per_side_entry_reads_its_books_caps_and_exits_and_writes_them_back() {
    let validation = with_entry(per_side(), |_| {});
    assert!(validation.valid(), "{:?}", validation.issues);
    let document = validation.document.unwrap();
    let Entry::ConditionSides { books, sides, .. } = &document.entry else {
        panic!("{:?}", document.entry);
    };
    assert_eq!(*books, Books::PerSide);
    assert_eq!(sides[0].max_entries, Some(ParamOr::Literal(1)));
    assert_eq!(sides[0].exit_conditions[0].expr, LADDER);
    assert!(sides[1].exit_conditions.is_empty());
    let written = serde_json::to_value(&document).unwrap();
    assert_eq!(written["entry"], per_side());
}

#[test]
fn a_sides_entry_without_books_is_one_shared_book_and_writes_back_without_it() {
    let saved = json!({
        "type": "condition_sides", "max_entries": 2,
        "sides": [
            { "expr": "spot < 24960", "open": ["pe_short"] },
            { "expr": "spot > 25050", "open": ["ce_short"] }
        ]
    });
    let validation = with_entry(saved.clone(), |_| {});
    assert!(validation.valid(), "{:?}", validation.issues);
    let document = validation.document.unwrap();
    assert!(matches!(
        document.entry,
        Entry::ConditionSides {
            books: Books::Shared,
            ..
        }
    ));
    assert_eq!(serde_json::to_value(&document).unwrap()["entry"], saved);
    let mut named = saved;
    named["books"] = json!("shared");
    let shared = with_entry(named, |_| {});
    assert!(shared.valid(), "{:?}", shared.issues);
    assert_eq!(shared.document.unwrap(), document);
}

#[test]
fn a_side_s_own_cap_or_exits_in_one_shared_book_is_refused_at_its_path() {
    for books in [Value::Null, json!("shared")] {
        let mut entry = per_side();
        match &books {
            Value::Null => entry.as_object_mut().unwrap().remove("books"),
            other => entry
                .as_object_mut()
                .unwrap()
                .insert("books".into(), other.clone()),
        };
        let validation = with_entry(entry, |_| {});
        let refused = |path: &str| issue(&validation, "E_PER_SIDE_ONLY", path);
        assert!(
            refused("/entry/sides/0/max_entries"),
            "{:?}",
            validation.issues
        );
        assert!(refused("/entry/sides/0/exit_conditions"));
        assert!(refused("/entry/sides/1/max_entries"));
        assert!(!refused("/entry/sides/1/exit_conditions"));
        assert!(!validation.valid());
    }
}

#[test]
fn books_is_shared_or_per_side_and_a_side_s_fields_are_checked_where_they_stand() {
    let unknown = with_entry(per_side(), |doc| doc["entry"]["books"] = json!("each"));
    assert!(
        issue(&unknown, "E_TYPE", "/entry/books"),
        "{:?}",
        unknown.issues
    );
    let none = with_entry(per_side(), |doc| {
        doc["entry"]["sides"][1]["max_entries"] = json!(0);
    });
    assert!(issue(&none, "E_TYPE", "/entry/sides/1/max_entries"));
    let number = with_entry(per_side(), |doc| {
        doc["entry"]["sides"][0]["exit_conditions"][0]["expr"] = json!("spot + 5");
    });
    assert!(
        issue(
            &number,
            "E_EXPR_TYPE",
            "/entry/sides/0/exit_conditions/0/expr"
        ),
        "{:?}",
        number.issues
    );
    let scope = with_entry(per_side(), |doc| {
        doc["entry"]["sides"][0]["exit_conditions"][0]["exit"] = json!("one");
    });
    assert!(issue(
        &scope,
        "E_TYPE",
        "/entry/sides/0/exit_conditions/0/exit"
    ));
}

#[test]
fn a_parameter_sets_a_side_s_own_cap() {
    let validation = with_entry(per_side(), |doc| {
        doc["parameters"]["puts"] = json!({ "value": 1, "sweep": { "values": [1, 2] } });
        doc["entry"]["sides"][0]["max_entries"] = json!({ "param": "puts" });
    });
    assert!(validation.valid(), "{:?}", validation.issues);
    let document = validation.document.unwrap();
    let mut values = defaults(&document.parameters);
    values.insert("puts".to_string(), ParamValue::Number("2".into()));
    let fixed = resolve(&document, &values).unwrap();
    let Entry::ConditionSides { sides, books, .. } = &fixed.entry else {
        panic!("{:?}", fixed.entry);
    };
    assert_eq!(sides[0].max_entries, Some(ParamOr::Literal(2)));
    assert_eq!(*books, Books::PerSide);
}

#[test]
fn the_schema_lists_books_and_a_side_s_own_fields_as_optional() {
    let schema = schema();
    let sides = &schema["$defs"]["Entry"]["oneOf"][4];
    assert_eq!(sides["properties"]["type"]["const"], "condition_sides");
    assert!(sides["properties"]["books"].is_object(), "{sides}");
    let required: Vec<&str> = sides["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|key| key.as_str().unwrap())
        .collect();
    assert!(!required.contains(&"books"), "{required:?}");
    let side = &schema["$defs"]["EntrySide"];
    assert!(side["properties"]["max_entries"].is_object());
    assert!(side["properties"]["exit_conditions"].is_object());
    assert_eq!(side["required"], json!(["expr", "open"]));
}

#[test]
fn a_side_s_cap_naming_no_parameter_or_a_swept_zero_is_refused_not_capped() {
    let unknown = with_entry(per_side(), |doc| {
        doc["entry"]["sides"][0]["max_entries"] = json!({ "param": "nope" });
    });
    assert!(
        issue(&unknown, "E_PARAM_UNKNOWN", "/entry/sides/0/max_entries"),
        "{:?}",
        unknown.issues
    );
    let zero = with_entry(per_side(), |doc| {
        doc["parameters"]["puts"] = json!({ "value": 1, "sweep": { "values": [1, 0] } });
        doc["entry"]["sides"][0]["max_entries"] = json!({ "param": "puts" });
    });
    assert!(!zero.valid(), "{:?}", zero.issues);
    let text = with_entry(per_side(), |doc| {
        doc["parameters"]["puts"] = json!({ "value": "one" });
        doc["entry"]["sides"][0]["max_entries"] = json!({ "param": "puts" });
    });
    assert!(
        issue(&text, "E_PARAM_TYPE", "/parameters/puts/value"),
        "{:?}",
        text.issues
    );
}
