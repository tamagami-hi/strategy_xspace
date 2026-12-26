use super::tests::{BLEND, drifting, market, read};
use super::*;
use crate::whatif::bends_read::NO_BENDS;

fn by(days: &[Judged], numbers: &Numbers) -> (Vec<Times>, usize) {
    let mut readings = 0;
    let tried = Tried::drifts(numbers);
    let made = made_in_passes((numbers, &NO_BENDS, 4), &tried, |tried| {
        readings += 1;
        read(days, numbers, tried)
    });
    (made, readings)
}

#[test]
fn a_drift_between_two_steps_is_found_only_by_the_closer_search_and_c_and_the_ranges_stay() {
    let days = market(BLEND, (0.6, 0.26));
    let numbers = drifting();
    let (coarse, two) = by(&days, &numbers);
    let closer = Numbers {
        finer: true,
        ..numbers
    };
    let (closer, three) = by(&days, &closer);
    assert_eq!((two, three), (2, 3));
    let mut nearer = [0, 0];
    for (coarse, closer) in coarse.iter().zip(&closer) {
        assert_eq!(coarse.year, closer.year);
        for (after, group) in places() {
            let (Some(one), Some(other)) = (coarse.at(after, group), closer.at(after, group))
            else {
                assert_eq!(coarse.at(after, group), closer.at(after, group));
                continue;
            };
            assert_eq!(one.step.drift % DRIFTS_APART, 0);
            assert!((one.step.drift - other.step.drift).abs() < DRIFTS_APART);
            assert_eq!(one.step.time, other.step.time);
            assert_eq!(
                (one.time_range, one.drift_range),
                (other.time_range, other.drift_range)
            );
            let off = |made: MadeTime| (made.alone().drift - 0.26).abs();
            nearer[usize::from(off(other) < off(one))] += 1;
        }
    }
    println!("{nearer:?}");
    assert!(nearer[1] > 4 * nearer[0], "{nearer:?}");
}
