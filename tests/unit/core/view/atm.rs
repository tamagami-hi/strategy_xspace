use super::{NoAtm, atm_of};

const AXIS: [i64; 3] = [2_450_000, 2_455_000, 2_460_000];

#[test]
fn inside_the_listed_strikes_atm_is_the_nearest_and_a_tie_takes_the_lower() {
    assert_eq!(atm_of(&AXIS, 2_456_706), Ok(1));
    assert_eq!(atm_of(&AXIS, 2_457_500), Ok(1));
    assert_eq!(atm_of(&AXIS, 2_457_501), Ok(2));
    assert_eq!(atm_of(&AXIS, 2_455_000), Ok(1));
}

#[test]
fn a_spot_within_half_a_gap_of_the_outermost_strike_takes_it() {
    assert_eq!(atm_of(&AXIS, 2_447_500), Ok(0));
    assert_eq!(atm_of(&AXIS, 2_462_500), Ok(2));
    assert_eq!(atm_of(&AXIS, 2_449_999), Ok(0));
}

#[test]
fn a_spot_more_than_half_a_gap_beyond_the_outermost_strike_has_no_atm() {
    assert_eq!(atm_of(&AXIS, 2_447_499), Err(NoAtm::OffAxis));
    assert_eq!(atm_of(&AXIS, 2_462_501), Err(NoAtm::OffAxis));
    assert_eq!(atm_of(&AXIS, 2_400_000), Err(NoAtm::OffAxis));
    assert_eq!(atm_of(&AXIS, 2_600_000), Err(NoAtm::OffAxis));
}

#[test]
fn the_half_gap_is_measured_between_the_two_outermost_strikes_on_that_side() {
    let uneven = [2_400_000, 2_410_000, 2_450_000, 2_451_000];
    assert_eq!(atm_of(&uneven, 2_395_000), Ok(0));
    assert_eq!(atm_of(&uneven, 2_394_999), Err(NoAtm::OffAxis));
    assert_eq!(atm_of(&uneven, 2_451_500), Ok(3));
    assert_eq!(atm_of(&uneven, 2_451_501), Err(NoAtm::OffAxis));
}

#[test]
fn a_lone_strike_has_no_gap_so_only_its_own_spot_makes_it_atm() {
    assert_eq!(atm_of(&[2_450_000], 2_450_000), Ok(0));
    assert_eq!(atm_of(&[2_450_000], 2_450_001), Err(NoAtm::OffAxis));
    assert_eq!(atm_of(&[2_450_000], 2_449_999), Err(NoAtm::OffAxis));
}

#[test]
fn no_listed_strike_has_no_atm() {
    assert_eq!(atm_of(&[], 2_456_706), Err(NoAtm::NoStrikes));
}

#[test]
fn each_reason_names_itself() {
    assert_eq!(NoAtm::OffAxis.code(), "atm_off_axis");
    assert_eq!(NoAtm::NoSpot.code(), "no_atm");
    assert!(NoAtm::OffAxis.words().contains("half a strike gap"));
}
