use super::*;
use crate::whatif::made::{Held, Market, Truth};
use crate::whatif::make::tests::{small, years};
use std::sync::OnceLock;
use time::macros::date;

fn market(truth: Truth, kept: f64) -> Vec<DayTimes> {
    let held = Held::of(Market {
        kept,
        ..Market::of(truth, years())
    });
    spread(4, &held.market.days(), |day| {
        let judged = Judged::read(*day, &held.market.frames(day), &held.known()).unwrap();
        day_times(&judged, &small())
    })
}

const BLEND: Truth = Truth::Blend {
    fall: 0.5,
    rise: 1.0,
};

fn between() -> &'static [DayTimes] {
    static DAYS: OnceLock<Vec<DayTimes>> = OnceLock::new();
    DAYS.get_or_init(|| market(BLEND, 0.6))
}

const GROUPS: [Group; 2] = [Group::ExpiryDay, Group::OneLeft];

#[test]
fn the_making_finds_the_market_s_own_time_dial_whatever_answers_a_move() {
    let markets = [
        (Truth::Moves, 0.0, Some("m")),
        (BLEND, 0.6, None),
        (
            Truth::Slope {
                fall: 2.0,
                rise: 1.0,
            },
            0.3,
            None,
        ),
        (
            Truth::Blend {
                fall: 1.0,
                rise: 1.0,
            },
            1.0,
            Some("k"),
        ),
    ];
    for (truth, kept, named) in markets {
        let times = make_times(&market(truth, kept), 2021, &small(), Ranges::Drawn, 4);
        for group in GROUPS {
            let made = times.at(After::Sixty, group).unwrap();
            let off = (made.value() - kept).abs();
            assert!(off < 0.11, "{truth:?} {group:?}: {made:?}");
            assert_eq!(made.as_a_simple_rule(), named, "{truth:?} {made:?}");
            assert_eq!(made.days, 24);
            let [low, high] = made.range.unwrap();
            assert!(low <= made.value() && made.value() <= high, "{made:?}");
            assert!(high - low < 0.31, "{truth:?} {group:?}: {made:?}");
        }
    }
}

#[test]
fn a_tested_year_s_own_days_never_enter_its_time_dial() {
    let mut spoilt = between().to_vec();
    for day in spoilt.iter_mut().filter(|day| day.date.year() >= 2020) {
        for curve in day.cells.values_mut() {
            curve.reverse();
        }
    }
    let of = |days: &[DayTimes], year| make_times(days, year, &small(), Ranges::Drawn, 3);
    assert_eq!(of(&spoilt, 2020), of(between(), 2020));
    assert_ne!(of(&spoilt, 2021), of(between(), 2021));
}

#[test]
fn a_pair_that_ends_in_the_settlement_s_last_half_hour_makes_no_time_dial() {
    let held = Held::of(Market::of(BLEND, years()));
    let day = held.market.days()[1];
    let judged = Judged::read(day, &held.market.frames(&day), &held.known()).unwrap();
    let mut makes: BTreeMap<Key, bool> = BTreeMap::new();
    judged.each_pair(small().times_every, &mut Missed::new(), |pair| {
        *makes.entry(pair.key).or_default() |= pair.makes;
    });
    let found: Vec<Key> = day_times(&judged, &small()).cells.into_keys().collect();
    let expected: Vec<Key> = makes
        .iter()
        .filter(|held| *held.1)
        .map(|held| *held.0)
        .collect();
    assert_eq!(found, expected);
    assert!(makes.keys().any(|key| key.after == After::Close));
    assert!(found.iter().all(|key| key.after != After::Close));
}

#[test]
fn falls_and_rises_share_one_time_dial_and_a_day_counts_once() {
    let numbers = small();
    let count = TIMES.len() * Shape::ALL.len() * numbers.coarse.len();
    let row = |step: usize, answer: usize| {
        let mut row = vec![9.0; count];
        let at = (step * Shape::ALL.len() + Shape::Height as usize) * numbers.coarse.len();
        row[at + answer] = 1.0;
        row
    };
    let key = |way| Key {
        after: After::Close,
        group: Group::OneLeft,
        way,
    };
    let day = |at: u8, cells: Vec<(Way, Vec<f32>)>| DayTimes {
        date: date!(2019 - 03 - 01).replace_day(at).unwrap(),
        cells: cells
            .into_iter()
            .map(|(way, row)| (key(way), row))
            .collect(),
    };
    let mut days: Vec<DayTimes> = (1..=4)
        .map(|at| day(at, vec![(Way::Fall, row(3, 1)), (Way::Rise, row(3, 5))]))
        .collect();
    let of = |days: &[DayTimes]| {
        let times = make_times(days, 2020, &numbers, Ranges::Drawn, 1);
        let made = times.at(After::Close, Group::OneLeft)?;
        Some((made.step, made.range.unwrap(), made.days))
    };
    assert_eq!(of(&days), None, "four days are fewer than five");
    days.push(day(5, vec![(Way::Fall, row(3, 1))]));
    assert_eq!(of(&days), Some((3, [0.3, 0.3], 5)));
    days.extend((6..=13).map(|at| day(at, vec![(Way::Rise, row(8, 2))])));
    assert_eq!(of(&days).unwrap().0, 3, "8 rises against 5 falls");
    days.extend((14..=16).map(|at| day(at, vec![(Way::Rise, row(8, 2))])));
    assert_eq!(of(&days).unwrap().0, 8, "11 rises against 5 falls");
}

#[test]
fn the_time_dials_are_the_same_on_one_thread_and_on_three() {
    let by = |threads| make_times(between(), 2021, &small(), Ranges::Drawn, threads);
    assert_eq!(by(1), by(3));
}

#[test]
fn the_least_between_coarse_answers_is_read_from_a_curve_through_the_three_around_it() {
    let bowl = |answers: &[f64]| -> f64 {
        let sums: Vec<f64> = answers
            .iter()
            .map(|answer| 7.0 + 3.0 * (answer - 1.4).powi(2))
            .collect();
        lowest_between(answers, &sums)
    };
    for answers in [[0.0, 1.0, 2.0, 4.0], [-1.0, 1.0, 1.5, 9.0]] {
        assert!((bowl(&answers) - 7.0).abs() < 1e-9, "{answers:?}");
    }
    assert_eq!(lowest_between(&[0.0, 1.0, 2.0], &[3.0, 4.0, 5.0]), 3.0);
    assert_eq!(lowest_between(&[0.0, 1.0, 2.0], &[5.0, 4.0, 3.0]), 3.0);
    assert_eq!(lowest_between(&[0.0, 1.0, 2.0], &[4.0, 4.0, 4.0]), 4.0);
}
