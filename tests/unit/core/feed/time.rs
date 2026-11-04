use super::*;

#[test]
fn unix_milliseconds_an_offset_time_and_a_bare_date_are_the_same_clock() {
    assert_eq!(parse_instant("1793245500500"), Ok(1_793_245_500_500));
    assert_eq!(
        parse_instant("2026-10-29T09:15:00+05:30"),
        Ok(1_793_245_500_000)
    );
    assert_eq!(parse_instant("2026-10-29T03:45:00Z"), Ok(1_793_245_500_000));
    assert_eq!(parse_instant("2026-10-29"), Ok(1_793_212_200_000));
}

#[test]
fn anything_else_is_a_bad_time_naming_it() {
    for text in ["", "yesterday", "2026-13-01", "2026-10-29T09:15:00", "-5"] {
        let error = parse_instant(text).unwrap_err();
        assert_eq!(error.code(), "bad_time", "{text}");
    }
}
