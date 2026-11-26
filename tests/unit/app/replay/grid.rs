use super::*;

const SECONDS: [u64; 6] = [10, 11, 14, 15, 16, 20];

#[test]
fn a_gap_is_the_missing_seconds_between_two_frames() {
    assert_eq!(gaps(&SECONDS), [(12, 13), (17, 19)]);
    assert_eq!(gaps(&[10, 11, 12]), [] as [(u64, u64); 0]);
    assert_eq!(gaps(&[]), [] as [(u64, u64); 0]);
}

#[test]
fn a_move_crosses_only_the_gaps_inside_it() {
    assert_eq!(crossed(&SECONDS, 10, 14), [(12, 13)]);
    assert_eq!(crossed(&SECONDS, 11, 20), [(12, 13), (17, 19)]);
    assert_eq!(crossed(&SECONDS, 14, 16), [] as [(u64, u64); 0]);
    assert_eq!(crossed(&SECONDS, 15, 19), [] as [(u64, u64); 0]);
}
