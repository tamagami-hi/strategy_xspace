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

#[test]
fn the_seconds_passed_exclude_where_the_chart_stood() {
    assert_eq!(passed(&SECONDS, 10, 14), [11, 14]);
    assert_eq!(passed(&SECONDS, 14, 14), [] as [u64; 0]);
    assert_eq!(passed(&SECONDS, 16, 19), [] as [u64; 0]);
}

#[test]
fn thinning_keeps_the_last_point_and_never_exceeds_the_limit() {
    let points: Vec<u64> = (0..1_000).collect();
    let kept = thinned(&points, 120);
    assert_eq!(kept.len(), 120);
    assert_eq!(kept.last(), Some(&999));
    assert!(kept.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(thinned(&points[..120], 120).len(), 120);
    assert_eq!(thinned::<u64>(&[], 120), [] as [u64; 0]);
}
