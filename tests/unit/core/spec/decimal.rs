use super::*;
use time::macros::time;

#[test]
fn a_percentage_is_held_in_parts_per_billion_from_its_decimal_text() {
    assert_eq!(percent_ppb("25"), Ok(250_000_000));
    assert_eq!(percent_ppb("0.5"), Ok(5_000_000));
    assert_eq!(percent_ppb("12.345"), Ok(123_450_000));
    assert_eq!(percent_ppb("0.0000001"), Ok(1));
    assert_eq!(percent_ppb("0.12345670"), Ok(1_234_567));
    assert_eq!(percent_ppb("-0.5"), Ok(-5_000_000));
    assert_eq!(percent_ppb("100"), Ok(1_000_000_000));
}

#[test]
fn more_than_seven_places_or_anything_but_plain_decimal_text_is_refused() {
    assert_eq!(percent_ppb("0.12345678"), Err(DecimalError::TooManyPlaces));
    assert_eq!(
        percent_ppb("1.00000000000000001"),
        Err(DecimalError::TooManyPlaces)
    );
    assert_eq!(percent_ppb("1e2"), Err(DecimalError::NotDecimal));
    assert_eq!(percent_ppb("1."), Err(DecimalError::NotDecimal));
    assert_eq!(percent_ppb(".5"), Err(DecimalError::NotDecimal));
    assert_eq!(percent_ppb(""), Err(DecimalError::NotDecimal));
    assert_eq!(percent_ppb("99999999999999"), Err(DecimalError::TooLarge));
}

#[test]
fn a_whole_number_takes_no_fraction_but_trailing_zeros() {
    assert_eq!(whole("65"), Ok(65));
    assert_eq!(whole("-600000"), Ok(-600_000));
    assert_eq!(whole("3.00"), Ok(3));
    assert_eq!(whole("3.5"), Err(DecimalError::TooManyPlaces));
}

#[test]
fn a_time_of_day_is_hh_mm_ss() {
    assert_eq!(time_of_day("09:20:00"), Some(time!(09:20:00)));
    assert_eq!(time_of_day("23:59:59"), Some(time!(23:59:59)));
    for refused in [
        "9:20:00", "24:00:00", "09:60:00", "09:20", "09:2a:00", "+9:20:00",
    ] {
        assert_eq!(time_of_day(refused), None, "{refused}");
    }
    assert_eq!(time_text(time!(09:05:07)), "09:05:07");
}
