use super::*;

#[test]
fn a_percentage_is_parsed_exactly_to_parts_per_billion() {
    for (text, expected) in [
        ("5.50", 55_000_000),
        ("0.5", 5_000_000),
        ("1", 10_000_000),
        (" 6.25 ", 62_500_000),
        ("0.0000001", 1),
        ("0.03", 300_000),
        ("100", 1_000_000_000),
        ("0", 0),
    ] {
        assert_eq!(ppb(text), Ok(expected), "{text}");
    }
}

#[test]
fn more_than_seven_places_or_more_than_a_hundred_percent_is_refused() {
    assert_eq!(ppb("0.00000001"), Err(PercentError::TooPrecise));
    assert_eq!(ppb("100.0000001"), Err(PercentError::AboveHundred));
    assert_eq!(ppb("1000"), Err(PercentError::AboveHundred));
    assert_eq!(ppb("99999999999999999999"), Err(PercentError::AboveHundred));
}

#[test]
fn anything_but_digits_and_one_point_is_not_a_percentage() {
    for text in [
        "", "-1", "abc", "1.", ".5", "1e3", "1,5", "1.2.3", "+1", "5 %",
    ] {
        assert_eq!(ppb(text), Err(PercentError::NotDecimal), "{text:?}");
    }
}

#[test]
fn parts_per_billion_read_back_with_at_least_two_places() {
    for (value, expected) in [
        (55_000_000, "5.50"),
        (1, "0.0000001"),
        (300_000, "0.03"),
        (1_000_000_000, "100.00"),
        (0, "0.00"),
        (62_512_345, "6.2512345"),
    ] {
        assert_eq!(text(value), expected);
        assert_eq!(ppb(expected), Ok(value));
    }
}
