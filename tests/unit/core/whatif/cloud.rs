use super::*;
use crate::archive::chain::columns::Side;
use crate::whatif::behind::tests::RULE;
use crate::whatif::judging::WHOLE;
use crate::whatif::paths::{Dice, paths};
use crate::whatif::price::tests::{Play, play};
use crate::whatif::price::{Contract, Pricer};

fn forty() -> Vec<f32> {
    let level = |minute: usize, path: usize| ((path * 7 % 40) as f32) * (minute as f32) + 100.0;
    let minutes = (0..3).flat_map(|minute| (0..40).map(move |path| level(minute, path)));
    minutes.collect()
}

#[test]
fn the_edges_and_the_middle_of_forty_paths_are_those_counted_by_hand() {
    let values = forty();
    let columns = Columns::of(40, &values);
    assert_eq!((columns.minutes(), columns.paths()), (3, 40));
    let edges = edges(&columns);
    assert_eq!(edges.lower, [100.0, 100.0, 100.0]);
    assert_eq!(edges.middle, [100.0, 119.5, 139.0]);
    assert_eq!(edges.upper, [100.0, 139.0, 178.0]);
    let [ninety, half] = &edges.inner;
    assert_eq!(ninety, &[[100.0, 101.0, 102.0], [100.0, 138.0, 176.0]]);
    assert_eq!(half, &[[100.0, 109.0, 118.0], [100.0, 130.0, 160.0]]);
    assert_eq!(columns.path(3), [100.0, 121.0, 142.0]);
}

#[test]
fn of_two_thousand_the_twentieth_a_side_is_the_edge_and_those_without_a_value_do_not_count() {
    let mut values: Vec<f32> = (0..2_000).map(|path| (path * 7 % 2_000) as f32).collect();
    let of = |values: &[f32]| {
        let edges = edges(&Columns::of(2_000, values));
        [edges.lower[0], edges.middle[0], edges.upper[0]]
    };
    assert_eq!(of(&values), [19.0, 999.5, 1_980.0]);
    for value in values.iter_mut().filter(|value| **value < 1_000.0) {
        *value = f32::NAN;
    }
    assert_eq!(of(&values), [1_009.0, 1_499.5, 1_990.0]);
    let inner = edges(&Columns::of(2_000, &values)).inner;
    let inner = inner.map(|both| both.map(|side| side[0]));
    assert_eq!(inner, [[1_049.0, 1_950.0], [1_249.0, 1_750.0]]);
    values.fill(f32::NAN);
    assert!(of(&values).iter().all(|edge| edge.is_nan()));
}

#[test]
fn an_ended_path_counts_beyond_all_others_on_the_side_on_which_it_ended() {
    let start = vec![1_000.0; 2_000];
    let spread: Vec<f32> = (0..2_000).map(|path| path as f32).collect();
    let of = |below: usize, above: usize| {
        let mut later = spread.clone();
        later[..below].fill(f32::NAN);
        later[2_000 - above..].fill(f32::NAN);
        let values = [start.clone(), spread.clone(), later.clone(), later].concat();
        let edges = edges(&Columns::of(2_000, &values));
        for of in [&edges.lower, &edges.middle, &edges.upper] {
            assert_eq!(of[2].to_bits(), of[3].to_bits());
        }
        assert_eq!((edges.lower[1], edges.upper[1]), (19.0, 1_980.0));
        [edges.lower[2], edges.middle[2], edges.upper[2]]
    };
    assert_eq!(of(5, 0), [19.0, 999.5, 1_980.0]);
    assert_eq!(of(19, 3), [19.0, 999.5, 1_980.0]);
    let [lower, middle, upper] = of(25, 0);
    assert!(lower.is_nan());
    assert_eq!((middle, upper), (999.5, 1_980.0));
    let [lower, middle, upper] = of(1_100, 20);
    assert!([lower, middle, upper].iter().all(|edge| edge.is_nan()));
}

#[test]
fn a_path_that_trades_without_a_price_is_unknown_and_not_beyond() {
    let start = vec![1_000.0; 2_000];
    let spread: Vec<f32> = (0..2_000).map(|path| path as f32).collect();
    let mut prices = spread.clone();
    prices[..100].fill(f32::NAN);
    let mut index = spread.clone();
    index[..5].fill(f32::NAN);
    let [prices, index] = [prices, index].map(|then| [start.clone(), then].concat());
    let of = |values: &Vec<f32>| {
        let columns = Columns::of(2_000, values);
        edges_beside(&columns, &Columns::of(2_000, &index)).lower[1]
    };
    assert_eq!(of(&prices), 118.0);
    assert_eq!(of(&index), 24.0);
}

#[test]
fn a_path_that_ended_stood_last_where_it_ended() {
    let nan = f32::NAN;
    let values = [100.0, 100.0, 101.0, 98.0, 102.0, nan, 103.0, nan];
    let columns = Columns::of(2, &values);
    let by: Vec<Vec<f32>> = (0..4).map(|minute| columns.stood_by(minute)).collect();
    assert_eq!(by[..2], [[100.0, 100.0], [101.0, 98.0]]);
    assert_eq!(by[2..], [[102.0, 98.0], [103.0, 98.0]]);
}

#[test]
fn every_path_stands_in_one_step_or_beyond() {
    let mut dice = crate::sweep::seeded::SplitMix64::new(5);
    let mut wide = || (dice.below(20_001) as f32 / 10_000.0 - 1.0).powi(5);
    let minutes = 1..=30;
    let values: Vec<f32> = minutes
        .flat_map(|minute| {
            (0..2_000)
                .map(|_| 25_000.0 + 10.0 * minute as f32 * wide())
                .collect::<Vec<_>>()
        })
        .collect();
    let columns = Columns::of(2_000, &values);
    let edges = edges(&columns);
    let grid = grid(&columns, &edges);
    let reaches = grid.from + grid.step * STEPS as f32;
    assert!(grid.from < edges.lower[29] && reaches > edges.upper[29]);
    let mut outside = 0;
    for (minute, (counts, beyond)) in grid.counts.iter().zip(&grid.beyond).enumerate() {
        let inside: u32 = counts.iter().map(|count| u32::from(*count)).sum();
        let [below, above] = beyond.map(u32::from);
        assert_eq!(inside + below + above, 2_000);
        let under = values[minute * 2_000..][..2_000]
            .iter()
            .filter(|value| **value < grid.from);
        assert_eq!(under.count(), below as usize);
        outside += below + above;
    }
    assert!(outside > 0);
    let last = &grid.counts[29];
    let middle = ((25_000.0 - grid.from) / grid.step) as usize;
    let fullest = (0..STEPS).max_by_key(|step| last[*step]).unwrap();
    assert!(fullest.abs_diff(middle) <= 1, "{fullest} {middle}");
}

fn one_by_one(columns: &Columns<'_>, index: &Columns<'_>) -> Vec<[u32; 7]> {
    let stood = || vec![f32::NAN; columns.paths()];
    let (first, last) = (stood(), stood());
    let mut ended = Ended { first, last };
    let at = |minute: usize| {
        let mut values = ended.beyond(columns.at(minute), |path| !index.at(minute)[path].is_nan());
        let known = values.len();
        let mut placed = |place: usize| {
            if place >= known {
                return f32::NAN;
            }
            let placed = *values.select_nth_unstable_by(place, f32::total_cmp).1;
            if placed.is_finite() { placed } else { f32::NAN }
        };
        let outside = [1, 5, 25].map(|in_a_hundred| (known * in_a_hundred / 100).max(1));
        let [a, b, c] = outside.map(|out| [out - 1, known.wrapping_sub(out)].map(&mut placed));
        let [below, above] = [known.wrapping_sub(1) / 2, known / 2].map(placed);
        let middle = below + (above - below) / 2.0;
        [a[0], b[0], c[0], middle, c[1], b[1], a[1]].map(f32::to_bits)
    };
    (0..columns.minutes()).map(at).collect()
}

fn in_one_go(columns: &Columns<'_>, index: &Columns<'_>) -> Vec<[u32; 7]> {
    let edges = edges_beside(columns, index);
    let [[ninety, ninety_up], [half, half_up]] = &edges.inner;
    let (lower, upper) = (&edges.lower, &edges.upper);
    let all = [
        lower,
        ninety,
        half,
        &edges.middle,
        half_up,
        ninety_up,
        upper,
    ];
    assert!(all.iter().all(|levels| levels.len() == columns.minutes()));
    let at = |minute: usize| all.map(|levels| levels[minute].to_bits());
    (0..columns.minutes()).map(at).collect()
}

#[test]
fn every_edge_of_a_whole_day_is_the_one_a_search_of_its_own_finds() {
    for days_left in [0, 1] {
        let Play { world, today } = play(days_left);
        let (known, behind) = (world.known(&today, 31), world.behind(today.day, WHOLE));
        let dice = Dice {
            seed: 8,
            paths: 2_000,
            least_past_days: 1,
        };
        let drawn = paths(&known, &behind, &RULE, dice).unwrap();
        let pricer = Pricer::new(&known, &behind, &drawn, &RULE).unwrap();
        let strike = 25_100.0;
        let call = Contract {
            side: Side::Call,
            strike,
        };
        let index = drawn.spots();
        assert_eq!((index.minutes(), index.paths()), (345, 2_000));
        let rolling = pricer.rolling_straddle(&known.prices().strikes);
        let (straddle, call) = (pricer.straddle(strike), pricer.contract(call));
        let rolling = Columns::of(drawn.count, &rolling);
        for of in [index, rolling, straddle.columns(), call.columns()] {
            assert_eq!(in_one_go(&of, &index), one_by_one(&of, &index));
        }
    }
}

#[test]
fn of_any_number_of_paths_the_edges_are_those_of_a_search_of_their_own() {
    let level = |path: usize| match path * 31 % 11 {
        0 => f32::NAN,
        1 => -0.0,
        2 => 0.0,
        by => (path * 7 % 13) as f32 - by as f32,
    };
    let of = |paths: usize, level: &dyn Fn(usize) -> f32| (0..paths).map(level).collect::<Vec<_>>();
    for paths in 1..=230 {
        let start = of(paths, &|path| (path % 3) as f32);
        let values = [start, of(paths, &level), of(paths, &|_| f32::NAN)].concat();
        let columns = Columns::of(paths, &values);
        let index = vec![f32::NAN; values.len()];
        for index in [columns, Columns::of(paths, &index)] {
            assert_eq!(
                in_one_go(&columns, &index),
                one_by_one(&columns, &index),
                "{paths}"
            );
        }
    }
}
