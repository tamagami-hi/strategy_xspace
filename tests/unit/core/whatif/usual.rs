use super::*;
use crate::whatif::bends::bends_of;
use crate::whatif::bends::tests::{judged, market};
use crate::whatif::grown::tests::of;

const RISES: f64 = 0.03;

fn above(place: usize, left: f64, level: f64) -> f64 {
    let heights = PLACES[place].abs();
    heights * (level + RISES * gone(left))
}

pub(crate) fn smiles_of(left: f64, above: impl Fn(usize) -> f64) -> SmilesOfDay {
    let mut day = SmilesOfDay::default();
    for (place, line) in day.0.iter_mut().enumerate() {
        line.add(gone(left), above(place));
    }
    day
}

type Read = (SmilesOfDay, Grown);

fn day(lefts: &[f64], level: f64, places: std::ops::Range<usize>) -> Read {
    let mut day = SmilesOfDay::default();
    for left in lefts {
        for place in places.clone() {
            day.0[place].add(gone(*left), above(place, *left, level));
        }
    }
    (day, of(|place| PLACES[place].abs() * RISES, places))
}

fn near_days<'a>(days: &[(usize, &'a Read)]) -> Vec<NearDay<'a>> {
    let near = |(days_left, read): &(usize, &'a Read)| NearDay {
        kind: *days_left,
        smiles: &read.0,
        grown: &read.1,
    };
    days.iter().map(near).collect()
}

const EVERY: std::ops::Range<usize> = 0..PLACES.len();

fn near(found: f64, expected: f64) {
    assert!((found - expected).abs() < 1e-12, "{found} for {expected}");
}

#[test]
fn a_gain_is_one_for_all_days_and_a_level_one_for_each_kind_of_day() {
    let expiry = [
        day(&[0.9, 0.5, 0.2], 0.02, EVERY),
        day(&[0.8, 0.3], 0.08, EVERY),
    ];
    let before = [day(&[1.9, 1.4], 0.11, EVERY)];
    let days = near_days(&[(0, &expiry[0]), (0, &expiry[1]), (1, &before[0])]);
    let found = usual(&days, 20, 1).unwrap();
    for (place, heights) in PLACES.into_iter().enumerate() {
        near(found.growth[0].gain[place], heights.abs() * RISES);
        near(found.growth[0].level[place], heights.abs() * 0.05);
        near(found.growth[1].level[place], heights.abs() * 0.11);
        let [low, high] = found.ranges[place].unwrap();
        near(low, high);
    }
    assert_eq!(found.growth[0].gain, found.growth[1].gain);
    assert_eq!(found.days, [3; PLACES.len()]);
}

#[test]
fn the_range_goes_from_one_day_drawn_twice_to_the_other() {
    let read = |times: f64| {
        let (smiles, _) = day(&[1.9, 0.4], 0.02, EVERY);
        (smiles, of(|place| times * PLACES[place].abs(), EVERY))
    };
    let (slow, fast) = (read(0.01), read(0.05));
    let days = near_days(&[(0, &slow), (1, &fast)]);
    let found = usual(&days, 200, 1).unwrap();
    near(found.growth[0].gain[7], 0.03);
    let [low, high] = found.ranges[7].unwrap();
    near(low, 0.01);
    near(high, 0.05);
}

#[test]
fn a_place_no_day_reaches_takes_the_nearest_one_that_was_read() {
    let near_by = [day(&[0.9, 0.2], 0.05, 2..10), day(&[1.9, 1.2], 0.05, 2..10)];
    let found = usual(&near_days(&[(0, &near_by[0]), (1, &near_by[1])]), 20, 1).unwrap();
    let gain = found.growth[0].gain;
    near(gain[1], 2.0 * RISES);
    assert_eq!((gain[0], gain[11]), (gain[2], gain[9]));
    assert_eq!(
        (found.days[0], found.days[2], found.ranges[0]),
        (0, 2, None)
    );
}

#[test]
fn without_both_kinds_of_days_or_one_usual_move_nothing_is_usual() {
    let whole = day(&[0.9, 0.2], 0.05, EVERY);
    let narrow = day(&[0.9, 0.2], 0.05, 5..7);
    let made = |days: &[(usize, &Read)]| usual(&near_days(days), 20, 1);
    assert!(made(&[(0, &whole), (1, &whole)]).is_some());
    assert_eq!(made(&[(0, &whole)]), None);
    assert_eq!(made(&[(0, &narrow), (1, &narrow)]), None);
    assert_eq!(made(&[]), None);
}

#[test]
fn a_smile_is_read_at_each_place_in_its_own_height_and_only_where_it_reaches() {
    let held = judged(market(0.5, 0.0));
    let mut cut = held[1].cut(held[1].starts(900).next().unwrap()).unwrap();
    cut.points.retain(|point| point.x < 2.5 * cut.height);
    let mut smiles = SmilesOfDay::default();
    smiles.add(&cut);
    let read = |place: usize| (smiles.0[place].smiles, smiles.0[place].above);
    let expected = cut.at(-1.5 * cut.height).unwrap() / cut.height - 1.0;
    assert_eq!(read(3), (1.0, expected));
    assert_eq!((read(9).0, read(10).0, read(11).0), (1.0, 0.0, 0.0));
}

#[test]
fn every_quarter_of_an_hour_of_a_day_is_read_until_the_settlement_s_average_begins() {
    let held = judged(market(0.5, 0.0));
    let read = |days_left: usize| {
        let mut days = held.iter().filter(|day| day.day.days_left == days_left);
        let day = bends_of(days.next().unwrap(), 900, false);
        day.smiles.0[6].smiles
    };
    assert_eq!((read(0), read(1)), (23.0, 25.0));
}
