use super::*;
use crate::whatif::walk::tests::Bell;

fn alike(days: usize, share: f64) -> Vec<f64> {
    vec![share; days]
}

#[test]
fn the_bands_are_those_written_into_the_plan() {
    for (days, share, level, expected) in [
        (1_410, 0.01, 0.99, [5, 24]),
        (1_410, 0.01, 0.95, [7, 21]),
        (470, 0.01, 0.99, [0, 10]),
        (470, 0.01, 0.95, [1, 9]),
        (240, 0.05, 0.99, [4, 21]),
        (240, 0.5, 0.99, [100, 140]),
    ] {
        assert_eq!(band(&alike(days, share), level), expected, "{days} {share}");
    }
    assert_eq!(band(&[], 0.99), [0, 0]);
    assert_eq!(band(&[1.0, 1.0, 0.0], 0.99), [2, 2]);
}

#[test]
fn a_count_of_days_with_shares_of_their_own_has_the_chances_worked_out_by_hand() {
    let found = chances(&[0.5, 0.2]);
    for (found, expected) in found.iter().zip([0.4, 0.5, 0.1]) {
        assert!((found - expected).abs() < 1e-12);
    }
}

#[test]
fn misses_in_a_row_are_more_pairs_than_luck_puts_there() {
    let spread: Vec<bool> = (0..600).map(|day| day % 10 == 0).collect();
    let mut in_a_row = vec![false; 600];
    in_a_row[200..260].fill(true);
    let [from, to] = pairs_by_luck(&spread, 0.95, 1);
    assert_eq!(pairs_by_luck(&in_a_row, 0.95, 1), [from, to]);
    assert!(
        (1..=3).contains(&from) && (9..=12).contains(&to),
        "{from} {to}"
    );
    assert_eq!((pairs(&spread), pairs(&in_a_row)), (0, 59));
    assert_eq!(pairs_by_luck(&[], 0.95, 1), [0, 0]);
}

#[test]
fn outside_is_beyond_the_twentieth_of_two_thousand_and_ended_paths_count() {
    let of = |ended: usize, real: f64| {
        let values = (0..2_000).map(|path| match path < ended {
            true => f64::NEG_INFINITY,
            false => path as f64,
        });
        let stands = Stands::among(values, real);
        (stands.is_below(100), stands.is_above(100))
    };
    assert_eq!(of(0, 18.5), (true, false));
    assert_eq!(of(0, 19.0), (false, false));
    assert_eq!(of(0, 1_980.0), (false, false));
    assert_eq!(of(0, 1_980.5), (false, true));
    assert_eq!(of(25, 0.0), (false, false));
    assert_eq!(of(25, f64::NEG_INFINITY), (false, false));
    assert_eq!(of(5, f64::NEG_INFINITY), (true, false));
    let few = Stands::among([1.0, f64::NAN, 3.0].into_iter(), 0.5);
    assert_eq!(
        (few.of, few.is_below(100), few.is_within(100)),
        (2, true, false)
    );
}

#[test]
fn a_miss_is_the_one_by_hand_and_a_bell_s_own_is_that_of_many_draws() {
    let found = miss(&mut [4.0, 1.0, 2.0], 2.0);
    assert!(
        (found - (3.0 / 3.0 - (3.0 + 1.0 + 2.0) / 6.0)).abs() < 1e-12,
        "{found}"
    );
    let mut bell = Bell::new(5);
    let mut draws: Vec<f64> = (0..40_000).map(|_| 0.7 * bell.drawn()).collect();
    for real in [0.0, 0.4, -1.5] {
        let (found, made) = (miss(&mut draws, real), bell_miss(0.7, real));
        assert!((found - made).abs() < 0.01, "{found} {made}");
    }
}

#[test]
fn a_real_value_that_equals_many_takes_each_place_among_them_as_often() {
    let mut dice = SplitMix64::new(3);
    let tied = Stands::among([1.0, 2.0, 2.0, 2.0, 5.0].into_iter(), 2.0);
    let mut places = [0; 5];
    for _ in 0..4_000 {
        let found = tied.untied(&mut dice);
        assert_eq!((found.alike, found.of), (0, 5));
        places[found.under] += 1;
    }
    assert_eq!(places[0], 0);
    assert!(
        places[1..].iter().all(|count| (900..1_100).contains(count)),
        "{places:?}"
    );
    let alone = Stands::among([1.0, 3.0].into_iter(), 2.0);
    assert_eq!(alone.untied(&mut dice), alone);
}
