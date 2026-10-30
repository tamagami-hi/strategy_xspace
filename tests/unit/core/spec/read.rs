use super::*;
use crate::spec::json::parse;

fn codes(reader: &Reader) -> Vec<(&'static str, String)> {
    reader
        .issues
        .iter()
        .map(|issue| (issue.code, issue.path.clone()))
        .collect()
}

#[test]
fn an_object_refuses_unknown_and_twice_named_keys_and_unbuilt_ones_with_a_value() {
    let json = parse(r#"{"a": 1, "zz": 2, "a": 3, "later": {"x": 1}, "empty": null}"#).unwrap();
    let mut reader = Reader::default();
    let later = [
        unbuilt("later", Empty::Null, "B5"),
        unbuilt("empty", Empty::List, "B5"),
    ];
    let fields = reader
        .object(&json, &Pointer::root(), &["a"], &later)
        .unwrap();
    assert_eq!(fields.find("a"), Some(&Json::Number("1".to_string())));
    assert_eq!(
        codes(&reader),
        [
            ("E_UNKNOWN_FIELD", "/zz".to_string()),
            ("E_TYPE", "/a".to_string()),
            ("E_TYPE", "/later".to_string()),
        ]
    );
    assert_eq!(
        reader.issues[2].message,
        "later is built in B5; leave it empty"
    );
}

#[test]
fn an_unbuilt_list_must_be_empty_and_lazy_legs_must_open_none() {
    let mut reader = Reader::default();
    let later = [
        unbuilt("lazy_legs", Empty::List, "B5"),
        unbuilt("on_stop_loss", Empty::NoLazyLegs, "B5"),
        unbuilt("on_target", Empty::NoLazyLegs, "B5"),
    ];
    let fine = parse(r#"{"lazy_legs": [], "on_stop_loss": {"open_lazy": []}, "on_target": null}"#)
        .unwrap();
    reader.object(&fine, &Pointer::root(), &[], &later).unwrap();
    assert!(reader.issues.is_empty());
    let used = parse(r#"{"lazy_legs": [{}], "on_stop_loss": {"open_lazy": ["x"]}}"#).unwrap();
    reader.object(&used, &Pointer::root(), &[], &later).unwrap();
    assert_eq!(
        codes(&reader),
        [
            ("E_TYPE", "/lazy_legs".to_string()),
            ("E_TYPE", "/on_stop_loss".to_string()),
        ]
    );
}

#[test]
fn typed_values_report_what_they_expected_and_found() {
    let mut reader = Reader::default();
    let at = Pointer::root().key("x");
    assert_eq!(
        reader.integer(&Json::Number("65".into()), &at, 1, 100),
        Some(65)
    );
    assert_eq!(reader.integer(&Json::Number("0".into()), &at, 1, 100), None);
    assert_eq!(
        reader.percent(&Json::Number("0.12345678".into()), &at),
        None
    );
    assert_eq!(reader.clock(&Json::String("9:20".into()), &at), None);
    assert_eq!(reader.string(&Json::Bool(true), &at), None);
    let messages: Vec<&str> = reader.issues.iter().map(|i| i.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "0 is not a whole number from 1 to 100",
            "0.12345678 has more than 7 decimal places",
            "9:20 is not a time HH:MM:SS",
            "expected a string, found a boolean",
        ]
    );
}

#[test]
fn a_parameter_reference_is_recorded_with_the_type_its_place_needs() {
    let mut reader = Reader::default();
    let at = Pointer::root().key("value");
    let json = parse(r#"{"param": "sl_pct"}"#).unwrap();
    let read = reader.param_or(&json, &at, UseKind::Percent, Reader::percent);
    assert_eq!(read, Some(ParamOr::Param("sl_pct".to_string())));
    assert_eq!(
        reader.uses,
        [ParamUse {
            name: "sl_pct".to_string(),
            kind: UseKind::Percent,
            path: at.clone(),
        }]
    );
    let literal = reader.param_or(
        &Json::Number("25".into()),
        &at,
        UseKind::Percent,
        Reader::percent,
    );
    assert_eq!(literal, Some(ParamOr::Literal(Percent(250_000_000))));
    let extra = parse(r#"{"param": "x", "y": 1}"#).unwrap();
    assert_eq!(
        reader.param_or(&extra, &at, UseKind::Clock, Reader::clock),
        None
    );
    assert_eq!(
        codes(&reader),
        [("E_UNKNOWN_FIELD", "/value/y".to_string())]
    );
    assert!(UseKind::Integer { min: 1, max: 2 }.same_type(UseKind::Integer { min: 0, max: 9 }));
    assert!(!UseKind::Percent.same_type(UseKind::Clock));
}

#[test]
fn a_tag_names_its_milestone_when_it_is_built_later() {
    let mut reader = Reader::default();
    let path = Pointer::root().key("entry");
    reader.unknown_tag(&path, "condition", &["at_time"], &[("condition", "B5")]);
    reader.unknown_tag(&path, "soon", &["at_time"], &[("condition", "B5")]);
    let messages: Vec<&str> = reader.issues.iter().map(|i| i.message.as_str()).collect();
    assert_eq!(
        messages,
        ["condition is built in B5", "soon is not one of at_time"]
    );
    assert_eq!(reader.issues[0].path, "/entry/type");
    assert_eq!(reader.tag(&Json::Null, &path), None);
}
