use super::*;
use time::macros::time;

#[test]
fn a_percentage_prints_as_its_exact_decimal() {
    assert_eq!(Percent(250_000_000).text(), "25");
    assert_eq!(Percent(5_000_000).text(), "0.5");
    assert_eq!(Percent(123_450_000).text(), "12.345");
    assert_eq!(Percent(1).text(), "0.0000001");
    assert_eq!(Percent(-5_000_000).text(), "-0.5");
    assert_eq!(serde_json::to_string(&Percent(250_000_000)).unwrap(), "25");
    assert_eq!(serde_json::to_string(&Percent(5_000_000)).unwrap(), "0.5");
}

#[test]
fn a_parameter_reference_serializes_as_it_was_written() {
    let param: ParamOr<Percent> = ParamOr::Param("sl_pct".to_string());
    assert_eq!(
        serde_json::to_string(&param).unwrap(),
        r#"{"param":"sl_pct"}"#
    );
    let literal = ParamOr::Literal(Clock(time!(09:20:00)));
    assert_eq!(serde_json::to_string(&literal).unwrap(), r#""09:20:00""#);
    let values = [
        ParamValue::Number("0.5".to_string()),
        ParamValue::Text("09:20:00".to_string()),
    ];
    assert_eq!(
        serde_json::to_string(&values).unwrap(),
        r#"[0.5,"09:20:00"]"#
    );
}

#[test]
fn a_reference_resolves_from_the_values_given_and_not_without_them() {
    let values = ParamValues::from([("lots".to_string(), ParamValue::Number("3".to_string()))]);
    let read = |value: &ParamValue| match value {
        ParamValue::Number(text) => text.parse::<u32>().ok(),
        ParamValue::Text(_) => None,
    };
    assert_eq!(
        ParamOr::Param("lots".to_string()).resolve(&values, read),
        Some(3)
    );
    assert_eq!(
        ParamOr::Param("other".to_string()).resolve(&values, read),
        None
    );
    assert_eq!(ParamOr::Literal(7).resolve(&values, read), Some(7));
    assert_eq!(ParamOr::<u32>::Param("lots".to_string()).literal(), None);
}
