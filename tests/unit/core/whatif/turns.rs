use super::*;
use crate::whatif::behind::tests::{REMEMBERS, RULE};
use crate::whatif::paths::{Dice, paths};
use crate::whatif::price::tests::{Play, play};

fn day(levels: &[f64]) -> Vec<f64> {
    levels.iter().map(|level| level / 100.0).collect()
}

fn near(found: f64, expected: f64) {
    assert!((found - expected).abs() < 1e-12, "{found} for {expected}");
}

#[test]
fn a_day_by_hand_has_its_leg_its_way_back_and_its_minutes() {
    let logs = day(&[1.0, 2.0, 0.5, 1.5, -1.0, 0.0, 1.25, 0.25]);
    let leg = largest_leg(&logs, Way::Fall).unwrap();
    assert_eq!((leg.from, leg.turn), (1, 4));
    near(leg.size, 0.03);
    near(leg.back, 0.75);
    let mirror: Vec<f64> = logs.iter().map(|log| -log).collect();
    assert_eq!(largest_leg(&mirror, Way::Rise), Some(leg));
    let up = largest_leg(&logs, Way::Rise).unwrap();
    assert_eq!((up.from, up.turn), (4, 6));
    near(up.back, 1.0 / 2.25);
    assert_eq!(largest_leg(&day(&[1.0, 2.0, 3.0]), Way::Fall), None);
    assert_eq!(largest_leg(&[], Way::Fall), None);
}

#[test]
fn a_fall_taken_back_before_a_larger_one_that_is_not_is_no_turn() {
    let logs = day(&[0.0, -1.0, 0.0, -2.0, -1.5]);
    let mut turns = Turns::default();
    turns.add(&logs, 0.01);
    assert_eq!(turns.ways[0].turned(), 0);
    let leg = largest_leg(&logs, Way::Fall).unwrap();
    assert_eq!((leg.from, leg.turn), (0, 3));
    let first = &logs[..3];
    turns.add(first, 0.01);
    assert_eq!((turns.ways[0].turned(), turns.ways[0].of), (1, 2));
    assert_eq!(turns.ways[0].turned_at, [1]);
}

#[test]
fn a_leg_and_a_way_back_are_counted_in_every_box_they_reach() {
    let mut turns = Turns::default();
    turns.add(&day(&[0.0, -1.0, -0.2]), 0.01);
    let [down, up] = &turns.ways;
    assert_eq!(down.table, [[1, 1, 0], [1, 1, 0], [1, 1, 0], [0, 0, 0]]);
    assert_eq!(up.table, [[0; 3]; 4]);
    assert_eq!(turns.either, 1);
    turns.add(&day(&[0.0, -1.0, 1.0, -0.6]), 0.01);
    assert_eq!((turns.ways[0].turned(), turns.ways[1].turned()), (1, 1));
    assert_eq!(turns.either, 2);
}

#[test]
fn paths_and_past_days_are_counted_from_the_start_to_a_quarter_past_three() {
    let Play { world, today } = play(1);
    let behind = world.behind(today.day, REMEMBERS);
    let dice = Dice {
        seed: 8,
        paths: 53,
        least_past_days: 1,
    };
    let of = |minute: usize| {
        let known = world.known(&today, minute);
        let paths = paths(&known, &behind, &RULE, dice).unwrap();
        (days_that_turn(&known, &behind, &paths), paths)
    };
    let (found, paths) = of(60);
    let found = found.unwrap();
    near(found.usual, 0.14 / 250.0_f64.sqrt());
    assert_eq!((found.until, found.paths.ways[0].of), (360, 53));
    let mut by_hand = Turns::default();
    for path in 0..53 {
        let levels = paths.spots().path(path);
        let logs = levels[..=300].iter().map(|level| f64::from(*level).ln());
        by_hand.add(&logs.collect::<Vec<f64>>(), found.usual);
    }
    assert_eq!(found.paths, by_hand);
    let past = &found.past_days;
    assert_eq!(past.ways[1].of, behind.alike().len());
    let mut then = Turns::default();
    for day in behind.alike() {
        then.add(&behind.walk(day).logs()[60..=360], found.usual);
    }
    assert_eq!(*past, then);
    let size = |logs: Vec<f64>| {
        let moves = logs.windows(2).map(|two| (two[1] - two[0]).powi(2));
        moves.sum::<f64>().sqrt() / found.usual
    };
    let mean = |sizes: Vec<f64>| sizes.iter().sum::<f64>() / sizes.len() as f64;
    let alike = behind.alike().iter();
    let past_days = alike.map(|day| size(behind.walk(day).logs()[60..=360].to_vec()));
    near(found.sizes[1], mean(past_days.collect()));
    let drawn = (0..53).map(|path| {
        let levels = paths.spots().path(path);
        size(
            levels[..=300]
                .iter()
                .map(|level| f64::from(*level).ln())
                .collect(),
        )
    });
    near(found.sizes[0], mean(drawn.collect()));
    assert!(then.either > 0 && by_hand.either > 0);
    assert_eq!(of(360).0, Err(NotCounted::TooLate));
}

#[test]
fn a_path_that_halted_counts_with_its_size_up_to_the_halt() {
    let Play { world, today } = play(1);
    let (known, behind) = (world.known(&today, 60), world.behind(today.day, REMEMBERS));
    let levels = |at: usize| {
        let ended = if at <= 100 {
            20_000.0 + 50.0 * (at % 2) as f32
        } else {
            f32::NAN
        };
        [25_000.0 + (at % 2) as f32, ended]
    };
    let spots: Vec<f32> = (0..316).flat_map(levels).collect();
    let blank = vec![1.0; spots.len()];
    let paths = Paths::of(60, 2, [spots, blank.clone(), blank]);
    let found = days_that_turn(&known, &behind, &paths).unwrap();
    let step = (20_050.0_f64 / 20_000.0).ln();
    let small = (25_001.0_f64 / 25_000.0).ln() * 300.0_f64.sqrt();
    let by_hand = (10.0 * step + small) / 2.0 / found.usual;
    assert!(
        (found.sizes[0] / by_hand - 1.0).abs() < 1e-3,
        "{:?}",
        found.sizes
    );
}

#[test]
fn a_past_day_with_a_missing_minute_is_not_counted() {
    let Play { mut world, today } = play(1);
    world.days[8].untold = vec![200];
    let behind = world.behind(today.day, REMEMBERS);
    let known = world.known(&today, 60);
    let paths = paths(
        &known,
        &behind,
        &RULE,
        Dice {
            seed: 8,
            paths: 53,
            least_past_days: 1,
        },
    )
    .unwrap();
    let past = days_that_turn(&known, &behind, &paths).unwrap().past_days;
    assert_eq!(past.ways[0].of + 1, behind.alike().len());
}
