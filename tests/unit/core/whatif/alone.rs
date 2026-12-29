use super::*;
use crate::whatif::bends_read::tests::given;
use crate::whatif::form::Way;
use crate::whatif::growth::tests::growth;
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
    let expected = [0, 10, -10, 20, -20]
        .into_iter()
        .flat_map(|drift| times.map(|time| (time, drift)));
    assert_eq!(steps, expected.collect::<Vec<_>>());
    let each = tried.alone(HOUR_AHEAD);
    assert_eq!(each.len(), held.len());
    let alone = Alone {
        time: 0.4,
        drift: 0.2,
        bend: None,
    };
    let at = 3 * times.len() + 2;
    assert_eq!(each[at], (Shape::Slope, alone));
}

#[test]
fn the_time_dials_are_tried_in_every_shape_at_each_drift_some_year_has() {
    let years = [
        Times::alike(2020, (0, 30)),
        Times::alike(2021, (4, -10)),
        Times::alike(2022, (8, 30)),
    ];
    let tried = Tried::times(&Needed::by(&years));
    let held = tried.at(After::Sixty, Group::OneLeft);
    let expected: Vec<Candidate> = [-10, 30]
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
        bent.collect::<Vec<(i32, Grows)>>()
    };
    let expected =
        [0, 10, -10].map(|drift| [-0.1, 0.3].map(|number| (drift, Grows::of(growth(number)))));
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
    let mut years = [Times::alike(2020, (0, 30)), Times::alike(2021, (4, -10))];
    let bent = Step {
        time: 0,
        drift: 20,
        bend: Some(Grows::of(growth(0.3))),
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

#[test]
fn the_closer_drifts_lie_a_hundredth_apart_within_one_step_of_a_year_s_own_and_never_past_the_edge()
{
    let numbers = Numbers {
        drifts: 3,
        ..small()
    };
    let mut years = [
        Times::alike(2020, (2, 10)),
        Times::alike(2021, (2, 20)),
        Times::alike(2022, (7, -30)),
    ];
    let bent = Step {
        time: 0,
        drift: 0,
        bend: Some(Grows::of(growth(0.3))),
    };
    years[2].put(After::Sixty, Group::OneLeft, bent);
    let tried = Tried::closer(&Needed::by(&years), &numbers);
    let of = |after, wanted: Step| {
        let held = tried.at(after, Group::OneLeft).iter();
        let held = held.filter(|held| held.shape == Shape::Height);
        let held = held.map(|held| held.step);
        let held = held.filter(|step| (step.time, step.bend) == (wanted.time, wanted.bend));
        held.map(|step| step.drift).collect::<Vec<i32>>()
    };
    let step = |time| Step {
        time,
        drift: 0,
        bend: None,
    };
    assert_eq!(of(After::Sixty, step(2)), (1..=29).collect::<Vec<_>>());
    assert_eq!(of(After::Close, step(7)), (-30..=-21).collect::<Vec<_>>());
    assert_eq!(of(After::Sixty, bent), (-9..=9).collect::<Vec<_>>());
    assert!(of(After::Sixty, step(7)).is_empty());
    let every = tried.at(After::Close, Group::OneLeft);
    assert_eq!(every.len(), (29 + 10) * Shape::ALL.len());
}

#[test]
fn a_step_is_worked_out_up_to_its_last_year_or_on_every_day_where_later_ones_teach_too() {
    let years = [
        Times::alike(2020, (2, 10)),
        Times::alike(2021, (2, 20)),
        Times::alike(2022, (2, 10)),
    ];
    let key = Key {
        after: After::Sixty,
        group: Group::OneLeft,
        way: Way::Fall,
    };
    let of = |learns| {
        let needed = Needed::to_learn(learns, &years);
        let drifts = |year| needed.from(year, key).map(|step| step.drift);
        [2021, 2022, 2023].map(|year| drifts(year).collect::<Vec<i32>>())
    };
    let before = [vec![10, 20], vec![10], vec![]];
    assert_eq!(of(Learns::FromTheYearsBefore), before);
    for learns in [Learns::FromTheOtherYears, Learns::FromEveryYear] {
        assert_eq!(of(learns), [vec![10, 20], vec![10, 20], vec![10, 20]]);
    }
}
