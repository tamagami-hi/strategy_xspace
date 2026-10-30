use super::*;

#[test]
fn numbers_keep_their_text_so_decimals_stay_exact() {
    let read = parse(r#"{"a": 0.5, "b": 12.3456789, "c": -600000, "d": 1e2, "e": 0.10}"#).unwrap();
    let Json::Object(members) = read else {
        panic!("an object")
    };
    let texts: Vec<&Json> = members.iter().map(|(_, value)| value).collect();
    assert_eq!(
        texts,
        [
            &Json::Number("0.5".to_string()),
            &Json::Number("12.3456789".to_string()),
            &Json::Number("-600000".to_string()),
            &Json::Number("1e2".to_string()),
            &Json::Number("0.10".to_string()),
        ]
    );
}

#[test]
fn every_kind_of_value_reads_and_members_keep_their_order() {
    let read =
        parse(r#" { "z": [true, false, null], "a": "x\"\\\/\n\u00e9\ud83d\ude00", "m": {} } "#)
            .unwrap();
    assert_eq!(
        read,
        Json::Object(vec![
            (
                "z".to_string(),
                Json::Array(vec![Json::Bool(true), Json::Bool(false), Json::Null])
            ),
            ("a".to_string(), Json::String("x\"\\/\né😀".to_string())),
            ("m".to_string(), Json::Object(vec![])),
        ])
    );
}

#[test]
fn a_key_named_twice_is_kept_twice_for_the_reader_to_refuse() {
    let read = parse(r#"{"a": 1, "a": 2}"#).unwrap();
    assert_eq!(
        read,
        Json::Object(vec![
            ("a".to_string(), Json::Number("1".to_string())),
            ("a".to_string(), Json::Number("2".to_string())),
        ])
    );
}

#[test]
fn malformed_text_is_refused_at_its_offset_with_what_was_expected() {
    let cases = [
        ("", 0, "a value"),
        ("{\"a\" 1}", 5, "':'"),
        ("[1, 2", 5, "',' or ']'"),
        ("{\"a\": 01}", 7, "',' or '}'"),
        ("1.", 2, "a digit after '.'"),
        ("-", 1, "a digit"),
        ("\"open", 5, "a closing '\"'"),
        ("\"\\x\"", 2, "an escape"),
        ("\"\\ud83d\"", 7, "a low surrogate"),
        ("[1] 2", 4, "the end of the document"),
        ("tru", 0, "true"),
        ("{1: 2}", 1, "a key"),
    ];
    for (text, offset, expected) in cases {
        assert_eq!(parse(text), Err(JsonError { offset, expected }), "{text}");
    }
}

#[test]
fn nesting_past_64_levels_is_refused() {
    let deep = format!("{}{}", "[".repeat(65), "]".repeat(65));
    assert_eq!(
        parse(&deep).unwrap_err().expected,
        "at most 64 levels of nesting"
    );
    let fine = format!("{}{}", "[".repeat(64), "]".repeat(64));
    assert!(parse(&fine).is_ok());
}

#[test]
fn kinds_are_named_for_messages() {
    assert_eq!(Json::Null.kind(), "null");
    assert_eq!(Json::Number("1".into()).kind(), "a number");
    assert_eq!(Json::Object(vec![]).kind(), "an object");
}
