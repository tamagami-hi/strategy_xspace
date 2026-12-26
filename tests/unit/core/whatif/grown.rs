use super::*;
use crate::whatif::bends::tests::{judged, market};
use crate::whatif::cut::Point;

const TOLD: AtPlaces = [
    0.12, 0.09, 0.05, 0.035, 0.02, 0.008, 0.011, 0.03, 0.045, 0.06, 0.1, 0.13,
];

pub(crate) fn of(gain: impl Fn(usize) -> f64, places: std::ops::Range<usize>) -> Grown {
    let mut grown = Grown {
        pairs: 1,
        ..Grown::default()
    };
    for place in places {
        grown.read[place] = 1;
        grown.missed[place] = gain(place);
        grown.by_a_gain[place][place] = 1.0;
    }
    grown
}

fn first(reach: f64, rises: f64) -> Cut {
    let held = judged(market(0.0, 0.0));
    let read = held[0].cut(held[0].starts(900).next().unwrap()).unwrap();
    let height = read.height;
    let every = (-100..=100).map(|at| f64::from(at) * 0.05);
    let bent = |z: f64| 1.0 - 0.04 * z + rises * ((1.0 + z * z / 1.4).sqrt() - 1.0);
    let points = every.filter(|z| z.abs() <= reach).map(|z| Point {
        x: z * height,
        sigma: height * bent(z),
    });
    let mut first = read.clone();
    first.points = points.collect();
    first
}

fn later(then: &Cut, (from, apart): (f64, f64), left: f64, gains: AtPlaces) -> Cut {
    let grows = Growth {
        level: [0.0; PLACES.len()],
        gain: gains,
    };
    let mut now = then.clone();
    now.moment.tau = left * then.moment.tau;
    let height = then.height * left.sqrt();
    let strikes = (-20..=20).map(|at| from + f64::from(at) * apart);
    let points = strikes.filter_map(|z| {
        let shape = then.at(z * then.height)? / then.height + grows.above(z, gone(left));
        Some(Point {
            x: z * height,
            sigma: shape * height,
        })
    });
    now.points = points.collect();
    now.height = now.at(0.0).unwrap();
    now
}

fn day(then: &Cut, pairs: &[(f64, f64)], gains: AtPlaces) -> Grown {
    let mut day = Grown::default();
    for (apart, left) in pairs {
        day.add(then, &later(then, (0.0, *apart), *left, gains));
    }
    day
}

fn found(days: &[&Grown]) -> [Option<f64>; PLACES.len()] {
    gains(days.iter().map(|day| (1.0, *day)))
}

fn near(found: Option<f64>, told: f64) {
    let found = found.unwrap();
    assert!((found - told).abs() < 1e-9, "{found} for {told}");
}

#[test]
fn strikes_far_apart_give_the_gains_back_that_moved_them() {
    let then = first(5.0, 0.15);
    let day = day(&then, &[(0.7, 0.4), (0.45, 0.6), (0.62, 0.3)], TOLD);
    for (found, told) in found(&[&day]).into_iter().zip(TOLD) {
        near(found, told);
    }
    let now = later(&then, (0.0, 0.7), 0.4, TOLD);
    let read = |cut: &Cut, place: f64| cut.at(place * cut.height).unwrap() / cut.height;
    let as_it_reads = (read(&now, 0.5) - read(&then, 0.5)) / gone(0.4);
    assert!(as_it_reads > 1.5 * TOLD[6], "{as_it_reads}");
}

#[test]
fn a_steep_smile_without_a_strike_at_the_money_still_gives_them_back() {
    let then = first(5.0, 0.36);
    assert!(then.at(-4.0 * then.height).unwrap() > 1.9 * then.height);
    let mut day = Grown::default();
    for at in 0..20 {
        let from = 0.7 * f64::from(at) / 20.0;
        day.add(&then, &later(&then, (from, 0.7), 0.4, TOLD));
        day.add(&then, &later(&then, (from, 0.5), 0.7, TOLD));
    }
    let found = found(&[&day]).map(Option::unwrap);
    for (place, (found, told)) in found.into_iter().zip(TOLD).enumerate() {
        assert!((found - told).abs() < 0.002, "{place}: {found} for {told}");
    }
}

#[test]
fn a_day_counts_once_however_many_pairs_it_has() {
    let then = first(5.0, 0.15);
    let pairs = [(0.45, 0.4), (0.45, 0.4)];
    let grown = |pairs, times: f64| day(&then, pairs, TOLD.map(|told| times * told));
    let (one, two) = (grown(&pairs[..1], 1.0), grown(&pairs, 3.0));
    for (found, told) in found(&[&one, &two]).into_iter().zip(TOLD) {
        near(found, 2.0 * told);
    }
    let left_out = gains([(1.0, &one), (0.0, &two)].into_iter());
    near(left_out[7], TOLD[7]);
    let thrice = gains([(3.0, &one), (1.0, &two)].into_iter());
    near(thrice[7], 1.5 * TOLD[7]);
}

#[test]
fn a_place_that_no_pair_reaches_has_no_gain_and_moves_as_its_neighbour_does() {
    let then = first(2.4, 0.15);
    let flat: AtPlaces = std::array::from_fn(|place| TOLD[place.clamp(2, 9)]);
    let day = day(&then, &[(0.4, 0.4), (0.3, 0.6)], flat);
    let further = of(|place| TOLD[place], 0..PLACES.len());
    let not_drawn = gains([(1.0, &day), (0.0, &further)].into_iter());
    let found = found(&[&day]);
    assert_eq!(not_drawn, found);
    for (place, found) in found.into_iter().enumerate() {
        match (2..=9).contains(&place) {
            true => near(found, TOLD[place]),
            false => assert_eq!((found, day.reaches(place)), (None, false)),
        }
    }
}

#[test]
fn smiles_that_say_too_little_give_no_gains() {
    let then = first(5.0, 0.15);
    let mut one_side = later(&then, (0.0, 0.45), 0.4, TOLD);
    one_side.points.retain(|point| point.x > 0.0);
    let mut nothing = Grown::default();
    nothing.add(&then, &one_side);
    assert_eq!(nothing, Grown::default());
    assert_eq!(found(&[&nothing]), [None; PLACES.len()]);
    assert_eq!(found(&[]), [None; PLACES.len()]);
    let wide = day(&then, &[(1.5, 0.4)], TOLD);
    assert_eq!(found(&[&wide]), [None; PLACES.len()], "too few strikes");
    let above = of(|place| TOLD[place], 6..PLACES.len());
    assert_eq!(found(&[&above]), [None; PLACES.len()], "one side alone");
}
