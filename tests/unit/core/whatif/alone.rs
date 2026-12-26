use super::*;
use crate::whatif::form::Way;
use crate::whatif::make::tests::small;

const HOUR_AHEAD: Key = Key {
    after: After::Sixty,
    group: Group::OneLeft,
    way: Way::Rise,
};

#[test]
fn every_drift_is_tried_nearest_nothing_first_with_every_other_time_dial_in_one_shape() {
    let numbers = Numbers {
        drifts: 2,
        coarse: vec![0.0, 1.0],
        ..small()
    };
    assert_eq!(drifts(&numbers), [-0.2, -0.1, 0.0, 0.1, 0.2]);
    let tried = Tried::drifts(&numbers);
    for (after, group) in places() {
        assert_eq!(tried.at(after, group), tried.at(After::One, Group::More));
    }
    let held = tried.at(After::Sixty, Group::OneLeft);
    let steps: Vec<(usize, i32)> = held
        .iter()
        .map(|held| (held.step.time, held.step.drift))
        .collect();
    let times = [0, 2, 4, 6, 8, 10];
    let expected = [0, 1, -1, 2, -2]
        .into_iter()
        .flat_map(|drift| times.map(|time| (time, drift)));
    assert_eq!(steps, expected.collect::<Vec<_>>());
    let rules = tried.rules(HOUR_AHEAD, &numbers);
    assert_eq!(rules.len(), held.len() * numbers.coarse.len());
    let alone = Alone {
        time: 0.4,
        drift: 0.2,
    };
    let at = 3 * times.len() + 2;
    assert_eq!(rules[at * 2 + 1], Shape::Slope.timed(alone, 1.0));
}

#[test]
fn the_time_dials_are_tried_in_every_shape_at_each_drift_some_year_has() {
    let years = [
        Times::alike(2020, (0, 3)),
        Times::alike(2021, (4, -1)),
        Times::alike(2022, (8, 3)),
    ];
    let tried = Tried::times(&Needed::by(&years));
    let held = tried.at(After::Sixty, Group::OneLeft);
    let expected: Vec<Candidate> = [-1, 3]
        .into_iter()
        .flat_map(|drift| (0..TIMES.len()).map(move |time| Step { time, drift }))
        .flat_map(|step| Shape::ALL.map(|shape| Candidate { step, shape }))
        .collect();
    assert_eq!(held, expected);
}

#[test]
fn the_drifts_of_one_time_ahead_are_tried_there_and_nowhere_else() {
    let numbers = small();
    let (every, hour) = (
        Tried::drifts(&numbers),
        Tried::drifts_after(&numbers, &[After::Sixty]),
    );
    for (after, group) in places() {
        let expected = match after {
            After::Sixty => every.at(after, group),
            _ => &[],
        };
        assert_eq!(hour.at(after, group), expected);
    }
}
