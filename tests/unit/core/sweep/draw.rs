use super::super::fixture::{strings, sweep};
use super::*;
use std::collections::BTreeSet;

const PLENTY: usize = 1_000;

fn declared() -> Vec<Declared<String>> {
    let all = sweep();
    all["grid"]["declared"]
        .as_array()
        .expect("declared")
        .iter()
        .map(|parameter| Declared {
            name: parameter["name"].as_str().expect("a name").to_string(),
            values: strings(&parameter["values"]),
        })
        .collect()
}

#[test]
fn the_draw_matches_the_python_walk() {
    let all = sweep();
    let wanted: Vec<Combination<String>> = all["grid"]["draw"]
        .as_array()
        .expect("the draw")
        .iter()
        .map(|row| {
            row.as_object()
                .expect("a combination")
                .iter()
                .map(|(name, value)| (name.clone(), value.as_str().expect("text").to_string()))
                .collect()
        })
        .collect();
    let samples = all["grid"]["draw_samples"].as_u64().expect("samples") as usize;
    let seed = all["grid"]["draw_seed"].as_u64().expect("a seed");
    assert_eq!(random_draw(&declared(), samples, seed, PLENTY), Ok(wanted));
}

#[test]
fn a_seed_draws_the_same_combinations_and_another_draws_others() {
    let first = random_draw(&declared(), 10, 7, PLENTY);
    assert_eq!(first, random_draw(&declared(), 10, 7, PLENTY));
    assert_ne!(first, random_draw(&declared(), 10, 8, PLENTY));
}

#[test]
fn every_combination_drawn_is_distinct() {
    let found = random_draw(&declared(), 20, 3, PLENTY).expect("a draw");
    let distinct: BTreeSet<&Combination<String>> = found.iter().collect();
    assert_eq!(distinct.len(), 20);
}

#[test]
fn drawing_the_whole_grid_finds_every_combination_once() {
    let found = random_draw(&declared(), 24, 3, PLENTY).expect("a draw");
    let drawn: BTreeSet<Combination<String>> = found.into_iter().collect();
    let whole: BTreeSet<Combination<String>> = super::super::grid::grid(&declared(), PLENTY)
        .expect("a grid")
        .into_iter()
        .collect();
    assert_eq!(whole.len(), 24);
    assert_eq!(drawn, whole);
}

#[test]
fn each_parameter_is_uniform_over_its_values() {
    let parameters = declared();
    let mut seen = vec![0u32; parameters[1].values.len()];
    for seed in 0..40_000 {
        let found = random_draw(&parameters, 1, seed, PLENTY).expect("a draw");
        let value = &found[0]["sl_pct"];
        let place = parameters[1].values.iter().position(|one| one == value);
        seen[place.expect("a declared value")] += 1;
    }
    assert!(
        seen.iter().all(|count| (9_600..10_400).contains(count)),
        "{seen:?}"
    );
}

#[test]
fn more_samples_than_combinations_are_refused() {
    assert_eq!(
        random_draw(&declared(), 25, 1, PLENTY),
        Err(SweepError::SamplesAboveGrid {
            samples: 25,
            combinations: 24
        })
    );
}

#[test]
fn no_samples_are_refused() {
    assert_eq!(
        random_draw(&declared(), 0, 1, PLENTY),
        Err(SweepError::NoSamples)
    );
}

#[test]
fn samples_above_the_limit_are_refused() {
    assert_eq!(
        random_draw(&declared(), 10, 1, 9),
        Err(SweepError::TooMany {
            found: 10,
            limit: 9
        })
    );
}

#[test]
fn nothing_to_draw_from_is_refused() {
    let none: [Declared<String>; 0] = [];
    assert_eq!(
        random_draw(&none, 1, 1, PLENTY),
        Err(SweepError::NoParameters)
    );
}
