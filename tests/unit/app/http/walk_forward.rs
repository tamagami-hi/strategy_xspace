use super::*;

const PLENTY_OF_DAYS: usize = 400;

#[test]
fn the_most_groups_a_walk_forward_may_ask_for_are_cscv_s() {
    let asked = |groups: u64| groups_of(Some(json!(groups)), PLENTY_OF_DAYS);
    assert_eq!(asked(20).ok(), Some(Some(20)));
    assert!(asked(22).is_err());
    assert!(asked(100).is_err());
}

#[test]
fn groups_stay_even_and_within_the_days() {
    assert!(groups_of(Some(json!(4)), 3).is_err());
    assert!(groups_of(Some(json!(3)), PLENTY_OF_DAYS).is_err());
    assert_eq!(groups_of(None, PLENTY_OF_DAYS).ok(), Some(None));
}
