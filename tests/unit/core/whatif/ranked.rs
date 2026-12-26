use super::*;
use crate::whatif::cloud::edges;

const MINUTES: usize = 60;

fn columns(count: usize, level: impl Fn(usize, usize) -> f32) -> Vec<f32> {
    let level = &level;
    let minutes = 0..=MINUTES;
    minutes
        .flat_map(|minute| (0..count).map(move |path| level(path, minute)))
        .collect()
}

fn fan(path: usize, minute: usize) -> f32 {
    1_000.0 + (path as f32 - 1_000.0) / 100.0 * minute as f32
}

fn around(half: f32) -> Edges {
    let level = |by: f32| (0..=MINUTES).map(|at| 1_000.0 + by * at as f32).collect();
    Edges {
        lower: level(-half),
        middle: level(0.0),
        upper: level(half),
    }
}

fn came(path: usize, until: usize) -> Vec<Option<f64>> {
    (0..=until)
        .map(|at| Some(f64::from(fan(path, at))))
        .collect()
}

#[test]
fn the_path_the_market_takes_is_first_with_a_hundred_and_its_neighbours_follow() {
    let levels = columns(2_000, fan);
    let kept = Columns::of(2_000, &levels);
    let found = ranked(&kept, &edges(&kept), &came(1_300, 30)).unwrap();
    assert_eq!((found.until, found.first.len()), (30, FIRST));
    let mut next = found.first[1..5].to_vec();
    next.sort();
    assert_eq!(
        (found.first[0], next),
        (1_300, vec![1_298, 1_299, 1_301, 1_302])
    );
    assert_eq!(score(found.away[1_300]), 100);
    assert!(score(found.away[0]) < 40 && found.one_is_near());
    let outside: Vec<Option<f64>> = (0..=30)
        .map(|at| Some(1_000.0 + 16.0 * f64::from(at)))
        .collect();
    let none = ranked(&kept, &edges(&kept), &outside).unwrap();
    assert!(!none.one_is_near() && none.first.len() == FIRST);
}

#[test]
fn a_distance_is_in_half_widths_and_a_minute_weighs_half_of_one_thirty_later() {
    let levels = columns(1, |_, at| 1_000.0 + if at <= 20 { 3.0 } else { 0.0 });
    let kept = Columns::of(1, &levels);
    let real = vec![Some(1_000.0); 41];
    let found = ranked(&kept, &around(0.5), &real).unwrap();
    let half = |at: usize| 0.5 * at.max(5) as f64;
    let weight = |at: usize| 0.5_f64.powf((40 - at) as f64 / 30.0);
    let of = |at: usize| weight(at) * (3.0 / half(at)).powi(2);
    let (sum, weights): (f64, f64) = ((1..=20).map(of).sum(), (1..=40).map(weight).sum());
    assert!((found.away[0] - (sum / weights).sqrt()).abs() < 1e-6);
}

#[test]
fn the_score_falls_with_the_distance_and_is_never_nothing() {
    let scores = [0.0, 0.1, 0.3, 1.0, 9.0, f64::NAN].map(score);
    assert_eq!(scores, [100, 82, 55, 14, 1, 1]);
}

#[test]
fn a_minute_without_the_index_is_passed_over_and_the_first_quarter_hour_ranks_nothing() {
    let levels = columns(200, fan);
    let kept = Columns::of(200, &levels);
    let mut real = came(7, 20);
    real[9] = None;
    let found = ranked(&kept, &around(1.0), &real).unwrap();
    assert_eq!((found.first[0], score(found.away[7])), (7, 100));
    let named = |real: &[Option<f64>]| ranked(&kept, &around(1.0), real).unwrap_err().name();
    assert_eq!(named(&real[..15]), "too_early");
    assert!(ranked(&kept, &around(1.0), &real[..16]).is_ok());
    assert_eq!(named(&[None; 21]), "no_index");
}

#[test]
fn a_path_that_was_halted_stands_last_and_minutes_after_the_close_do_not_count() {
    let mut levels = columns(200, fan);
    let halted = levels.iter_mut().skip(200 * 12).step_by(200);
    halted.for_each(|level| *level = f32::NAN);
    let kept = Columns::of(200, &levels);
    let found = ranked(&kept, &around(1.0), &came(0, 20)).unwrap();
    assert!(found.away[0].is_nan() && !found.first.contains(&0));
    assert_eq!(found.first[0], 1);
    let whole = ranked(&kept, &around(1.0), &came(5, 75)).unwrap();
    assert_eq!((whole.until, whole.first[0]), (MINUTES, 5));
}
