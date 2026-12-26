use super::*;
use time::macros::datetime;

const RFC_6238: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

fn at(second: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(second).unwrap()
}

#[test]
fn the_codes_are_the_ones_rfc_6238_prints_for_its_seed() {
    let seed = Seed::read(RFC_6238).unwrap();
    let printed = [
        (59, "287082"),
        (1_111_111_109, "081804"),
        (1_111_111_111, "050471"),
        (1_234_567_890, "005924"),
        (2_000_000_000, "279037"),
    ];
    for (second, code) in printed {
        assert_eq!(seed.code_at(at(second)), code, "at {second}");
    }
}

#[test]
fn a_seed_is_read_whatever_its_case_its_spaces_and_its_padding() {
    let plain = Seed::read(RFC_6238).unwrap();
    let spaced = "gezd gnbv gy3t qojq  gezdgnbvgy3tqojq";
    assert_eq!(Seed::read(spaced), Ok(plain));
    assert!(Seed::read("GEZDGNBVGY3TQOJQGE======").is_ok());
}

#[test]
fn a_seed_that_is_no_base32_or_too_short_is_refused() {
    assert_eq!(Seed::read("0189"), Err("it is not base32"));
    assert_eq!(Seed::read("GEZDGNBV"), Err("it is shorter than 80 bits"));
}

#[test]
fn the_next_step_begins_a_second_past_the_half_minute() {
    let now = datetime!(2026-12-28 08:32:07.4 +05:30);
    let next = next_step(now);
    assert_eq!(next.unix_timestamp(), now.unix_timestamp() + 24);
    let seed = Seed::read(RFC_6238).unwrap();
    assert_ne!(seed.code_at(next), seed.code_at(now));
}

#[test]
fn a_seed_never_shows_itself() {
    assert_eq!(format!("{:?}", Seed::read(RFC_6238).unwrap()), "Seed(…)");
}
