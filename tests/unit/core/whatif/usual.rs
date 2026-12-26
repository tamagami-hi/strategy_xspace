use super::*;
use crate::whatif::bends::bends_of;
use crate::whatif::bends::tests::{judged, market};

const RISES: f64 = 0.03;

fn above(place: usize, left: f64, level: f64) -> f64 {
    let heights = PLACES[place].abs();
    heights * (level + RISES * gone(left))
}

fn day(lefts: &[f64], level: f64, places: std::ops::Range<usize>) -> SmilesOfDay {
    let mut day = SmilesOfDay::default();
    for left in lefts {
        for place in places.clone() {
            day.0[place].add(gone(*left), above(place, *left, level));
        }
    }
    day
}

const EVERY: std::ops::Range<usize> = 0..PLACES.len();

fn near(found: f64, expected: f64) {
    assert!((found - expected).abs() < 1e-12, "{found} for {expected}");
}

#[test]
fn a_gain_is_read_within_each_day_and_a_level_for_each_kind_of_day() {
    let expiry = [
        day(&[0.9, 0.5, 0.2], 0.02, EVERY),
        day(&[0.8, 0.3], 0.08, EVERY),
    ];
    let before = [day(&[1.9, 1.4], 0.11, EVERY)];
    let days = [(0, &expiry[0]), (0, &expiry[1]), (1, &before[0])];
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
    near(gains(&days[..2])[0].unwrap(), 4.0 * RISES);
    assert_eq!(gains(&[]), [None; PLACES.len()]);
}

#[test]
fn a_place_no_day_reaches_takes_the_nearest_one_that_was_read() {
    let near_by = [day(&[0.9, 0.2], 0.05, 2..10), day(&[1.9, 1.2], 0.05, 2..10)];
    let found = usual(&[(0, &near_by[0]), (1, &near_by[1])], 20, 1).unwrap();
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
    let once = day(&[0.9], 0.05, EVERY);
    assert_eq!(usual(&[(0, &whole)], 20, 1), None);
    assert_eq!(usual(&[(0, &narrow), (1, &narrow)], 20, 1), None);
    assert_eq!(
        usual(&[(0, &once), (1, &once)], 20, 1),
        None,
        "no time runs"
    );
    assert_eq!(usual(&[], 20, 1), None);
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
