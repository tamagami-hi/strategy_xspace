use super::*;
use crate::whatif::bends_read::tests::given;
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
        bend: None,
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
        .flat_map(|drift| {
            (0..TIMES.len()).map(move |time| Step {
                time,
                drift,
                bend: None,
            })
        })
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

#[test]
fn where_years_have_a_number_of_the_bend_each_drift_is_tried_with_it_beside_the_time_dials() {
    let numbers = Numbers {
        drifts: 1,
        ..small()
    };
    let bends = given(&[(2023, 0.3), (2025, 0.3), (2026, -0.1)]);
    let (tried, today) = (
        Tried::drifts_with(&numbers, &bends),
        Tried::drifts(&numbers),
    );
    let bent = |group| {
        let held = tried.at(After::Sixty, group).iter();
        let bent = held.filter_map(|held| Some((held.step.drift, held.step.bend?)));
        bent.collect::<Vec<(i32, i32)>>()
    };
    let expected = [0, 1, -1].map(|drift| [(drift, -2), (drift, 6)]);
    assert_eq!(bent(Group::ExpiryDay), expected.concat());
    assert_eq!(bent(Group::More), []);
    let timed = tried.at(After::Sixty, Group::OneLeft).iter();
    let timed: Vec<Candidate> = timed
        .filter(|held| held.step.bend.is_none())
        .copied()
        .collect();
    assert_eq!(timed, today.at(After::Sixty, Group::OneLeft));
}

#[test]
fn a_number_of_the_bend_is_not_searched_again_with_the_time_dials() {
    let mut years = [Times::alike(2020, (0, 3)), Times::alike(2021, (4, -1))];
    let bent = Step {
        time: 0,
        drift: 2,
        bend: Some(6),
    };
    years[1].put(After::Sixty, Group::OneLeft, bent);
    let tried = Tried::times(&Needed::by(&years));
    let held = tried.at(After::Sixty, Group::OneLeft);
    let of_the_bend: Vec<Candidate> = held
        .iter()
        .filter(|held| held.step.bend.is_some())
        .copied()
        .collect();
    let expected = Shape::ALL.map(|shape| Candidate { step: bent, shape });
    assert_eq!(of_the_bend, expected);
    assert_eq!(held.len(), (1 + TIMES.len()) * Shape::ALL.len());
}
