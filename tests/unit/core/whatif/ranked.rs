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
        ..Edges::default()
    }
}

fn came(path: usize, until: usize) -> Vec<Option<f64>> {
    (0..=until)
        .map(|at| Some(f64::from(fan(path, at))))
        .collect()
}

fn held<'a>(spots: Columns<'a>, edges: &'a Edges) -> Kept<'a> {
    let runs_from = vec![0];
    Kept {
        spots,
        edges,
        runs_from,
    }
}

fn own(paths: usize) -> Vec<u32> {
    (0..paths as u32).collect()
}

fn by_place(
    spots: &Columns<'_>,
    edges: &Edges,
    index: &[Option<f64>],
) -> Result<Ranked, NotRanked> {
    let came = Came { index, vix: None };
    ranked(
        Form::Place,
        (&held(*spots, edges), &own(spots.paths())),
        &came,
    )
}

#[test]
fn the_path_the_market_takes_is_first_with_a_hundred_and_its_neighbours_follow() {
    let levels = columns(2_000, fan);
    let kept = Columns::of(2_000, &levels);
    let found = by_place(&kept, &edges(&kept), &came(1_300, 30)).unwrap();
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
    let none = by_place(&kept, &edges(&kept), &outside).unwrap();
    assert!(!none.one_is_near() && none.first.len() == FIRST);
}

#[test]
fn of_paths_that_began_with_the_same_past_day_the_closest_alone_is_listed() {
    let levels = columns(2_000, fan);
    let spots = Columns::of(2_000, &levels);
    let around = edges(&spots);
    let kept = held(spots, &around);
    let days: Vec<u32> = (0..2_000).map(|path| path / 4).collect();
    let (index, vix) = (came(1_301, 30), None);
    let came = Came { index: &index, vix };
    let found = ranked(Form::Place, (&kept, &days), &came).unwrap();
    assert_eq!(found.first[..3], [1_301, 1_299, 1_304]);
    let listed: Vec<u32> = found.first.iter().map(|path| days[*path]).collect();
    assert_eq!(listed.len(), FIRST);
    assert!((1..FIRST).all(|at| !listed[..at].contains(&listed[at])));
}

#[test]
fn a_distance_is_in_half_widths_and_a_minute_weighs_half_of_one_thirty_later() {
    let levels = columns(1, |_, at| 1_000.0 + if at <= 20 { 3.0 } else { 0.0 });
    let kept = Columns::of(1, &levels);
    let real = vec![Some(1_000.0); 41];
    let found = by_place(&kept, &around(0.5), &real).unwrap();
    let half = |at: usize| 0.5 * at.max(5) as f64;
    let weight = |at: usize| 0.5_f64.powf((40 - at) as f64 / 30.0);
    let of = |at: usize| weight(at) * (3.0 / half(at)).powi(2);
    let (sum, weights): (f64, f64) = ((1..=20).map(of).sum(), (1..=40).map(weight).sum());
    assert!((found.away[0] - (sum / weights).sqrt()).abs() < 1e-6);
}

#[test]
fn the_score_falls_with_the_distance_and_is_never_nothing() {
    let scores = [0.0, 0.1, 0.3, 1.0, 9.0, f64::NAN].map(score);
    assert_eq!(scores, [100, 90, 41, 1, 1, 1]);
}

#[test]
fn a_minute_without_the_index_is_passed_over_and_the_first_quarter_hour_ranks_nothing() {
    let levels = columns(200, fan);
    let kept = Columns::of(200, &levels);
    let mut real = came(7, 20);
    real[9] = None;
    let found = by_place(&kept, &around(1.0), &real).unwrap();
    assert_eq!((found.first[0], score(found.away[7])), (7, 100));
    let named = |real: &[Option<f64>]| by_place(&kept, &around(1.0), real).unwrap_err().name();
    assert_eq!(named(&real[..15]), "too_early");
    assert!(by_place(&kept, &around(1.0), &real[..16]).is_ok());
    assert_eq!(named(&[None; 21]), "no_index");
}

#[test]
fn a_path_that_was_halted_stands_last_and_minutes_after_the_close_do_not_count() {
    let mut levels = columns(200, fan);
    let halted = levels.iter_mut().skip(200 * 12).step_by(200);
    halted.for_each(|level| *level = f32::NAN);
    let kept = Columns::of(200, &levels);
    let found = by_place(&kept, &around(1.0), &came(0, 20)).unwrap();
    assert!(found.away[0].is_nan() && !found.first.contains(&0));
    assert_eq!(found.first[0], 1);
    let mut unknown = around(1.0);
    unknown.lower[15..].fill(f32::NAN);
    let held = by_place(&kept, &unknown, &came(0, 20)).unwrap();
    let mut narrow = around(1.0);
    for at in 15..=MINUTES {
        (narrow.lower[at], narrow.upper[at]) = (narrow.lower[14], narrow.upper[14]);
    }
    let by_hand = by_place(&kept, &narrow, &came(0, 20)).unwrap();
    assert_eq!(held.away[5].to_bits(), by_hand.away[5].to_bits());
    let whole = by_place(&kept, &around(1.0), &came(5, 75)).unwrap();
    assert_eq!((whole.until, whole.first[0]), (MINUTES, 5));
}

#[test]
fn the_size_of_the_moves_counts_once_the_present_run_is_half_an_hour_old() {
    let zigzag = |path: usize, minute: usize| {
        let lively = 1.0 + path as f32 / 100.0;
        1_000.0 + lively * (minute % 2) as f32
    };
    let levels = columns(200, zigzag);
    let spots = Columns::of(200, &levels);
    let around = around(100.0);
    let mut kept = held(spots, &around);
    let real: Vec<Option<f64>> = (0..=50)
        .map(|at| Some(f64::from(zigzag(40, at)) * 1.06))
        .collect();
    let first = |form: Form, kept: &Kept<'_>, until: usize| {
        let came = Came {
            index: &real[..=until],
            vix: None,
        };
        ranked(form, (kept, &own(kept.spots.paths())), &came).unwrap()
    };
    assert_eq!(first(Form::Place, &kept, 50).first[0], 199);
    let sized = first(Form::PlaceAndSize, &kept, 50);
    assert_eq!(sized.first[0], 40, "{:?}", sized.first);
    let place = first(Form::Place, &kept, 50);
    let share = sized.away[40].powi(2) / place.away[40].powi(2);
    assert!((share - 0.5).abs() < 1e-3, "{share}");
    assert_eq!(first(Form::PlaceAndSize, &kept, 29).first[0], 199);
    kept.runs_from = vec![0, 21, 60];
    assert_eq!(first(Form::PlaceAndSize, &kept, 50).first[0], 199);
    kept.runs_from = vec![0, 20, 60];
    assert_eq!(first(Form::PlaceAndSize, &kept, 50).first[0], 40);
}

#[test]
fn the_volatility_that_came_is_the_third_and_missing_leaves_the_others() {
    let levels = columns(200, |_, at| 1_000.0 + (at % 2) as f32);
    let around = around(100.0);
    let kept = held(Columns::of(200, &levels), &around);
    let real: Vec<Option<f64>> = (0..=50)
        .map(|at| Some(1_000.0 + f64::from(at % 2)))
        .collect();
    let changes: Vec<f32> = (0..200).map(|path| path as f32 / 1_000.0).collect();
    let days = own(kept.spots.paths());
    let of = |form: Form, vix| ranked(form, (&kept, &days), &Came { index: &real, vix }).unwrap();
    let told = of(Form::PlaceSizeAndVix, Some((0.07, &changes[..])));
    assert_eq!(told.first[0], 70);
    assert_eq!(
        of(Form::PlaceSizeAndVix, None),
        of(Form::PlaceAndSize, None)
    );
    let beside = of(Form::PlaceAndSize, Some((0.07, &changes[..])));
    assert_eq!(beside, of(Form::PlaceAndSize, None));
}
